#![allow(clippy::unwrap_used)]
#![allow(clippy::expect_used)]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Helper to get the compiled binary path
fn get_binary_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_run"))
}

/// Helper to create a temporary directory for tests
fn create_temp_dir() -> tempfile::TempDir {
    tempfile::TempDir::new().unwrap()
}

/// Helper to get PATH that includes the binary's directory.
/// This is needed for tests that use incompatible wrappers, which call `run` as a subprocess.
fn get_path_with_binary() -> String {
    let binary = get_binary_path();
    let binary_dir = binary.parent().unwrap();
    let current_path = env::var("PATH").unwrap_or_default();
    format!("{}:{}", binary_dir.display(), current_path)
}

/// Helper to create a Runfile in a directory
fn create_runfile(dir: &std::path::Path, content: &str) {
    let runfile_path = dir.join("Runfile");
    fs::write(runfile_path, content).unwrap();
}

#[test]
fn test_simple_function_composition() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
build() echo "building"
test() echo "testing"

ci() {
    build
    test
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("ci")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("building"), "Expected 'building' in output");
    assert!(stdout.contains("testing"), "Expected 'testing' in output");
}

#[test]
fn test_block_function_composition() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
build() {
    echo "building step 1"
    echo "building step 2"
}

test() {
    echo "testing step 1"
    echo "testing step 2"
}

ci() {
    build
    test
    echo "ci complete"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("ci")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("building step 1"),
        "Expected 'building step 1' in output"
    );
    assert!(
        stdout.contains("building step 2"),
        "Expected 'building step 2' in output"
    );
    assert!(
        stdout.contains("testing step 1"),
        "Expected 'testing step 1' in output"
    );
    assert!(
        stdout.contains("testing step 2"),
        "Expected 'testing step 2' in output"
    );
    assert!(
        stdout.contains("ci complete"),
        "Expected 'ci complete' in output"
    );
}

#[test]
fn test_colon_function_composition() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
docker:build() echo "docker build"
docker:push() echo "docker push"

deploy() {
    docker:build
    docker:push
    echo "deploy complete"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("deploy")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("docker build"),
        "Expected 'docker build' in output"
    );
    assert!(
        stdout.contains("docker push"),
        "Expected 'docker push' in output"
    );
    assert!(
        stdout.contains("deploy complete"),
        "Expected 'deploy complete' in output"
    );
}

#[test]
fn test_variable_injection() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
VERSION="1.0.0"
PROJECT="myapp"

build() echo "Building $PROJECT v$VERSION"

info() {
    build
    echo "Project: $PROJECT"
    echo "Version: $VERSION"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("info")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("Building myapp v1.0.0"),
        "Expected variable substitution in build"
    );
    assert!(
        stdout.contains("Project: myapp"),
        "Expected PROJECT variable"
    );
    assert!(
        stdout.contains("Version: 1.0.0"),
        "Expected VERSION variable"
    );
}

#[test]
fn test_argument_passing_in_composed_functions() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
greet() echo "Hello, $1!"

welcome() {
    greet "$1"
    echo "Welcome to the system"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("welcome")
        .arg("Alice")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("Hello, Alice!"),
        "Expected argument passed to composed function"
    );
    assert!(
        stdout.contains("Welcome to the system"),
        "Expected welcome message"
    );
}

#[test]
fn test_mixed_simple_and_block_composition() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
simple() echo "simple function"

block() {
    echo "block function line 1"
    echo "block function line 2"
}

mixed() {
    simple
    block
    echo "mixed complete"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("mixed")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("simple function"),
        "Expected simple function output"
    );
    assert!(
        stdout.contains("block function line 1"),
        "Expected block function output"
    );
    assert!(
        stdout.contains("block function line 2"),
        "Expected block function output"
    );
    assert!(stdout.contains("mixed complete"), "Expected mixed complete");
}

#[test]
fn test_multiple_levels_of_composition() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
level1() echo "level 1"

level2() {
    level1
    echo "level 2"
}

level3() {
    level2
    echo "level 3"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("level3")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("level 1"), "Expected level 1 output");
    assert!(stdout.contains("level 2"), "Expected level 2 output");
    assert!(stdout.contains("level 3"), "Expected level 3 output");
}

#[test]
fn test_error_propagation() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
fail() false

catch() {
    fail || echo "caught error"
    echo "continue after error"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("catch")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    // Should succeed because we catch the error
    assert!(
        output.status.success(),
        "Command should succeed with error handling"
    );
    assert!(stdout.contains("caught error"), "Expected error handling");
    assert!(
        stdout.contains("continue after error"),
        "Expected continuation"
    );
}

#[test]
fn test_function_with_default_args() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
server() echo "Starting server on port ${1:-8080}"

