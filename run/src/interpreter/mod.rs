//! Interpreter to execute the AST
//!
//! This module provides the main interpreter for executing parsed Run scripts.
//! It handles function definitions, variable substitution, and command execution
//! with support for multiple interpreters (sh, bash, python, node, ruby, etc.)

mod execution;
mod preamble;
mod shell;

use crate::ast::{Attribute, CommandOutput, Expression, OutputMode, Program, Statement};
use crate::transpiler::{self, Interpreter as TranspilerInterpreter};
use crate::utils;
use std::collections::HashMap;
use std::path::PathBuf;

/// Error carrying a specific process exit code and optional error message.
#[derive(Clone, Debug)]
pub struct ExitCodeError {
    pub code: i32,
    pub message: Option<String>,
}

impl ExitCodeError {
    #[must_use]
    pub fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: Some(message.into()),
        }
    }

    #[must_use]
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(2, message)
    }

    #[must_use]
    pub fn silent(code: i32) -> Self {
        Self {
            code,
            message: None,
        }
    }
}

impl std::fmt::Display for ExitCodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(ref msg) = self.message {
            write!(f, "{msg}")
        } else {
            write!(f, "command failed with exit code {}", self.code)
        }
    }
}

impl std::error::Error for ExitCodeError {}

#[derive(Clone)]
pub(crate) struct FunctionMetadata {
    pub(crate) attributes: Vec<Attribute>,
    pub(crate) shebang: Option<String>,
    pub(crate) params: Vec<crate::ast::Parameter>,
}

#[derive(Clone)]
pub struct Interpreter {
    variables: HashMap<String, String>,
    functions: HashMap<String, Vec<Statement>>,
    simple_functions: HashMap<String, String>,
    block_functions: HashMap<String, Vec<String>>,
    function_metadata: HashMap<String, FunctionMetadata>,
    /// Output capture mode
    output_mode: OutputMode,
    /// Captured outputs when in Capture/Structured mode
    captured_outputs: Vec<CommandOutput>,
    /// Last interpreter used (for structured output context)
    last_interpreter_name: String,
    /// When true, print the generated script instead of executing
    show_script: bool,
    /// Directory of the Runfile that was loaded, exposed as `__RUNFILE_DIR__`
    runfile_dir: Option<PathBuf>,
    /// Last working directory used (for structured output context)
    last_working_directory: Option<String>,
}

impl Default for Interpreter {
    fn default() -> Self {
        let (_, _, default_interpreter_name) =
            // ignored: (shell_command, shell_arg)
            shell::interpreter_to_shell_args(&TranspilerInterpreter::default());
        Self {
            variables: HashMap::new(),
            functions: HashMap::new(),
            simple_functions: HashMap::new(),
            block_functions: HashMap::new(),
            function_metadata: HashMap::new(),
            output_mode: OutputMode::default(),
            captured_outputs: Vec::new(),
            last_interpreter_name: default_interpreter_name.to_string(),
            show_script: false,
            runfile_dir: None,
            last_working_directory: None,
        }
    }
}

/// Replace `$name` or `$N` in text only when the next character is NOT
/// a valid identifier character (a-z, A-Z, 0-9, _). This prevents
/// `$env` from matching inside `$env_config`.
fn replace_var_word_boundary(text: &str, pattern: &str, replacement: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut remaining = text;

    while let Some(pos) = remaining.find(pattern) {
        let after = pos + pattern.len();
        // Check if the next character continues a variable name
        let next_char = remaining.as_bytes().get(after).copied();
        let is_word_char = next_char.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_');

        if is_word_char {
            // Not a word boundary — skip this match
            result.push_str(&remaining[..after]);
            remaining = &remaining[after..];
        } else {
            // Word boundary — do the replacement
            result.push_str(&remaining[..pos]);
            result.push_str(replacement);
            remaining = &remaining[after..];
        }
    }

    result.push_str(remaining);
    result
}

