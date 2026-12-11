---
key: T00005
kind: task
title: "Executor & Interpreter: propagate function exit codes and handle extra positional arguments"
status: done
depends_on: []
covers: []
touches:
  - "run/src/executor.rs"
  - "run/src/interpreter/mod.rs"
  - "run/src/interpreter/shell.rs"
  - "run/docs/arguments.md"
  - "run/docs/cli.md"
  - "run/tests/cli.rs"
  - "run/tests/function_signature.rs"
  - "run/tests/errexit_test.rs"
  - "run/tests/polyglot.rs"
test_commands:
  - "cargo test --workspace"
  - "cargo clippy --workspace --all-targets"
---

## Context

GitHub issue [#51](https://github.com/nihilok/run/issues/51) (`nihilok/run#51`, item 3) reports two execution/argument fidelity issues:

1. **Exit codes are collapsed to `1` (or swallowed as `0`)**:
   - `run/src/executor.rs` hardcodes `std::process::exit(1)` in `run_function_call`, `execute_script`, and `execute_file` on any `Err`.
   - `run/src/interpreter/shell.rs` (`execute_single_shell_invocation_with_args`) and `run/src/interpreter/mod.rs` (`execute_with_mode_custom_args`, `execute_with_mode_polyglot`) format the exit code into a string `Box<dyn Error>`, discarding the numeric exit status.
   - `execute_command_with_args` in `run/src/interpreter/shell.rs` (used by polyglot functions in Stream mode) logs the non-zero exit code to stderr and returns `Ok(())`, causing `run` to exit `0`!
   - Parallel dependency execution in `run/src/executor.rs` (`execute_dependencies`) stores `first_error` as a `String`, losing the exit code if a dependency fails.
   - In `run/src/interpreter/shell.rs` lines 128–137, any `sh`/`bash` exit code `2` unconditionally prints `hint: exit code 2 typically indicates a syntax error in the function body`, which is misleading when a function body intentionally exits `2` to signal a usage error.

2. **Extra positional arguments are silently dropped / ignored**:
   - For functions with empty signatures (`f() { ... }` / `f() cmd`), `execute_block_commands` and `execute_simple_function` in `run/src/interpreter/mod.rs` call `execute_with_mode(..., &[])` instead of forwarding `args` to the shell. Inside the function body, `$#` is always `0` and extra arguments cannot be seen or rejected unless `$1`/`$@` was textually substituted.
   - For functions with declared named parameters and no `...rest` parameter (e.g., `f(a, b = "x")`), extra positional arguments beyond `params.len()` are silently ignored rather than rejected with a usage error.

Intended to be implemented independently of `T00003` and `T00004`.

## Acceptance criteria

- [x] When a shell or polyglot function body exits with a non-zero exit code `N` (e.g., `exit 2`, `return 3`, `exit 42`, Python `sys.exit(2)`), `run` exits with that exact exit code `N` in Stream, JSON, and Markdown output modes (while still printing structured JSON/Markdown output before exiting when `-o json`/`-o markdown` is used).
- [x] Polyglot functions in Stream mode (`execute_command_with_args`) propagate non-zero exit codes instead of returning `Ok(())` and exiting `0`.
- [x] Dependency failures (sequential and parallel `--parallel`) propagate the failing dependency's exit code rather than collapsing it to `1`.
- [x] Signal-terminated subprocesses (where `ExitStatus::code()` is `None`) map cleanly to a non-zero exit code (`128 + signal` on Unix via `ExitStatusExt::signal()`, or `1` fallback).
- [x] Calling a function that declares explicit named parameters without a `...rest` parameter with more positional arguments than declared (e.g. `f(a, b = "x")` called as `run f 1 2 3`) fails before executing the body with a clear usage error message on stderr (naming the function, expected max args, and received count) and exits with code `2`.
- [x] Calling a function with a `...rest` parameter accepts any number of extra positional arguments without error.
- [x] For parameterless functions (`f() { ... }`), positional CLI arguments are passed through to the shell (`"$@"`) so bodies inspecting `$#` or `"$@"` see the actual arguments (while preserving backward compatibility for legacy `f() echo $1` / `f() echo "$@"` functions).
- [x] Remove the unconditional `hint: exit code 2 typically indicates a syntax error in the function body` message from `run/src/interpreter/shell.rs`, and in Stream mode propagate child non-zero exit codes silently without printing an extra `error: <interp>: command failed (exit code N)` wrapper line on top of the function's own stderr (while keeping clear error messages for `run`-level errors such as function not found, parse errors, or invalid CLI arguments).
- [x] Unit and integration tests cover exact exit code propagation (`exit 2`, `exit 42`, `return 3`, polyglot Stream + Structured modes, dependency failures, clean stderr without syntax-error hint or wrapper line in Stream mode) and extra positional argument handling (named-param rejection, variadic acceptance, parameterless `$#`/`"$@"` forwarding, and legacy `$1` compat); `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass cleanly.

## Decisions log

- Introduce a typed error (e.g., `ExitCodeError { code: i32, message: Option<String> }` implementing `std::error::Error`) and downcast it in `run/src/executor.rs` so all existing `Result<(), Box<dyn std::error::Error>>` signatures can carry exact exit codes cleanly (including across parallel dependency workers by preserving the exit code alongside error info).
- Confirmed: remove the unconditional exit-2 syntax-error hint and propagate child process non-zero exit codes silently in Stream mode (no extra `error: bash: command failed (exit code N)` printed after the function's own stderr). `run`-level failures (parse error, missing function, bad `@cd`, usage/validation errors) still print `error: ...` to stderr.
- Confirmed: reject extra positional arguments (exit code `2`) on functions with declared named parameters and no `...rest` parameter, and forward positional arguments natively (`"$@"`) into parameterless `f()` bodies so `$#`, `$1`, and `"$@"` all work without breaking legacy `greet() echo "Hello, $1!"` Runfiles.

## Failure modes

- Breaking `test_backward_compatibility_positional` or other legacy `f() echo "$1"` / `f() echo "$@"` tests if `substitute_args` and shell positional forwarding double-substitute or corrupt `$1`/`$@` inside parameterless functions.
- Double-escaping or mangling `$1`/`${1:-default}` inside sibling helper functions when forwarding `args` to `execute_with_mode_args` for parameterless functions (recall the comment in `run/src/interpreter/mod.rs` lines 839–842 and 1002–1005).
- Breaking MCP `handle_tools_call` (`run/src/mcp/handlers.rs`), which checks `!output.status.success()` — any non-zero exit code still evaluates to `isError: true`, so ensure exit code `0` is never mistakenly returned on error and exit codes stay in `1..=255` (avoiding `exit(256)` wrapping to `0` on Unix!).
- Suppressing `error:` output for genuine `run`-level errors (e.g., function not found, `@cd` missing dir, cycle in `@depends`, spawn failure) — only child command exit propagation should exit silently in Stream mode.
- Breaking any existing CLI/integration tests that check stderr text for failed commands (verify all integration suites pass cleanly).

## Open questions

- None.

## Verification

- `cargo fmt --all -- --check`: exit `0`.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit `0`.
- `cargo test --workspace`: exit `0` — 682 tests passed, 0 failed across unit (`run/src`: 399) and integration suites (`attributes`: 6, `basic_functions`: 28, `cd_attribute_test`: 7, `cli`: 17, `composition_test`: 23, `errexit_test`: 10, `function_signature`: 21, `integration_test`: 90, `mcp_server_test`: 25, `mcp_tool_schema_test`: 9, `parallel_dag_test`: 6, `polyglot`: 24, `source_test`: 11, `structured_output_test`: 6).
- Independent read-only diff audit (`T00005 Diff Auditor`, conversation `7a5b5f74cd883333d01423afabdaf90c`): all functional ACs confirmed MET with zero HIGH or MEDIUM findings.
- Touched files: `run/src/executor.rs`, `run/src/interpreter/mod.rs`, `run/src/interpreter/shell.rs`, `run/docs/arguments.md`, `run/docs/cli.md`, `run/tests/cli.rs`, `run/tests/function_signature.rs`, `run/tests/errexit_test.rs`, `run/tests/polyglot.rs`, and `docs/specs/tasks/T00005-propagate-exit-codes-and-extra-args.md`.