start() {
    server
    echo "Server started"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("start")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("Starting server on port 8080"),
        "Expected default port 8080"
    );
}

#[test]
fn test_complex_colon_names() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
app:build() echo "app build"
app:test() echo "app test"
app:deploy() echo "app deploy"

app:ci() {
    app:build
    app:test
    app:deploy
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("app:ci")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("app build"), "Expected app build");
    assert!(stdout.contains("app test"), "Expected app test");
    assert!(stdout.contains("app deploy"), "Expected app deploy");
}

#[test]
fn test_no_composition_without_preamble() {
    // Test that a function without composition still works
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
standalone() {
    echo "line 1"
    echo "line 2"
    echo "line 3"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("standalone")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("line 1"), "Expected line 1");
    assert!(stdout.contains("line 2"), "Expected line 2");
    assert!(stdout.contains("line 3"), "Expected line 3");
}

#[test]
fn test_variables_and_composition() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
ENV="production"
TAG="v1.0.0"

docker:build() echo "docker build -t myapp:$TAG"
docker:tag() echo "docker tag myapp:$TAG myapp:latest"

deploy:production() {
    docker:build
    docker:tag
    echo "Deploying to $ENV"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("deploy:production")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("docker build -t myapp:v1.0.0"),
        "Expected TAG variable in build"
    );
    assert!(
        stdout.contains("docker tag myapp:v1.0.0 myapp:latest"),
        "Expected TAG variable in tag"
    );
    assert!(
        stdout.contains("Deploying to production"),
        "Expected ENV variable"
    );
}

#[test]
fn test_shell_calling_incompatible_colon_function_node() {
    // Test that a shell function can call a node function with colon notation
    // This should generate a wrapper function that calls `run node hello`
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
# @shell node
node:greet() {
    console.log("Hello from Node.js!");
}

wrapper() {
    echo "Before node call"
    node:greet
    echo "After node call"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("wrapper")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .env("PATH", get_path_with_binary())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("Before node call"),
        "Expected 'Before node call' in output"
    );
    assert!(
        stdout.contains("Hello from Node.js!"),
        "Expected Node.js output"
    );
    assert!(
        stdout.contains("After node call"),
        "Expected 'After node call' in output"
    );
}

#[test]
fn test_shell_calling_incompatible_colon_function_python() {
    // Test that a shell function can call a python function with colon notation
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
# @shell python
python:count() {
    for i in range(3):
        print(f"Count: {i}")
}

wrapper() {
    echo "Before python call"
    python:count
    echo "After python call"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("wrapper")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .env("PATH", get_path_with_binary())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("Before python call"),
        "Expected 'Before python call' in output"
    );
    assert!(stdout.contains("Count: 0"), "Expected Python count output");
    assert!(stdout.contains("Count: 1"), "Expected Python count output");
    assert!(stdout.contains("Count: 2"), "Expected Python count output");
    assert!(
        stdout.contains("After python call"),
        "Expected 'After python call' in output"
    );
}

#[test]
fn test_shell_calling_multiple_incompatible_functions() {
    // Test that a shell function can call multiple incompatible functions
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
# @shell node
node:hello() {
    console.log("Hello from Node!");
}

# @shell python
python:hello() {
    print("Hello from Python!")
}

multi_call() {
    echo "Starting multi-language calls"
    node:hello
    python:hello
    echo "All calls complete"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("multi_call")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .env("PATH", get_path_with_binary())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("Starting multi-language calls"),
        "Expected start message"
    );
    assert!(
        stdout.contains("Hello from Node!"),
        "Expected Node.js output"
    );
    assert!(
        stdout.contains("Hello from Python!"),
        "Expected Python output"
    );
    assert!(
        stdout.contains("All calls complete"),
        "Expected completion message"
    );
}

#[test]
fn test_mixed_compatible_and_incompatible_calls() {
    // Test mixing compatible (shell) and incompatible (polyglot) function calls
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
# Compatible shell function
build() echo "building..."

# Incompatible node function
# @shell node
node:validate() {
    console.log("Validating with Node.js...");
}

# Main function calls both
ci() {
    build
    node:validate
    echo "CI complete"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("ci")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .env("PATH", get_path_with_binary())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("building..."), "Expected build output");
    assert!(
        stdout.contains("Validating with Node.js..."),
        "Expected Node.js validation output"
    );
    assert!(
        stdout.contains("CI complete"),
        "Expected CI complete message"
    );
}