/// Shell-quote a slice of arguments so each remains a separate word when
/// substituted into a shell command string via text replacement.
fn shell_quote_args(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if a.is_empty() {
                "''".to_string()
            } else if a.bytes().all(|b| matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' | b':' | b'=' | b'+' | b'@' | b'%' | b',')) {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Interpreter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the output capture mode
    pub fn set_output_mode(&mut self, mode: OutputMode) {
        self.output_mode = mode;
    }

    /// Enable show-script mode (print script without executing)
    pub fn set_show_script(&mut self, show: bool) {
        self.show_script = show;
    }

    /// Set the directory of the Runfile that was loaded.
    /// This is injected into every function's execution scope as `__RUNFILE_DIR__`.
    pub fn set_runfile_dir(&mut self, dir: Option<PathBuf>) {
        self.runfile_dir = dir;
    }

    /// Get the current output mode
    #[must_use]
    pub fn output_mode(&self) -> OutputMode {
        self.output_mode
    }

    /// Take captured outputs (clears the internal buffer)
    pub fn take_captured_outputs(&mut self) -> Vec<CommandOutput> {
        std::mem::take(&mut self.captured_outputs)
    }

    /// Get the last interpreter used
    #[must_use]
    pub fn last_interpreter(&self) -> &str {
        &self.last_interpreter_name
    }

    /// Get the last working directory used
    #[must_use]
    pub fn last_working_directory(&self) -> Option<&str> {
        self.last_working_directory.as_deref()
    }

    /// Add a captured output
    pub(crate) fn add_captured_output(&mut self, output: CommandOutput) {
        self.captured_outputs.push(output);
    }

    /// Add multiple captured outputs
    pub(crate) fn extend_captured_outputs(
        &mut self,
        outputs: impl IntoIterator<Item = CommandOutput>,
    ) {
        self.captured_outputs.extend(outputs);
    }

    // Helper to get attributes for simple functions (returns a slice reference)
    fn get_simple_function_attributes(&self, name: &str) -> &[Attribute] {
        self.function_metadata
            .get(name)
            .map_or(&[], |m| m.attributes.as_slice())
    }

    // Helper to get attributes and shebang for block functions
    fn get_block_function_metadata(&self, name: &str) -> (Vec<Attribute>, Option<&str>) {
        self.function_metadata.get(name).map_or_else(
            || (Vec::new(), None),
            |m| (m.attributes.clone(), m.shebang.as_deref()),
        )
    }

    /// Execute a parsed program
    ///
    /// # Errors
    ///
    /// Returns `Err` if:
    /// - A statement fails to execute
    /// - A function call references a non-existent function
    /// - A command execution fails
    #[must_use]
    pub fn get_dependencies(&self, name: &str) -> Vec<String> {
        if let Some(metadata) = self.function_metadata.get(name) {
            for attr in &metadata.attributes {
                if let Attribute::Depends(deps) = attr {
                    return deps.clone();
                }
            }
        }
        Vec::new()
    }

    /// Check if a function is marked with the `@parallel` attribute
    #[must_use]
    pub fn is_parallel(&self, name: &str) -> bool {
        if let Some(metadata) = self.function_metadata.get(name) {
            for attr in &metadata.attributes {
                if matches!(attr, Attribute::Parallel) {
                    return true;
                }
            }
        }
        false
    }

    #[must_use]
    pub fn resolve_target(
        &self,
        function_name: &str,
        args: &[String],
    ) -> Option<(String, Vec<String>)> {
        // Direct match
        if self.simple_functions.contains_key(function_name)
            || self.block_functions.contains_key(function_name)
            || self.functions.contains_key(function_name)
        {
            return Some((function_name.to_string(), args.to_vec()));
        }

        // Subcommand match
        if !args.is_empty() {
            let nested_name = format!("{}:{}", function_name, args[0]);
            if self.simple_functions.contains_key(&nested_name)
                || self.block_functions.contains_key(&nested_name)
                || self.functions.contains_key(&nested_name)
            {
                return Some((nested_name, args[1..].to_vec()));
            }
        }

        // MCP sanitization match (__ -> :)
        if function_name.contains("__") {
            let with_colons = function_name.replace("__", ":");
            if self.simple_functions.contains_key(&with_colons)
                || self.block_functions.contains_key(&with_colons)
                || self.functions.contains_key(&with_colons)
            {
                return Some((with_colons, args.to_vec()));
            }
        }

        // Underscore replacement match (_ -> :)
        let with_colons = function_name.replace('_', ":");
        if with_colons != function_name
            && (self.simple_functions.contains_key(&with_colons)
                || self.block_functions.contains_key(&with_colons)
                || self.functions.contains_key(&with_colons))
        {
            return Some((with_colons, args.to_vec()));
        }

        None
    }

    /// Validate CLI arguments against the resolved target function's parameter signature.
    ///
    /// # Errors
    /// Returns [`ExitCodeError`] (code 2) when required arguments are missing,
    /// extra positional arguments are passed without a `...rest` parameter, or
    /// supplied arguments fail declared type validation.
    pub fn validate_function_args(
        &self,
        target_name: &str,
        args: &[String],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let params = self
            .function_metadata
            .get(target_name)
            .map_or(&[] as &[crate::ast::Parameter], |m| m.params.as_slice());
        Self::validate_params(target_name, params, args)
    }

    fn validate_params(
        function_name: &str,
        params: &[crate::ast::Parameter],
        args: &[String],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if params.is_empty() {
            return Ok(());
        }

        let has_rest = params.iter().any(|p| p.is_rest);
        if !has_rest && args.len() > params.len() {
            return Err(Box::new(ExitCodeError::usage(format!(
                "Too many arguments for '{function_name}': expected at most {}, got {}",
                params.len(),
                args.len()
            ))));
        }

        let mut missing = Vec::new();
        for (i, param) in params.iter().enumerate() {
            if param.is_rest {
                for arg in args.get(i..).unwrap_or(&[]) {
                    if let Err(expected) = utils::validate_param_value(&param.param_type, arg) {
                        return Err(Box::new(ExitCodeError::usage(format!(
                            "Invalid argument '{arg}' for parameter '{}' of '{function_name}': expected {expected}",
                            param.name
                        ))));
                    }
                }
                break;
            }

            if let Some(val) = args.get(i) {
                if let Err(expected) = utils::validate_param_value(&param.param_type, val) {
                    return Err(Box::new(ExitCodeError::usage(format!(
                        "Invalid argument '{val}' for parameter '{}' of '{function_name}': expected {expected}",
                        param.name
                    ))));
                }
            } else if param.default_value.is_none() {
                missing.push(param.name.as_str());
            }
        }

        if !missing.is_empty() {
            return Err(Box::new(ExitCodeError::usage(format!(
                "Missing required argument(s) for '{function_name}': {}",
                missing.join(", ")
            ))));
        }

        Ok(())
    }

    /// Executes a parsed program (AST).
    ///
    /// # Errors
    /// Returns an error if statement execution fails.
    pub fn execute(&mut self, program: Program) -> Result<(), Box<dyn std::error::Error>> {
        for statement in program.statements {
            self.execute_statement(statement)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn list_available_functions(&self) -> Vec<String> {
        let mut functions = Vec::new();

        // Collect simple functions
        for name in self.simple_functions.keys() {
            functions.push(name.clone());
        }

        // Collect block functions
        for name in self.block_functions.keys() {
            if !functions.contains(name) {
                functions.push(name.clone());
            }
        }

        // Collect full function definitions
        for name in self.functions.keys() {
            if !functions.contains(name) {
                functions.push(name.clone());
            }
        }

        // Sort for consistent output
        functions.sort();
        functions
    }

    /// Call a function without parentheses, trying multiple name resolution strategies
    ///
    /// This method attempts to match function names in different ways:
    /// 1. Direct match: `docker_shell` with args
    /// 2. If args exist, try first arg as subcommand: `docker` + `shell` -> `docker:shell`
    /// 3. Try replacing underscores with colons: `docker_shell` -> `docker:shell`
    ///
    /// # Errors
    ///
    /// Returns `Err` if:
    /// - The function is not found after trying all resolution strategies
    /// - The function execution fails
    pub fn call_function_without_parens(
        &mut self,
        function_name: &str,
        args: &[String],
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Strategy: try to match function names in different ways
        // 1. Direct match: "docker_shell" with args
        // 2. If args exist, try first arg as subcommand: "docker" + "shell" -> "docker:shell"
        // 3. Try replacing underscores with colons: "docker_shell" -> "docker:shell"

        // Try direct match first - simple functions
        if let Some(command_template) = self.simple_functions.get(function_name).cloned() {
            let attributes = self.get_simple_function_attributes(function_name).to_vec();
            return self.execute_simple_function(
                function_name,
                &command_template,
                args,
                &attributes,
            );
        }

        // Try direct match - block functions
        if let Some(commands) = self.block_functions.get(function_name).cloned() {
            let (attributes, shebang) = self.get_block_function_metadata(function_name);
            let shebang_owned = shebang.map(String::from);
            return self.execute_block_commands(
                function_name,
                &commands,
                args,
                &attributes,
                shebang_owned.as_deref(),
            );
        }

        // If we have args, try treating the first arg as a subcommand
        if !args.is_empty() {
            let nested_name = format!("{}:{}", function_name, args[0]);
            if let Some(command_template) = self.simple_functions.get(&nested_name).cloned() {
                let attributes = self.get_simple_function_attributes(&nested_name).to_vec();
                return self.execute_simple_function(
                    &nested_name,
                    &command_template,
                    &args[1..],
                    &attributes,
                );
            }
            if let Some(commands) = self.block_functions.get(&nested_name).cloned() {
                let (attributes, shebang) = self.get_block_function_metadata(&nested_name);
                let shebang_owned = shebang.map(String::from);
                return self.execute_block_commands(
                    &nested_name,
                    &commands,
                    &args[1..],
                    &attributes,
                    shebang_owned.as_deref(),
                );
            }
        }

        // Try replacing double underscores with colons (MCP sanitization convention)
        // e.g., "nested__function" -> "nested:function"
        if function_name.contains("__") {
            let with_colons = function_name.replace("__", ":");
            if let Some(command_template) = self.simple_functions.get(&with_colons).cloned() {
                let attributes = self.get_simple_function_attributes(&with_colons).to_vec();
                return self.execute_simple_function(
                    &with_colons,
                    &command_template,
                    args,
                    &attributes,
                );
            }
            if let Some(commands) = self.block_functions.get(&with_colons).cloned() {
                let (attributes, shebang) = self.get_block_function_metadata(&with_colons);
                let shebang_owned = shebang.map(String::from);
                return self.execute_block_commands(
                    &with_colons,
                    &commands,
                    args,
                    &attributes,
                    shebang_owned.as_deref(),
                );
            }
        }

        // Try replacing underscores with colons
        let with_colons = function_name.replace('_', ":");
        if with_colons != function_name {
            if let Some(command_template) = self.simple_functions.get(&with_colons).cloned() {
                let attributes = self.get_simple_function_attributes(&with_colons).to_vec();
                return self.execute_simple_function(
                    &with_colons,
                    &command_template,
                    args,
                    &attributes,
                );
            }
            if let Some(commands) = self.block_functions.get(&with_colons).cloned() {
                let (attributes, shebang) = self.get_block_function_metadata(&with_colons);
                let shebang_owned = shebang.map(String::from);
                return self.execute_block_commands(
                    &with_colons,
                    &commands,
                    args,
                    &attributes,
                    shebang_owned.as_deref(),
                );
            }
        }

        // Check for full function definitions
        if let Some(body) = self.functions.get(function_name).cloned() {
            for stmt in body {
                self.execute_statement(stmt)?;
            }
            return Ok(());
        }

        Err(format!("Function '{function_name}' not found").into())
    }

    /// Call a function with explicit arguments (parentheses syntax)
    ///
    /// # Errors
    ///
    /// Returns `Err` if:
    /// - The specified function is not found
    /// - The function execution fails
    pub fn call_function_with_args(
        &mut self,
        function_name: &str,
        args: &[String],
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Direct function call with args in parentheses
        // Try to find the function and execute it with substituted arguments

        if let Some(command_template) = self.simple_functions.get(function_name).cloned() {
            let attributes = self.get_simple_function_attributes(function_name).to_vec();
            return self.execute_simple_function(
                function_name,
                &command_template,
                args,
                &attributes,
            );
        }

        // Check for block function definitions
        if let Some(commands) = self.block_functions.get(function_name).cloned() {
            let (attributes, shebang) = self.get_block_function_metadata(function_name);
            let shebang_owned = shebang.map(String::from);
            return self.execute_block_commands(
                function_name,
                &commands,
                args,
                &attributes,
                shebang_owned.as_deref(),
            );
        }

        // Check for full function definitions
        if let Some(body) = self.functions.get(function_name).cloned() {
            for stmt in body {
                self.execute_statement(stmt)?;
            }
            return Ok(());
        }

        Err(format!("Function '{function_name}' not found").into())
    }

    fn substitute_args(&self, template: &str, args: &[String]) -> String {
        let mut result = template.to_string();

        // First, handle ${N:-default} patterns (must be done before simple $N)
        // This regex-like approach handles bash default value syntax
        let mut i = 0;
        while i < 10 {
            // Handle ${N:-default} - use arg if provided, else use default
            let pattern_with_default = format!("${{{}:-", i + 1);
            while let Some(start) = result.find(&pattern_with_default) {
                // Find the closing brace
                if let Some(end_offset) = result[start..].find('}') {
                    let end = start + end_offset;
                    let default_value = &result[start + pattern_with_default.len()..end];
                    let replacement = if i < args.len() {
                        args[i].clone()
                    } else {
                        default_value.to_string()
                    };
                    result = format!("{}{}{}", &result[..start], replacement, &result[end + 1..]);
                } else {
                    break;
                }
            }

            // Handle ${N} without default - same as $N
            let pattern_braced = format!("${{{}}}", i + 1);
            if let Some(arg) = args.get(i) {
                result = result.replace(&pattern_braced, arg);
            } else {
                result = result.replace(&pattern_braced, "");
            }

            i += 1;
        }

        // Replace simple $1, $2, $3, etc. with actual arguments
        for (i, arg) in args.iter().enumerate() {
            let placeholder = format!("${}", i + 1);
            result = result.replace(&placeholder, arg);
        }

        // Also support $@ for all arguments
        // Shell-quote each arg individually so they remain separate words
        if result.contains("$@") {
            let quoted = shell_quote_args(args);
            // Replace "$@" (with surrounding quotes) first, then bare $@
            result = result.replace("\"$@\"", &quoted);
            result = result.replace("$@", &quoted);
        }

        // Replace user-defined variables (e.g., $myvar)
        for (var_name, var_value) in &self.variables {
            let placeholder = format!("${var_name}");
            result = result.replace(&placeholder, var_value);
        }

        result
    }

    /// Substitute arguments using parameter definitions
    /// If params are defined, use named substitution; otherwise fall back to positional
    fn substitute_args_with_params(
        &self,
        template: &str,
        args: &[String],
        params: &[crate::ast::Parameter],
    ) -> String {
        if params.is_empty() {
            return self.substitute_args(template, args);
        }

        let mut result = template.to_string();

        for (i, param) in params.iter().enumerate() {
            if param.is_rest {
                // Rest parameter: shell-quote all remaining args individually
                let rest_args = if i < args.len() {
                    shell_quote_args(&args[i..])
                } else {
                    String::new()
                };
                result =
                    replace_var_word_boundary(&result, &format!("${}", param.name), &rest_args);
                result = result.replace(&format!("${{{}}}", param.name), &rest_args);
                // Also support "$@" and $@ for rest parameters
                result = result.replace("\"$@\"", &rest_args);
                result = result.replace("$@", &rest_args);
            } else {
                let value = if i < args.len() {
                    &args[i]
                } else if let Some(default) = &param.default_value {
                    default
                } else {
                    eprintln!("Warning: Missing required argument: {}", param.name);
                    ""
                };

                // Replace $name with word-boundary check (avoids $env matching $env_config)
                // ${name} is always safe (braces delimit the name)
                result = replace_var_word_boundary(&result, &format!("${}", param.name), value);
                result = result.replace(&format!("${{{}}}", param.name), value);
                result = replace_var_word_boundary(&result, &format!("${}", i + 1), value);
            }
        }

        result
    }

    fn execute_statement(
        &mut self,
        statement: Statement,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match statement {
            Statement::Assignment { name, value } => {
                let Expression::String(val) = value;
                self.variables.insert(name, val);
            }
            Statement::SimpleFunctionDef {
                name,
                params,
                command_template,
                attributes,
            } => {
                // Only store function if it matches the current platform
                if utils::matches_current_platform(&attributes) {
                    self.simple_functions.insert(name.clone(), command_template);
                    self.function_metadata.insert(
                        name,
                        FunctionMetadata {
                            attributes,
                            shebang: None,
                            params,
                        },
                    );
                }
            }
            Statement::BlockFunctionDef {
                name,
                params,
                commands,
                attributes,
                shebang,
            } => {
                // Only store function if it matches the current platform
                if utils::matches_current_platform(&attributes) {
                    self.block_functions.insert(name.clone(), commands);
                    self.function_metadata.insert(
                        name,
                        FunctionMetadata {
                            attributes,
                            shebang: shebang.clone(),
                            params,
                        },
                    );
                }
            }
            Statement::FunctionCall { name, args } => {
                // Call the function with the provided arguments
                self.call_function_with_args(&name, &args)?;
            }
            Statement::Command { command } => {
                // Substitute variables in the command before executing
                let substituted_command = self.substitute_args(&command, &[]);
                shell::execute_command(&substituted_command, &[])?;
            }
        }
        Ok(())
    }

    /// Resolve the interpreter for a given function
    fn resolve_function_interpreter(
        attributes: &[Attribute],
        shebang: Option<&str>,
    ) -> TranspilerInterpreter {
        // Check for @shell attribute
        for attr in attributes {
            if let Attribute::Shell(shell_type) = attr {
                return TranspilerInterpreter::from_shell_type(shell_type);
            }
        }

        // Check for shebang
        if let Some(shebang_str) = shebang
            && let Some(shell_type) = shell::resolve_shebang_interpreter(shebang_str)
        {
            return TranspilerInterpreter::from_shell_type(&shell_type);
        }

        // Default to platform default
        TranspilerInterpreter::default()
    }

    /// Resolve the source directory and working directory for a function
    ///
    /// # Errors
    ///
    /// Returns `Err` if the directory specified in `@cd` does not exist.
    fn resolve_source_and_cd_dirs(
        &self,
        attributes: &[Attribute],
    ) -> Result<(Option<PathBuf>, Option<PathBuf>), Box<dyn std::error::Error>> {
        let source_dir = attributes
            .iter()
            .find_map(|attr| match attr {
                Attribute::SourceDir(dir) => Some(PathBuf::from(dir)),
                _ => None,
            })
            .or_else(|| self.runfile_dir.clone());

        let cd_raw = attributes.iter().find_map(|attr| match attr {
            Attribute::Cd(dir) => Some(dir.as_str()),
            _ => None,
        });

        let cd_dir = if let Some(raw) = cd_raw {
            let expanded = if raw == "~" {
                crate::config::get_home_dir().unwrap_or_else(|| PathBuf::from("~"))
            } else if let Some(stripped) = raw.strip_prefix("~/") {
                crate::config::get_home_dir()
                    .map_or_else(|| PathBuf::from(raw), |h| h.join(stripped))
            } else {
                PathBuf::from(raw)
            };

            let resolved = if expanded.is_absolute() {
                expanded
            } else if let Some(base) = &source_dir {
                base.join(expanded)
            } else if let Some(base) = &self.runfile_dir {
                base.join(expanded)
            } else {
                expanded
            };

            if !resolved.is_dir() {
                return Err(format!(
                    "directory specified in @cd does not exist: {}",
                    resolved.display()
                )
                .into());
            }

            let canonical = resolved.canonicalize().unwrap_or(resolved);
            Some(canonical)
        } else {
            None
        };

        Ok((source_dir, cd_dir))
    }

    /// Execute a simple function with preambles for composition
    #[allow(clippy::too_many_lines)]
    fn execute_simple_function(
        &mut self,
        target_name: &str,
        command_template: &str,
        args: &[String],
        attributes: &[Attribute],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !self.show_script {
            self.validate_function_args(target_name, args)?;
        }

        let (source_dir, cd_dir) = self.resolve_source_and_cd_dirs(attributes)?;
        self.last_working_directory = cd_dir.as_ref().map(|p| p.display().to_string());

        // Determine the target interpreter
        let target_interpreter = Self::resolve_function_interpreter(attributes, None);

        // Create closure for resolve_interpreter
        let resolve_interpreter = |name: &str, attrs: &[Attribute], shebang: Option<&str>| {
            let _ = name;
            Self::resolve_function_interpreter(attrs, shebang)
        };

        // Collect all rewritable sibling names
        let rewritable_names = execution::collect_rewritable_siblings(
            target_name,
            &target_interpreter,
            &self.simple_functions,
            &self.block_functions,
            &self.function_metadata,
            &resolve_interpreter,
        );
        let sibling_names: Vec<&str> = rewritable_names.iter().map(String::as_str).collect();

        // Rewrite call sites in the command template
        let rewritten_body = transpiler::rewrite_call_sites(command_template, &sibling_names);

        // Build preambles
        let user_var_preamble =
            preamble::build_variable_preamble(&self.variables, &target_interpreter);
        let source_dir_line = source_dir
            .as_ref()
            .and_then(|p| p.to_str())
            .map(|dir| preamble::build_source_dir_preamble(dir, &target_interpreter));
        let runfile_dir_line = self
            .runfile_dir
            .as_ref()
            .and_then(|p| p.to_str())
            .map(|dir| preamble::build_runfile_dir_preamble(dir, &target_interpreter));
        let var_preamble = preamble::combine_with_builtin(source_dir_line, user_var_preamble);
        let var_preamble = preamble::combine_with_builtin(runfile_dir_line, var_preamble);
        let func_preamble = preamble::build_function_preamble(
            target_name,
            &target_interpreter,
            &self.simple_functions,
            &self.block_functions,
            &self.function_metadata,
            &resolve_interpreter,
        );

        // Get params from metadata for building locals
        let params = self
            .function_metadata
            .get(target_name)
            .map_or(&[] as &[crate::ast::Parameter], |m| m.params.as_slice());

        // Combine preambles and body — wrap in function for shell interpreters
        // so `return` works in the body
        let is_shell = matches!(
            target_interpreter,
            TranspilerInterpreter::Sh | TranspilerInterpreter::Bash | TranspilerInterpreter::Pwsh
        );

        // For shell functions with named params, use local variable assignment
        // instead of textual substitution — lets bash handle expansion natively
        let param_locals = if is_shell {
            preamble::build_shell_param_locals(params, &target_interpreter)
        } else {
            String::new()
        };

        let errexit = execution::errexit_prefix(&target_interpreter, attributes);

        if is_shell && !params.is_empty() {
            // Shell functions with named params: pass args natively via positional parameters
            let combined_script = execution::build_combined_script(
                var_preamble,
                func_preamble,
                rewritten_body,
                is_shell,
                &param_locals,
                errexit,
            );
            self.execute_with_mode_args(
                &combined_script,
                &target_interpreter,
                Some(command_template),
                args,
                cd_dir.as_deref(),
            )
        } else if is_shell {
            // Shell functions without named params:
            // For Sh/Bash, pass positional args natively via "$@" (`execute_with_mode_args`)
            // without running text-based positional substitution on the body so `$1`, `${1:-default}`,
            // `$@`, `"$@"`, `$#`, and `shift` work natively without corruption while keeping sibling
            // helper preambles intact. For PowerShell (`Pwsh`), fall back to body substitution.
            let is_pwsh = matches!(target_interpreter, TranspilerInterpreter::Pwsh);
            let body = if is_pwsh {
                self.substitute_args(&rewritten_body, args)
            } else {
                rewritten_body
            };
            let combined_script = execution::build_combined_script(
                var_preamble,
                func_preamble,
                body,
                is_shell,
                &param_locals,
                errexit,
            );
            let display_cmd = self.substitute_args(command_template, args);
            let shell_args: &[String] = if is_pwsh { &[] } else { args };
            self.execute_with_mode_args(
                &combined_script,
                &target_interpreter,
                Some(&display_cmd),
                shell_args,
                cd_dir.as_deref(),
            )
        } else {
            // Non-shell (polyglot): use textual substitution on the combined script
            let combined_script = execution::build_combined_script(
                var_preamble,
                func_preamble,
                rewritten_body,
                is_shell,
                &param_locals,
                errexit,
            );
            let substituted = self.substitute_args_with_params(&combined_script, args, params);
            let display_cmd = self.substitute_args_with_params(command_template, args, params);
            self.execute_with_mode(
                &substituted,
                &target_interpreter,
                Some(&display_cmd),
                cd_dir.as_deref(),
            )
        }
    }

    #[allow(clippy::too_many_lines)]
    fn execute_block_commands(
        &mut self,
        target_name: &str,
        commands: &[String],
        args: &[String],
        attributes: &[Attribute],
        shebang: Option<&str>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !self.show_script {
            self.validate_function_args(target_name, args)?;
        }

        let (source_dir, cd_dir) = self.resolve_source_and_cd_dirs(attributes)?;
        self.last_working_directory = cd_dir.as_ref().map(|p| p.display().to_string());

        // Determine the target interpreter
        let target_interpreter = Self::resolve_function_interpreter(attributes, shebang);

        // Get params from metadata for substitution
        let params: &[crate::ast::Parameter] = self
            .function_metadata
            .get(target_name)
            .map_or(&[] as &[crate::ast::Parameter], |m| m.params.as_slice());

        // Check if this is a polyglot language (Python, Node, Ruby)
        let is_polyglot = matches!(
            target_interpreter,
            TranspilerInterpreter::Python
                | TranspilerInterpreter::Python3
                | TranspilerInterpreter::Node
                | TranspilerInterpreter::Ruby
        );

        let full_script = commands.join("\n");

        if is_polyglot {
            let script = if shebang.is_some() {
                shell::strip_shebang(&full_script)
            } else {
                full_script
            };

            // Inject named arg variables from function parameters
            let arg_preamble = preamble::build_polyglot_arg_preamble(params, &target_interpreter);
            let script = if arg_preamble.is_empty() {
                script
            } else {
                format!("{arg_preamble}\n{script}")
            };

            // Inject __SOURCE_DIR__ built-in at the top of the polyglot script
            let script = if let Some(dir) = source_dir.as_ref().and_then(|p| p.to_str()) {
                let dir_line = preamble::build_source_dir_preamble(dir, &target_interpreter);
                format!("{dir_line}\n{script}")
            } else {
                script
            };

            // Inject __RUNFILE_DIR__ built-in at the top of the polyglot script
            let script = if let Some(dir) = self.runfile_dir.as_ref().and_then(|p| p.to_str()) {
                let dir_line = preamble::build_runfile_dir_preamble(dir, &target_interpreter);
                format!("{dir_line}\n{script}")
            } else {
                script
            };

            let substituted = self.substitute_args_with_params(&script, args, params);

            // Use execute_with_mode_polyglot for proper capture support with args
            return self.execute_with_mode_polyglot(
                &substituted,
                &target_interpreter,
                args,
                cd_dir.as_deref(),
            );
        }

        // For shell-compatible languages, build preamble and compose
        let resolve_interpreter = |name: &str, attrs: &[Attribute], shebang: Option<&str>| {
            let _ = name;
            Self::resolve_function_interpreter(attrs, shebang)
        };

        // Collect all rewritable sibling names
        let rewritable_names = execution::collect_rewritable_siblings(
            target_name,
            &target_interpreter,
            &self.simple_functions,
            &self.block_functions,
            &self.function_metadata,
            &resolve_interpreter,
        );
        let sibling_names: Vec<&str> = rewritable_names.iter().map(String::as_str).collect();

        // Rewrite call sites and build preambles
        let rewritten_body = transpiler::rewrite_call_sites(&full_script, &sibling_names);
        let user_var_preamble =
            preamble::build_variable_preamble(&self.variables, &target_interpreter);
        let source_dir_line = source_dir
            .as_ref()
            .and_then(|p| p.to_str())
            .map(|dir| preamble::build_source_dir_preamble(dir, &target_interpreter));
        let runfile_dir_line = self
            .runfile_dir
            .as_ref()
            .and_then(|p| p.to_str())
            .map(|dir| preamble::build_runfile_dir_preamble(dir, &target_interpreter));
        let var_preamble = preamble::combine_with_builtin(source_dir_line, user_var_preamble);
        let var_preamble = preamble::combine_with_builtin(runfile_dir_line, var_preamble);
        let func_preamble = preamble::build_function_preamble(
            target_name,
            &target_interpreter,
            &self.simple_functions,
            &self.block_functions,
            &self.function_metadata,
            &resolve_interpreter,
        );

        // For shell functions with named params, use local variable assignment
        let param_locals = preamble::build_shell_param_locals(params, &target_interpreter);

        // Combine preambles and body — always wrap for shell (polyglot returns early above)
        let errexit = execution::errexit_prefix(&target_interpreter, attributes);

        if params.is_empty() {
            // No named params: for Sh/Bash pass positional args natively via "$@"
            // (`execute_with_mode_args`) so `$1`, `${1:-default}`, `$@`, `"$@"`, `$#`,
            // and `shift` work natively without corrupting sibling helpers or quoted args.
            // For PowerShell (`Pwsh`), fall back to body substitution.
            let is_pwsh = matches!(target_interpreter, TranspilerInterpreter::Pwsh);
            let body = if is_pwsh {
                self.substitute_args(&rewritten_body, args)
            } else {
                rewritten_body
            };
            let display_cmd = self.substitute_args(&full_script, args);
            let combined_script = execution::build_combined_script(
                var_preamble,
                func_preamble,
                body,
                true,
                &param_locals,
                errexit,
            );
            let shell_args: &[String] = if is_pwsh { &[] } else { args };
            self.execute_with_mode_args(
                &combined_script,
                &target_interpreter,
                Some(&display_cmd),
                shell_args,
                cd_dir.as_deref(),
            )
        } else {
            // Shell functions with named params: pass args natively via positional parameters
            let combined_script = execution::build_combined_script(
                var_preamble,
                func_preamble,
                rewritten_body,
                true,
                &param_locals,
                errexit,
            );
            self.execute_with_mode_args(
                &combined_script,
                &target_interpreter,
                Some(&full_script),
                args,
                cd_dir.as_deref(),
            )
        }
    }

    /// Execute a command with the current output mode
    /// The `display_command` is shown in structured output instead of the full script (which may include preamble)
    /// Optional `shell_args` are passed as positional parameters to the shell (for native param handling)
    fn execute_with_mode(
        &mut self,
        script: &str,
        interpreter: &TranspilerInterpreter,
        display_command: Option<&str>,
        cd_dir: Option<&std::path::Path>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.execute_with_mode_args(script, interpreter, display_command, &[], cd_dir)
    }

    /// Execute a command with positional args passed natively to the shell
    fn execute_with_mode_args(
        &mut self,
        script: &str,
        interpreter: &TranspilerInterpreter,
        display_command: Option<&str>,
        shell_args: &[String],
        cd_dir: Option<&std::path::Path>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::ast::OutputMode;

        // Show-script mode: print and return without executing
        if self.show_script {
            println!("{script}");
            return Ok(());
        }

        // Track the interpreter for structured output context
        let (shell_cmd, shell_arg, interpreter_name) =
            shell::interpreter_to_shell_args(interpreter);
        self.last_interpreter_name = interpreter_name.to_string();

        match self.output_mode {
            OutputMode::Stream => {
                // Stream mode: execute with optional positional args
                shell::execute_single_shell_invocation_with_args(
                    script,
                    interpreter,
                    shell_args,
                    cd_dir,
                )
            }
            OutputMode::Capture | OutputMode::Structured => {
                // Capture mode: use the shell args we already have
                self.execute_with_mode_custom_args(
                    &shell_cmd,
                    shell_arg,
                    script,
                    display_command,
                    shell_args,
                    cd_dir,
                )
            }
        }
    }

    /// Execute a command with custom shell and capture output, with optional positional args
    fn execute_with_mode_custom_args(
        &mut self,
        shell_cmd: &str,
        shell_arg: &str,
        script: &str,
        display_command: Option<&str>,
        shell_args: &[String],
        cd_dir: Option<&std::path::Path>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let output = if shell_args.is_empty() {
            shell::execute_with_capture_and_args(
                script,
                shell_cmd,
                shell_arg,
                &[],
                display_command,
                cd_dir,
            )?
        } else {
            // For shell -c with positional args: bash -c "script" bash arg1 arg2
            // We prepend the interpreter name as $0
            let mut args_with_dollar0 = vec![shell_cmd.to_string()];
            args_with_dollar0.extend_from_slice(shell_args);
            shell::execute_with_capture_and_args(
                script,
                shell_cmd,
                shell_arg,
                &args_with_dollar0,
                display_command,
                cd_dir,
            )?
        };

        // Only print output in Capture mode (not Structured, where we format it later)
        if matches!(self.output_mode, crate::ast::OutputMode::Capture) {
            if !output.stdout.is_empty() {
                print!("{}", output.stdout);
            }
            if !output.stderr.is_empty() {
                eprint!("{}", output.stderr);
            }
        }

        // Check for errors
        if let Some(code) = output.exit_code
            && code != 0
        {
            self.add_captured_output(output);
            return Err(Box::new(ExitCodeError::silent(shell::normalize_exit_code(
                code,
            ))));
        }

        // Store the captured output
        self.add_captured_output(output);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn get_simple_functions(&self) -> &HashMap<String, String> {
        &self.simple_functions
    }

    #[cfg(test)]
    pub(crate) fn get_block_functions(&self) -> &HashMap<String, Vec<String>> {
        &self.block_functions
    }

    #[cfg(test)]
    pub(crate) fn get_variables(&self) -> &HashMap<String, String> {
        &self.variables
    }

    /// Execute a polyglot command with arguments (for Python, Node, Ruby)
    /// Arguments are passed as command-line arguments, accessible via sys.argv, process.argv, etc.
    fn execute_with_mode_polyglot(
        &mut self,
        script: &str,
        interpreter: &TranspilerInterpreter,
        args: &[String],
        cd_dir: Option<&std::path::Path>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::ast::OutputMode;

        // Show-script mode: print and return without executing
        if self.show_script {
            println!("{script}");
            return Ok(());
        }

        // Track the interpreter for structured output context
        let (shell_cmd, shell_arg, interpreter_name) =
            shell::interpreter_to_shell_args(interpreter);
        self.last_interpreter_name = interpreter_name.to_string();

        match self.output_mode {
            OutputMode::Stream => {
                // Stream mode: execute with arguments using the original path
                let exec_attributes = vec![crate::ast::Attribute::Shell(match interpreter {
                    TranspilerInterpreter::Python => crate::ast::ShellType::Python,
                    TranspilerInterpreter::Python3 => crate::ast::ShellType::Python3,
                    TranspilerInterpreter::Node => crate::ast::ShellType::Node,
                    TranspilerInterpreter::Ruby => crate::ast::ShellType::Ruby,
                    _ => crate::ast::ShellType::Sh,
                })];
                shell::execute_command_with_args(script, &exec_attributes, args, cd_dir)
            }
            OutputMode::Capture | OutputMode::Structured => {
                // Capture mode: capture output with arguments
                // For polyglot, the script IS the user command (no preamble), so pass None
                let output = shell::execute_with_capture_and_args(
                    script, &shell_cmd, shell_arg, args, None, cd_dir,
                )?;

                // Only print output in Capture mode
                if matches!(self.output_mode, OutputMode::Capture) {
                    if !output.stdout.is_empty() {
                        print!("{}", output.stdout);
                    }
                    if !output.stderr.is_empty() {
                        eprint!("{}", output.stderr);
                    }
                }

                // Check for errors
                if let Some(code) = output.exit_code
                    && code != 0
                {
                    self.add_captured_output(output);
                    return Err(Box::new(ExitCodeError::silent(shell::normalize_exit_code(
                        code,
                    ))));
                }

                // Store the captured output
                self.add_captured_output(output);
                Ok(())
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::ast::{
        Attribute, CommandOutput, Expression, OutputMode, Parameter, Program, ShellType, Statement,
    };

    #[test]
    fn test_replace_var_word_boundary_basic() {
        let result = replace_var_word_boundary("echo $env done", "$env", "prod");
        assert_eq!(result, "echo prod done");
    }

    #[test]
    fn test_replace_var_word_boundary_prevents_substring() {
        // $env should NOT match inside $env_config
        let result = replace_var_word_boundary("echo $env_config", "$env", "prod");
        assert_eq!(result, "echo $env_config");
    }

    #[test]
    fn test_replace_var_word_boundary_both_present() {
        let result = replace_var_word_boundary("echo $env $env_config", "$env", "prod");
        assert_eq!(result, "echo prod $env_config");
    }

    #[test]
    fn test_replace_var_word_boundary_end_of_string() {
        let result = replace_var_word_boundary("echo $env", "$env", "prod");
        assert_eq!(result, "echo prod");
    }

    #[test]
    fn test_replace_var_word_boundary_followed_by_punctuation() {
        let result = replace_var_word_boundary("echo $env/$env.txt", "$env", "prod");
        assert_eq!(result, "echo prod/prod.txt");
    }

    #[test]
    fn test_shell_quote_args_empty_arg() {
        let args = vec![String::new()];
        assert_eq!(shell_quote_args(&args), "''");
    }

    #[test]
    fn test_shell_quote_args_safe_chars() {
        let args = vec!["hello".to_string(), "world".to_string()];
        assert_eq!(shell_quote_args(&args), "hello world");
    }

    #[test]
    fn test_shell_quote_args_special_chars() {
        let args = vec!["hello world".to_string()];
        assert_eq!(shell_quote_args(&args), "'hello world'");
    }

    #[test]
    fn test_shell_quote_args_single_quote() {
        let args = vec!["it's".to_string()];
        assert_eq!(shell_quote_args(&args), "'it'\\''s'");
    }

    #[test]
    fn test_shell_quote_args_mixed() {
        let args = vec![
            "simple".to_string(),
            "with space".to_string(),
            "--flag=value".to_string(),
        ];
        assert_eq!(shell_quote_args(&args), "simple 'with space' --flag=value");
    }

    #[test]
    fn test_shell_quote_args_empty_slice() {
        let args: Vec<String> = vec![];
        assert_eq!(shell_quote_args(&args), "");
    }

    #[test]
    fn test_interpreter_new_default() {
        let interp = Interpreter::new();
        assert_eq!(interp.output_mode(), OutputMode::Stream);
        // The default interpreter name depends on what is available on the current platform;
        // it should be "bash" if bash is installed, otherwise "sh" (or "pwsh" on Windows).
        let expected = if cfg!(target_os = "windows") {
            if which::which("pwsh").is_ok() {
                "pwsh"
            } else {
                "powershell"
            }
        } else if which::which("bash").is_ok() {
            "bash"
        } else {
            "sh"
        };
        assert_eq!(interp.last_interpreter(), expected);
        assert!(interp.get_simple_functions().is_empty());
        assert!(interp.get_block_functions().is_empty());
        assert!(interp.get_variables().is_empty());
    }

    #[test]
    fn test_set_output_mode() {
        let mut interp = Interpreter::new();
        interp.set_output_mode(OutputMode::Capture);
        assert_eq!(interp.output_mode(), OutputMode::Capture);

        interp.set_output_mode(OutputMode::Structured);
        assert_eq!(interp.output_mode(), OutputMode::Structured);
    }

    #[test]
    fn test_take_captured_outputs() {
        let mut interp = Interpreter::new();
        let output = CommandOutput {
            command: "echo hi".to_string(),
            stdout: "hi\n".to_string(),
            stderr: String::new(),
            exit_code: Some(0),
            duration_ms: 10,
            started_at: 0,
        };
        interp.add_captured_output(output);

        let outputs = interp.take_captured_outputs();
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].command, "echo hi");

        // After take, buffer should be empty
        let outputs2 = interp.take_captured_outputs();
        assert!(outputs2.is_empty());
    }

    #[test]
    fn test_execute_assignment() {
        let mut interp = Interpreter::new();
        let program = Program {
            statements: vec![Statement::Assignment {
                name: "MY_VAR".to_string(),
                value: Expression::String("hello".to_string()),
            }],
        };
        interp.execute(program).unwrap();
        assert_eq!(interp.get_variables().get("MY_VAR").unwrap(), "hello");
    }

    #[test]
    fn test_execute_simple_function_def() {
        let mut interp = Interpreter::new();
        let program = Program {
            statements: vec![Statement::SimpleFunctionDef {
                name: "greet".to_string(),
                params: vec![],
                command_template: "echo hello".to_string(),
                attributes: vec![],
            }],
        };
        interp.execute(program).unwrap();
        assert!(interp.get_simple_functions().contains_key("greet"));
        assert_eq!(
            interp.get_simple_functions().get("greet").unwrap(),
            "echo hello"
        );
    }

    #[test]
    fn test_execute_block_function_def() {
        let mut interp = Interpreter::new();
        let program = Program {
            statements: vec![Statement::BlockFunctionDef {
                name: "build".to_string(),
                params: vec![],
                commands: vec!["echo step1".to_string(), "echo step2".to_string()],
                attributes: vec![],
                shebang: None,
            }],
        };
        interp.execute(program).unwrap();
        assert!(interp.get_block_functions().contains_key("build"));
        assert_eq!(interp.get_block_functions()["build"].len(), 2);
    }

    #[test]
    fn test_list_available_functions_empty() {
        let interp = Interpreter::new();
        assert_eq!(interp.list_available_functions(), Vec::<String>::new());
    }

    #[test]
    fn test_list_available_functions_sorted() {
        let mut interp = Interpreter::new();
        let program = Program {
            statements: vec![
                Statement::SimpleFunctionDef {
                    name: "zebra".to_string(),
                    params: vec![],
                    command_template: "echo z".to_string(),
                    attributes: vec![],
                },
                Statement::SimpleFunctionDef {
                    name: "alpha".to_string(),
                    params: vec![],
                    command_template: "echo a".to_string(),
                    attributes: vec![],
                },
                Statement::BlockFunctionDef {
                    name: "middle".to_string(),
                    params: vec![],
                    commands: vec!["echo m".to_string()],
                    attributes: vec![],
                    shebang: None,
                },
            ],
        };
        interp.execute(program).unwrap();

        let funcs = interp.list_available_functions();
        assert_eq!(funcs, vec!["alpha", "middle", "zebra"]);
    }

    #[test]
    fn test_call_function_not_found() {
        let mut interp = Interpreter::new();
        let result = interp.call_function_without_parens("nonexistent", &[]);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Function 'nonexistent' not found")
        );
    }

    #[test]
    fn test_call_function_with_args_not_found() {
        let mut interp = Interpreter::new();
        let result = interp.call_function_with_args("nonexistent", &[]);
        assert!(result.is_err());
    }

    #[test]
    fn test_substitute_args_positional() {
        let interp = Interpreter::new();
        let result =
            interp.substitute_args("echo $1 $2", &["hello".to_string(), "world".to_string()]);
        assert_eq!(result, "echo hello world");
    }

    #[test]
    fn test_substitute_args_all_args() {
        let interp = Interpreter::new();
        let result = interp.substitute_args("echo $@", &["a".to_string(), "b".to_string()]);
        assert_eq!(result, "echo a b");
    }

    #[test]
    fn test_substitute_args_default_value() {
        let interp = Interpreter::new();
        let result = interp.substitute_args("echo ${1:-default_val}", &[]);
        assert_eq!(result, "echo default_val");
    }

    #[test]
    fn test_substitute_args_default_value_with_arg() {
        let interp = Interpreter::new();
        let result = interp.substitute_args("echo ${1:-default_val}", &["provided".to_string()]);
        assert_eq!(result, "echo provided");
    }

    #[test]
    fn test_substitute_args_braced() {
        let interp = Interpreter::new();
        let result = interp.substitute_args("echo ${1} ${2}", &["a".to_string(), "b".to_string()]);
        assert_eq!(result, "echo a b");
    }

    #[test]
    fn test_substitute_args_braced_missing() {
        let interp = Interpreter::new();
        let result = interp.substitute_args("echo ${1} ${2}", &["a".to_string()]);
        assert_eq!(result, "echo a ");
    }

    #[test]
    fn test_substitute_args_with_variables() {
        let mut interp = Interpreter::new();
        interp
            .variables
            .insert("MY_VAR".to_string(), "value".to_string());
        let result = interp.substitute_args("echo $MY_VAR", &[]);
        assert_eq!(result, "echo value");
    }

    #[test]
    fn test_substitute_args_with_params_named() {
        let interp = Interpreter::new();
        let params = vec![
            Parameter {
                name: "name".to_string(),
                param_type: crate::ast::ArgType::String,
                default_value: None,
                is_rest: false,
            },
            Parameter {
                name: "greeting".to_string(),
                param_type: crate::ast::ArgType::String,
                default_value: Some("hello".to_string()),
                is_rest: false,
            },
        ];
        let result = interp.substitute_args_with_params(
            "echo $greeting $name",
            &["world".to_string()],
            &params,
        );
        assert_eq!(result, "echo hello world");
    }

    #[test]
    fn test_substitute_args_with_params_rest() {
        let interp = Interpreter::new();
        let params = vec![Parameter {
            name: "args".to_string(),
            param_type: crate::ast::ArgType::String,
            default_value: None,
            is_rest: true,
        }];
        let result = interp.substitute_args_with_params(
            "echo $args",
            &["a".to_string(), "b".to_string(), "c".to_string()],
            &params,
        );
        assert_eq!(result, "echo a b c");
    }

    #[test]
    fn test_substitute_args_with_params_fallback_positional() {
        let interp = Interpreter::new();
        // Empty params should fall back to positional substitution
        let result = interp.substitute_args_with_params(
            "echo $1 $2",
            &["hello".to_string(), "world".to_string()],
            &[],
        );
        assert_eq!(result, "echo hello world");
    }

    #[test]
    fn test_resolve_function_interpreter_default() {
        let result = Interpreter::resolve_function_interpreter(&[], None);
        assert_eq!(result, TranspilerInterpreter::default());
    }

    #[test]
    fn test_resolve_function_interpreter_shell_attribute() {
        let attrs = vec![Attribute::Shell(ShellType::Python)];
        let result = Interpreter::resolve_function_interpreter(&attrs, None);
        assert_eq!(result, TranspilerInterpreter::Python);
    }

    #[test]
    fn test_resolve_function_interpreter_shebang() {
        let result = Interpreter::resolve_function_interpreter(&[], Some("/usr/bin/env node"));
        assert_eq!(result, TranspilerInterpreter::Node);
    }

    #[test]
    fn test_resolve_function_interpreter_attribute_overrides_shebang() {
        let attrs = vec![Attribute::Shell(ShellType::Ruby)];
        let result =
            Interpreter::resolve_function_interpreter(&attrs, Some("/usr/bin/env python3"));
        // Attribute should take precedence
        assert_eq!(result, TranspilerInterpreter::Ruby);
    }

    #[test]
    fn test_execute_simple_function_call() {
        let mut interp = Interpreter::new();
        // Define and call a simple function
        let program = Program {
            statements: vec![
                Statement::SimpleFunctionDef {
                    name: "greet".to_string(),
                    params: vec![],
                    command_template: "echo hello".to_string(),
                    attributes: vec![],
                },
                Statement::FunctionCall {
                    name: "greet".to_string(),
                    args: vec![],
                },
            ],
        };
        // This calls shell commands, should work on any Unix system
        let result = interp.execute(program);
        assert!(result.is_ok());
    }

    #[test]
    fn test_call_function_double_underscore_resolution() {
        let mut interp = Interpreter::new();
        interp
            .simple_functions
            .insert("nested:func".to_string(), "echo nested".to_string());
        interp.function_metadata.insert(
            "nested:func".to_string(),
            FunctionMetadata {
                attributes: vec![],
                shebang: None,
                params: vec![],
            },
        );

        // Should resolve nested__func -> nested:func
        let result = interp.call_function_without_parens("nested__func", &[]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_call_function_underscore_to_colon_resolution() {
        let mut interp = Interpreter::new();
        interp
            .simple_functions
            .insert("docker:build".to_string(), "echo building".to_string());
        interp.function_metadata.insert(
            "docker:build".to_string(),
            FunctionMetadata {
                attributes: vec![],
                shebang: None,
                params: vec![],
            },
        );

        // Should resolve docker_build -> docker:build
        let result = interp.call_function_without_parens("docker_build", &[]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_call_function_subcommand_resolution() {
        let mut interp = Interpreter::new();
        interp
            .simple_functions
            .insert("docker:shell".to_string(), "echo shell".to_string());
        interp.function_metadata.insert(
            "docker:shell".to_string(),
            FunctionMetadata {
                attributes: vec![],
                shebang: None,
                params: vec![],
            },
        );

        // Calling "docker" with arg "shell" should resolve to docker:shell
        let result = interp.call_function_without_parens("docker", &["shell".to_string()]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_execute_os_filtered_function() {
        let mut interp = Interpreter::new();
        // Windows function on Linux - should be skipped
        let program = Program {
            statements: vec![Statement::SimpleFunctionDef {
                name: "win_only".to_string(),
                params: vec![],
                command_template: "echo windows".to_string(),
                attributes: vec![Attribute::Os(crate::ast::OsPlatform::Windows)],
            }],
        };
        interp.execute(program).unwrap();

        if cfg!(not(target_os = "windows")) {
            // Function should not be registered
            assert!(!interp.get_simple_functions().contains_key("win_only"));
        }
    }

    #[test]
    fn test_get_simple_function_attributes() {
        let mut interp = Interpreter::new();
        interp
            .simple_functions
            .insert("test".to_string(), "echo test".to_string());
        interp.function_metadata.insert(
            "test".to_string(),
            FunctionMetadata {
                attributes: vec![Attribute::Shell(ShellType::Bash)],
                shebang: None,
                params: vec![],
            },
        );

        let attrs = interp.get_simple_function_attributes("test");
        assert_eq!(attrs.len(), 1);
        assert!(matches!(attrs[0], Attribute::Shell(ShellType::Bash)));

        // Non-existent function returns empty slice
        let attrs = interp.get_simple_function_attributes("nonexistent");
        assert_eq!(attrs, []);
    }

    #[test]
    fn test_get_block_function_metadata() {
        let mut interp = Interpreter::new();
        interp.function_metadata.insert(
            "build".to_string(),
            FunctionMetadata {
                attributes: vec![Attribute::Shell(ShellType::Bash)],
                shebang: Some("#!/bin/bash".to_string()),
                params: vec![],
            },
        );

        let (attrs, shebang) = interp.get_block_function_metadata("build");
        assert_eq!(attrs.len(), 1);
        assert_eq!(shebang, Some("#!/bin/bash"));

        // Non-existent function
        let (attrs, shebang) = interp.get_block_function_metadata("nonexistent");
        assert_eq!(attrs, Vec::<crate::ast::Attribute>::new());
        assert!(shebang.is_none());
    }

    #[test]
    fn test_validate_params_missing_required() {
        use crate::ast::{ArgType, Parameter};

        let params = vec![
            Parameter {
                name: "env".to_string(),
                param_type: ArgType::String,
                default_value: None,
                is_rest: false,
            },
            Parameter {
                name: "target".to_string(),
                param_type: ArgType::String,
                default_value: None,
                is_rest: false,
            },
            Parameter {
                name: "tag".to_string(),
                param_type: ArgType::String,
                default_value: Some("latest".to_string()),
                is_rest: false,
            },
        ];

        let err = Interpreter::validate_params("deploy", &params, &[]).unwrap_err();
        let exit_err = err.downcast_ref::<ExitCodeError>().unwrap();
        assert_eq!(exit_err.code, 2);
        let msg = exit_err.message.as_deref().unwrap();
        assert!(msg.contains("deploy"), "msg: {msg}");
        assert!(msg.contains("env, target"), "msg: {msg}");

        assert!(
            Interpreter::validate_params("deploy", &params, &["prod".into(), "api".into()]).is_ok()
        );
    }

    #[test]
    fn test_validate_params_typed_and_optional() {
        use crate::ast::{ArgType, Parameter};

        let params = vec![
            Parameter {
                name: "min".to_string(),
                param_type: ArgType::Integer,
                default_value: Some("500".to_string()),
                is_rest: false,
            },
            Parameter {
                name: "label".to_string(),
                param_type: ArgType::String,
                default_value: Some(String::new()),
                is_rest: false,
            },
        ];

        // Omitted optional integer succeeds
        assert!(Interpreter::validate_params("q", &params, &[]).is_ok());
        // Valid integer and explicit empty string for str succeed
        assert!(Interpreter::validate_params("q", &params, &["42".into(), String::new()]).is_ok());

        // Invalid integer fails with code 2 and descriptive message
        let err = Interpreter::validate_params("q", &params, &["abc".into()]).unwrap_err();
        let exit_err = err.downcast_ref::<ExitCodeError>().unwrap();
        assert_eq!(exit_err.code, 2);
        let msg = exit_err.message.as_deref().unwrap();
        assert!(msg.contains('q'), "msg: {msg}");
        assert!(msg.contains("min"), "msg: {msg}");
        assert!(msg.contains("abc"), "msg: {msg}");
        assert!(msg.contains("integer"), "msg: {msg}");
    }

    #[test]
    fn test_validate_params_rest_typed_and_empty() {
        use crate::ast::{ArgType, Parameter};

        let params = vec![Parameter {
            name: "ids".to_string(),
            param_type: ArgType::Integer,
            default_value: None,
            is_rest: true,
        }];

        // Rest param with zero args succeeds
        assert!(Interpreter::validate_params("batch", &params, &[]).is_ok());
        // Rest param with valid args succeeds
        assert!(Interpreter::validate_params("batch", &params, &["1".into(), "2".into()]).is_ok());
        // Rest param with invalid item fails
        let err = Interpreter::validate_params("batch", &params, &["1".into(), "bad".into()])
            .unwrap_err();
        let exit_err = err.downcast_ref::<ExitCodeError>().unwrap();
        assert_eq!(exit_err.code, 2);
    }

    #[test]
    fn test_validate_params_rejects_extra_positional_args() {
        use crate::ast::{ArgType, Parameter};

        let params = vec![
            Parameter {
                name: "env".to_string(),
                param_type: ArgType::String,
                default_value: None,
                is_rest: false,
            },
            Parameter {
                name: "tag".to_string(),
                param_type: ArgType::String,
                default_value: Some("latest".to_string()),
                is_rest: false,
            },
        ];

        let err = Interpreter::validate_params(
            "deploy",
            &params,
            &["prod".into(), "v1".into(), "extra".into()],
        )
        .unwrap_err();
        let exit_err = err.downcast_ref::<ExitCodeError>().unwrap();
        assert_eq!(exit_err.code, 2);
        let msg = exit_err.message.as_deref().unwrap();
        assert!(msg.contains("deploy"), "msg: {msg}");
        assert!(msg.contains('2'), "msg: {msg}");
        assert!(msg.contains('3'), "msg: {msg}");
    }

    #[test]
    fn test_validate_params_allows_rest_and_empty_signatures() {
        use crate::ast::{ArgType, Parameter};

        let rest_params = vec![
            Parameter {
                name: "first".to_string(),
                param_type: ArgType::String,
                default_value: None,
                is_rest: false,
            },
            Parameter {
                name: "rest".to_string(),
                param_type: ArgType::String,
                default_value: None,
                is_rest: true,
            },
        ];
        assert!(
            Interpreter::validate_params(
                "wrap",
                &rest_params,
                &["cmd".into(), "a".into(), "b".into(), "c".into()]
            )
            .is_ok()
        );
        assert!(
            Interpreter::validate_params("legacy", &[], &["a".into(), "b".into(), "c".into()])
                .is_ok()
        );
    }
}
