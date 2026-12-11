---
key: T00003
kind: task
title: "Shell: bind variadic ...name params as bash arrays and document safe quoting"
status: done
depends_on: []
covers: []
touches:
  - "run/src/interpreter/preamble.rs"
  - "run/src/interpreter/mod.rs"
  - "run/docs/arguments.md"
  - "run/docs/runfile-syntax.md"
  - "run/tests/function_signature.rs"
  - "run/tests/mcp_server_test.rs"
test_commands:
  - "cargo test --workspace"
  - "cargo clippy --workspace --all-targets"
---

## Context

GitHub issue [#51](https://github.com/nihilok/run/issues/51) (`nihilok/run#51`, item 1 and docs note) reports that variadic `...name` parameters arrive flattened as a single space-joined string in shell functions:

- `build_shell_param_locals` in `run/src/interpreter/preamble.rs` emits `local {name}="$*"` even though its own doc comment shows `local args=("$@")`.
- Running `run t "a b" c` on a bash function `t(...targets)` produces `declare -- targets="a b c"`, losing the original argument token boundaries. `"${targets[@]}"` yields a single string, while unquoted `$targets` re-splits `"a b"` into two tokens and triggers pathname expansion on globs.
- Additionally, `build_shell_param_locals` emits an unguarded `shift {positional_count}` before binding `...name`. Under `set -eo pipefail` (enabled by default for Bash), calling a function with optional leading parameters omitted (e.g., `f(a, b = "x", ...rest)` called as `run f one`) causes `shift 2` to fail with a non-zero exit code.
- `run/docs/arguments.md` shows `echo_all(...args) echo "Args: $args"` without explaining token boundaries or quoting, and lacks an example of `${name:+"$name"}` for forwarding optional string parameters that may contain spaces.

Intended to be implemented independently of `T00004` and `T00005`.

## Acceptance criteria

- [x] In Bash functions (default Unix shell and `# @shell bash`), `build_shell_param_locals` binds `...name` as a Bash array (`local -a {name}=("$@")`), so `run t "a b" c` preserves exact token boundaries for `"${targets[@]}"` (`[a b]`, `[c]`) and does not expand glob characters (`"*.rs"`).
- [x] In Bash functions with leading parameters before `...name` (including optional leading parameters with defaults), shifting past the leading parameters leaves `"$@"` and `"${name[@]}"` containing only the variadic tail and does not fail under `set -eo pipefail` when fewer arguments than `positional_count` are supplied (e.g., `if [ $# -ge N ]; then shift N; else shift $#; fi`).
- [x] In POSIX `sh` functions (`# @shell sh`), `build_shell_param_locals` avoids Bash-only array syntax so scripts remain POSIX-valid (keeping scalar `local {name}="$*"` and leaving `"$@"` intact for token-safe forwarding).
- [x] Empty variadic invocations (0 rest args) bind an empty array in Bash without triggering errors under `set -eo pipefail` or `set -u` patterns where applicable.
- [x] `run/docs/arguments.md` and `run/docs/runfile-syntax.md` document:
  - Bash array binding for `...name` (`"${args[@]}"`), the POSIX `sh` scalar fallback, and using `"$@"` to forward the variadic tail safely across shells.
  - Forwarding optional string parameters that may contain spaces using `${name:+"$name"}`.
- [x] Unit tests in `run/src/interpreter/preamble.rs` and integration tests in `run/tests/function_signature.rs` cover variadic arguments containing spaces and globs, empty variadic args, leading required/optional params + `...rest`, and `@shell sh` compatibility (updating existing Bash `$args` rest tests to `"${args[*]}"` / `"${args[@]}"` where appropriate); `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass cleanly.

## Decisions log

- Confirmed: bind `...name` as a Bash array (`local -a {name}=("$@")`) for `TranspilerInterpreter::Bash`, update existing tests/docs to `"${args[@]}"` / `"${args[*]}"`, and keep POSIX `sh` scalar fallback (`local {name}="$*"`) with `"$@"` documented for POSIX-safe forwarding.
- Pass `target_interpreter: &TranspilerInterpreter` into `build_shell_param_locals` so Bash emits `local -a {name}=("$@")` while POSIX `sh` stays POSIX-compliant.
- Guard `shift {positional_count}` with a `$#` check so optional params before `...rest` never abort under `set -eo pipefail`.
- Include the `${name:+"$name"}` optional-param quoting docs note from #51 in this task since it touches the same documentation files (`run/docs/arguments.md` and `run/docs/runfile-syntax.md`).

## Failure modes

- **Breaking `$args` scalar interpolation in Bash**: In Bash, referencing an array variable without `[@]` or `[*]` (e.g., `echo "Args: $args"`) expands only to element `0` (`${args[0]}`), NOT all elements joined by spaces. Existing tests (`test_rest_parameter` and `test_mixed_params_and_rest` in `run/tests/function_signature.rs`) must be updated to use `"${args[*]}"` / `"${args[@]}"` and docs must highlight this clearly.
- Emitting `local -a` under `# @shell sh` (dash/ash) causes a syntax/builtin error because POSIX `sh` does not support arrays or `-a`.
- `shift N` failing under `set -e` when `$# < N` (e.g. `deploy(env, version = "latest", ...flags)` invoked as `run deploy prod`).
- Forgetting that `run/docs/*.md` are embedded at compile time into the MCP `run_docs` tool (`run/src/mcp/tools.rs`), so doc changes should remain clear and self-contained for both mdBook and MCP readers.
- PowerShell (`TranspilerInterpreter::Pwsh`) parameter preamble compatibility if `build_shell_param_locals` is called for `Pwsh`.

## Open questions

- None.

## Verification

- `cargo fmt --all -- --check`: PASS (exit 0).
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (exit 0, 0 warnings).
- `cargo test --workspace`: PASS (exit 0; 652 passed, 0 failed, 0 ignored — 386 unit tests in `run`, 266 integration tests across 14 integration suites including 14 in `function_signature` and 24 in `mcp_server_test`).
- Independent subagent diff audit (`research`): all 6 acceptance criteria graded `MET` with 0 HIGH/MEDIUM defects.
- Touched files: `run/src/interpreter/preamble.rs`, `run/src/interpreter/mod.rs`, `run/docs/arguments.md`, `run/docs/runfile-syntax.md`, `run/tests/function_signature.rs`, `run/tests/mcp_server_test.rs`.