#[test]
fn test_incompatible_function_without_colon_not_wrapped() {
    // Functions without colons should NOT be wrapped (they'll fail if called directly)
    // This test verifies that only colon-named functions get wrappers
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
# Shell function that works fine
shell_func() echo "shell works"

# Python function without colon - cannot be called from shell directly
# @shell python
python_only() {
    print("python only")
}

# This should work because it only calls shell_func
safe_caller() {
    shell_func
    echo "done"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("safe_caller")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("shell works"), "Expected shell_func output");
    assert!(stdout.contains("done"), "Expected done message");
}

#[test]
fn test_nested_colon_function_composition_with_polyglot() {
    // Test deeply nested colon functions mixing shell and polyglot
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
# Shell functions
app:start() echo "app starting"
app:stop() echo "app stopping"

# Node function
# @shell node
node:healthcheck() {
    console.log("Healthcheck: OK");
}

# Orchestrator
deploy:full() {
    app:start
    node:healthcheck
    app:stop
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("deploy:full")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .env("PATH", get_path_with_binary())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("app starting"), "Expected app:start output");
    assert!(
        stdout.contains("Healthcheck: OK"),
        "Expected node:healthcheck output"
    );
    assert!(stdout.contains("app stopping"), "Expected app:stop output");
}

#[test]
fn test_compatible_preamble_function_calling_incompatible_colon_function() {
    // Test that a compatible preamble function (e.g., app:build) can call
    // an incompatible colon function (e.g., node:validate) via the generated wrapper.
    // This verifies that incompatible colon sibling call sites are rewritten
    // inside preamble functions, not just in the main body.
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
# Compatible shell function that calls an incompatible colon function
app:build() {
    echo "building app"
    node:validate
    echo "build complete"
}

# Incompatible node function
# @shell node
node:validate() {
    console.log("Validation passed!");
}

# Main function calls the compatible colon function
deploy() {
    app:build
    echo "deploy done"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("deploy")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .env("PATH", get_path_with_binary())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("building app"),
        "Expected 'building app' in output"
    );
    assert!(
        stdout.contains("Validation passed!"),
        "Expected Node.js validation output from preamble function"
    );
    assert!(
        stdout.contains("build complete"),
        "Expected 'build complete' in output"
    );
    assert!(
        stdout.contains("deploy done"),
        "Expected 'deploy done' in output"
    );
}

#[test]
fn test_double_underscore_resolves_to_colon_function() {
    // Test that calling a function with double underscores (MCP sanitized name)
    // resolves to the original colon-named function.
    // e.g., "run app__build" should find and execute "app:build"
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
app:build() echo "app build executed"
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("app__build")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("app build executed"),
        "Expected double underscore to resolve to colon function"
    );
}

#[test]
fn test_heredoc_in_composed_function() {
    // Heredoc content and closing delimiter must not be indented when
    // the function body is transpiled into a preamble for composition.
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let out_file = temp_dir.path().join("heredoc_out.txt");

    let runfile = format!(
        r#"
write_config() {{
    cat > {} <<EOF
KEY=value
LINE2=other
EOF
    echo "config written"
}}

deploy() {{
    write_config
    echo "deploy done"
}}
"#,
        out_file.display()
    );
    create_runfile(temp_dir.path(), &runfile);

    let output = Command::new(&binary)
        .arg("deploy")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "Command failed (stderr: {stderr})");
    assert!(
        stdout.contains("config written"),
        "Expected 'config written' in output, got: {stdout}"
    );
    assert!(
        stdout.contains("deploy done"),
        "Expected 'deploy done' in output, got: {stdout}"
    );

    let content = fs::read_to_string(&out_file).expect("heredoc output file should exist");
    assert!(
        content.contains("KEY=value"),
        "Heredoc content should be written verbatim, got: {content}"
    );
    assert!(
        content.contains("LINE2=other"),
        "Heredoc content should be written verbatim, got: {content}"
    );
}

#[test]
fn test_helper_function_positional_args_preserved_at_runtime() {
    // Regression test: top-level helper functions that use ${1:-default} positional
    // argument syntax should NOT have those patterns resolved at script-generation
    // time. They must remain as shell expressions that the runtime resolves when
    // the helper is actually called.
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
_helper() {
    echo "arg1=${1:-default}"
}

# @desc Test with named param
test_with_param(val: str = "hello") {
    _helper "$val"
}

# @desc Test without named param
test_no_param() {
    _helper "$1"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    // Named param: default value
    let output = Command::new(&binary)
        .arg("test_with_param")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("arg1=hello"),
        "Expected helper to receive default val 'hello', got: {stdout}"
    );

    // Named param: explicit value
    let output = Command::new(&binary)
        .arg("test_with_param")
        .arg("world")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("arg1=world"),
        "Expected helper to receive 'world', got: {stdout}"
    );

    // No named param: no args -> helper uses its default
    let output = Command::new(&binary)
        .arg("test_no_param")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("arg1=default"),
        "Expected helper positional default 'default' when no arg passed, got: {stdout}"
    );

    // No named param: with arg -> helper receives it
    let output = Command::new(&binary)
        .arg("test_no_param")
        .arg("runtime_value")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("arg1=runtime_value"),
        "Expected helper to receive 'runtime_value', got: {stdout}"
    );
}

