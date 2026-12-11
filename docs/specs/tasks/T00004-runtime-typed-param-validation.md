---
key: T00004
kind: task
title: "Interpreter: validate typed parameters before function execution"
status: ready
depends_on: []
covers: []
touches:
  - "run/src/interpreter/mod.rs"
  - "run/src/mcp/mapping.rs"
  - "run/docs/arguments.md"
  - "run/docs/runfile-syntax.md"
  - "run/docs/attributes-and-interpreters.md"
  - "run/tests/function_signature.rs"
  - "run/tests/polyglot.rs"
  - "run/tests/mcp_server_test.rs"
test_commands:
  - "cargo test --workspace"
  - "cargo clippy --workspace --all-targets"
---

## Context

GitHub issue [#51](https://github.com/nihilok/run/issues/51) (`nihilok/run#51`, item 2) reports that parameter type annotations (e.g., `q(min: int = 500)`) are not validated before running a function body:

- `run/src/parser/mod.rs` parses type annotations into `Parameter.param_type: ArgType` (`String`, `Integer`, `Float`, `Boolean`, `Object`).
- `run/src/mcp/tools.rs` uses `param_type` to shape the MCP JSON `inputSchema`, and `run/src/interpreter/preamble.rs` emits conversion code for polyglot interpreters (Python, Node.js, Ruby).
- For shell functions, no validation happens at all: `run q abc` executes the body with `min=abc`.
- For polyglot functions, invalid typed values either crash inside the generated preamble with a raw language traceback (Python `ValueError`, JSON parse error) or silently coerce to bogus values (Node `parseInt("abc", 10)` -> `NaN`, Ruby `"abc".to_i` -> `0`).
- In MCP `map_arguments_to_positional` (`run/src/mcp/mapping.rs`), JSON values are converted via `value_to_string` without checking whether the supplied value matches the parameter's declared `ArgType`.

Intended to be implemented independently of `T00003` and `T00005`.

## Acceptance criteria

- [ ] Before executing any function with declared `params` (both simple and block functions, across shell and polyglot interpreters), the interpreter validates each supplied positional argument against its parameter's `ArgType`:
  - `ArgType::String`: accepts any string value.
  - `ArgType::Integer`: accepts valid base-10 signed integers (`i64`, e.g. `0`, `500`, `-42`), rejecting values like `abc`, `3.14`, or empty strings.
  - `ArgType::Float`: accepts valid finite floating-point numbers (`f64::is_finite()`, e.g. `3.14`, `-0.5`, `42`), rejecting `abc`, `NaN`, `inf`, or empty strings.
  - `ArgType::Boolean`: accepts `true`, `false`, `1`, `0`, `yes`, `no` (case-insensitive), rejecting arbitrary strings like `maybe` or `2`.
  - `ArgType::Object`: accepts valid JSON objects (parsed via `serde_json::from_str::<serde_json::Value>` and verified as `Value::Object`), rejecting invalid JSON or non-object JSON literals.
- [ ] Calling a function with declared required parameters (`default_value.is_none() && !is_rest`) while omitting one or more required CLI arguments fails before executing the body with a clear usage error on stderr naming the missing parameter(s) and exits with code `2` (aligning CLI with MCP `T00001` and `run/docs/arguments.md`).
- [ ] When an optional typed parameter is omitted (e.g. `q(min: int = 500)` invoked as `run q`), the default value is used and validation succeeds without requiring the argument to be passed.
- [ ] When a supplied argument fails type validation, the function body is NOT executed, a clear usage error is printed to stderr naming the function, parameter name, expected type, and invalid value, and `run` exits with code `2` (or non-zero if implemented prior to `T00005` exit-code plumbing; ensure clean integration with `T00005`).
- [ ] MCP `map_arguments_to_positional` (`run/src/mcp/mapping.rs`) rejects type-mismatched values for typed parameters with JSON-RPC error `-32602` (Invalid params) before spawning the subprocess.
- [ ] Documentation (`run/docs/arguments.md`, `run/docs/runfile-syntax.md`, `run/docs/attributes-and-interpreters.md`) is updated to state that typed parameters and required parameters are validated before execution in both shell and polyglot functions, listing the accepted formats for each type.
- [ ] Unit and integration tests cover missing required CLI args as well as valid and invalid values for `int`, `float`, `bool`, `object`, and `str` across shell, polyglot, and MCP invocations; `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass cleanly.

## Decisions log

- Confirmed: reject missing required CLI arguments (`default_value.is_none() && !is_rest`) before execution with exit code `2`, matching MCP (`T00001`) and `run/docs/arguments.md`.
- Confirmed: perform validation centrally in Rust before spawning any subprocess so shell and polyglot functions share identical, clean error messages and never run side-effecting bodies on invalid inputs.
- Confirmed: flexible `bool` validation (`true`/`false`/`1`/`0`/`yes`/`no`, case-insensitive) aligned with existing polyglot truthiness conventions while rejecting unrecognized strings; strict `ArgType::Object` validation requiring a JSON object (`{...}`) matching the MCP schema `"type": "object"`.

## Failure modes

- Accidentally rejecting omitted optional parameters (`default_value.is_some()` or `is_rest`) or empty string arguments passed explicitly (`""`) to `str` parameters.
- Breaking MCP calls where an optional typed parameter is passed as JSON `null` (should be treated as omitted/default, consistent with `T00001`).
- Accepting `NaN` or `inf`/`infinity` in Rust's `str::parse::<f64>()` — must check `.is_finite()`.
- Accepting JSON primitives or arrays (e.g., `"123"`, `[1, 2]`) for `ArgType::Object` instead of checking `Value::is_object()`.
- Breaking existing untyped defaults like `limit = 15`: remember that untyped defaults parse as `ArgType::String` (only MCP schema infers `integer`/`boolean` for untyped defaults in `run/src/mcp/tools.rs`), so untyped parameters must remain `ArgType::String` at runtime unless explicitly annotated.
- Running validation after `execute_dependencies` vs. before: invalid or missing arguments on the main target should fail before running `@depends` tasks if feasible, or at minimum before executing the target body.
- Check existing tests for any test calling a function with required params without passing them (e.g. `substitute_args_with_params` warning test in `run/src/interpreter/mod.rs`).

## Open questions

- None.

## Verification

- Pending implementation.