#[test]
fn test_helper_function_multiple_positional_args_preserved_at_runtime() {
    // Regression test: helper functions that forward all positional args ($@) or
    // multiple positional args ($1, $2, ...) should receive them at runtime.
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
_multi_helper() {
    echo "count=$#"
    echo "all=$@"
    echo "first=${1:-none}"
    echo "second=${2:-none}"
}

caller() {
    _multi_helper "$@"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    // No args: helper uses its defaults
    let output = Command::new(&binary)
        .arg("caller")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("first=none"),
        "Expected helper positional default 'none', got: {stdout}"
    );
    assert!(
        stdout.contains("second=none"),
        "Expected helper positional default 'none', got: {stdout}"
    );

    // Two args: helper receives both
    let output = Command::new(&binary)
        .arg("caller")
        .arg("alpha")
        .arg("beta")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("first=alpha"),
        "Expected helper to receive 'alpha' as first arg, got: {stdout}"
    );
    assert!(
        stdout.contains("second=beta"),
        "Expected helper to receive 'beta' as second arg, got: {stdout}"
    );
}

#[test]
fn test_sibling_shell_named_params_and_defaults() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
simple_sub(env: str, tag = "latest") echo "simple:$env:$tag"

block_sub(name: str, role = "viewer") {
    echo "block:$name:$role"
}

workflow(target: str) {
    simple_sub "$target"
    simple_sub "$target" "v2"
    block_sub "$target"
    block_sub "$target" "admin"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .args(["workflow", "prod"])
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("simple:prod:latest"), "got: {stdout}");
    assert!(stdout.contains("simple:prod:v2"), "got: {stdout}");
    assert!(stdout.contains("block:prod:viewer"), "got: {stdout}");
    assert!(stdout.contains("block:prod:admin"), "got: {stdout}");
}

#[test]
fn test_sibling_shell_param_shadows_caller_local_variable() {
    // Regression test for memory:roundtrip -> memory:forget pattern:
    // Caller defines `local id=""`, computes `stored_id`, and passes `memory:forget "$stored_id" "$db"`.
    // The sibling MUST bind its own `local id="$1"` rather than inheriting caller's empty `id`.
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let runfile = r#"
ns:init(db = "default.db") {
    echo "init=$db"
}

ns:forget(id: str, db = "default.db") {
    if [ -z "$id" ]; then
        echo "missing id" >&2
        return 1
    fi
    echo "forgot=$id db=$db"
}

ns:roundtrip(content: str, id = "", db = "default.db") {
    ns:init "$db"
    stored_id="item-${content}"
    ns:forget "$stored_id" "$db"
    echo "caller_id_after=$id"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .args(["ns:roundtrip", "hello", "", "/tmp/custom.db"])
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("init=/tmp/custom.db"), "got: {stdout}");
    assert!(
        stdout.contains("forgot=item-hello db=/tmp/custom.db"),
        "got: {stdout}"
    );
    assert!(stdout.contains("caller_id_after=\n"), "got: {stdout}");
}

#[test]
fn test_sibling_shell_rest_param_and_cd_attribute() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    fs::create_dir(temp_dir.path().join("subdir")).unwrap();

    let runfile = r#"
# @cd ./subdir
sub:check(label: str) {
    echo "$label:$(basename "$PWD")"
}

# @cd ./subdir
sub:simple(label: str) echo "simple:$label:$(basename "$PWD")"

# @shell bash
collect(prefix: str, ...items) {
    echo "prefix=$prefix count=${#items[@]}"
    for item in "${items[@]}"; do
        echo "item=$item"
    done
}

# @shell sh
collect_sh(prefix: str, ...items) echo "sh:$prefix:$items"

# @shell bash
runner() {
    sub:check "dir"
    sub:simple "one"
    collect "hdr" "one two" "three"
    collect_sh "hdr" "alpha" "beta"
}
"#;
    create_runfile(temp_dir.path(), runfile);

    let output = Command::new(&binary)
        .arg("runner")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(stdout.contains("dir:subdir"), "got: {stdout}");
    assert!(stdout.contains("simple:one:subdir"), "got: {stdout}");
    assert!(stdout.contains("prefix=hdr count=2"), "got: {stdout}");
    assert!(stdout.contains("item=one two"), "got: {stdout}");
    assert!(stdout.contains("item=three"), "got: {stdout}");
    assert!(stdout.contains("sh:hdr:alpha beta"), "got: {stdout}");
}
