---
key: T00006
kind: task
title: "Interpreter Preamble: bind named parameters in sibling shell functions"
status: done
depends_on: []
covers: []
touches:
  - "run/src/interpreter/preamble.rs"
  - "run/src/transpiler.rs"
  - "run/tests/composition_test.rs"
test_commands:
  - "cargo test --workspace"
  - "cargo clippy --workspace --all-targets"
---

## Context

End-to-end smoke testing of the repo's own `Runfile` (`run memory:roundtrip "smoke test" session "t1,t2" "" "/tmp/run-smoke-test.db"`) failed with exit code `1` and:

```
No memory found for id ''.
```

Root cause in `run/src/interpreter/preamble.rs`:
- `mod.rs` (`execute_block_commands` and `execute_simple_function`) calls `preamble::build_shell_param_locals(params, &target_interpreter)` for the **entry** `__run__()` wrapper only.
- `preamble::build_function_preamble` transpiles compatible simple and block **sibling** shell functions (via `transpiler::transpile_to_shell_with_cd`) using only `rewritten_body` without prepending `build_shell_param_locals(params, &func_interpreter)`.
- Consequently, sibling shell functions declaring named parameters or defaults (e.g., `memory:init(db = ".run-memory.db")`, `memory:forget(id: str, db = ".run-memory.db")`) never bind `$1`, `$2`, ... to their parameter names when called from another Runfile function. Instead they read empty values or inherit the caller's `local` variables of the same name via Bash dynamic scoping (causing `memory:forget "$stored_id" "$db"` inside `memory:roundtrip` to see `memory:roundtrip`'s `local id=""`).

## Acceptance criteria

- [x] Compatible simple and block sibling shell functions (`Sh` and `Bash`) emitted by `build_function_preamble` prepend `build_shell_param_locals(params, &func_interpreter)` whenever `function_metadata` declares parameters for that sibling.
- [x] Simple sibling functions with named parameters (which become multi-line once `local` bindings are prepended) have every line properly indented inside `{ ... }` or `( ... )` (when `@cd` is present), both with and without `@cd`.
- [x] Parameterless sibling functions (`params.is_empty()`) emit identical output to before so `$1`, `${1:-default}`, `$@`, and `$#` continue working natively, and `Pwsh` sibling functions are not polluted with Bash `local` declarations.
- [x] Sibling functions with defaults, typed annotations, required parameters shadowing caller locals of the same name, `...rest` parameters, `@cd`, and colon namespaces bind their own positional arguments cleanly without mutating or leaking caller state.
- [x] `run memory:roundtrip "smoke test" session "t1,t2" "" <tmp-db>` passes end-to-end against the repo `Runfile`.
- [x] Unit tests in `run/src/interpreter/preamble.rs` and `run/src/transpiler.rs` plus integration tests in `run/tests/composition_test.rs` cover simple/block sibling param binding, defaults, caller-variable shadowing, `...rest` (both `bash` array and `@shell sh` scalar composed into `bash`), `@cd`, and colon-namespaced composition.

## Decisions log

- Inject `build_shell_param_locals(params, &func_interpreter)` using the sibling's resolved `func_interpreter` only when `matches!(func_interpreter, TranspilerInterpreter::Bash | TranspilerInterpreter::Sh)` so `# @shell sh` siblings retain scalar `local items="$*"` rest bindings even when composed into a `bash` target, `bash` siblings retain `local -a items=("$@")`, and `pwsh` scripts remain unaffected.
- Ensure `transpiler::transpile_to_shell_with_cd` indents all lines cleanly whenever `body` spans multiple lines (`is_block || body.contains('\n')`), including when a simple sibling gains `local` declarations ahead of its single-line command.

## Failure modes

- Forgetting simple functions when fixing block functions (or vice versa) in `build_function_preamble`.
- Simple functions becoming half-indented (`local x="$1"` indented, second line at column 0) if `transpile_to_shell_with_cd` only calls `indent(...)` when `is_block == true`.
- Breaking `# @shell sh` siblings that use `...rest` inside a `bash` target by binding Bash arrays instead of POSIX scalar `"$*"`.
- Breaking `Pwsh` sibling functions by injecting Bash `local` syntax.
- Breaking heredoc indentation in block functions if `indent(...)` is mishandled.

## Open questions

- None.

## Verification

- `cargo fmt --all -- --check`: exit `0`.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit `0`.
- `cargo test --workspace`: exit `0` — `691` tests passed, `0` failed across unit (`run/src`: `405`) and integration suites (`attributes`: `6`, `basic_functions`: `28`, `cd_attribute_test`: `7`, `cli`: `17`, `composition_test`: `26`, `errexit_test`: `10`, `function_signature`: `21`, `integration_test`: `90`, `mcp_server_test`: `25`, `mcp_tool_schema_test`: `9`, `parallel_dag_test`: `6`, `polyglot`: `24`, `source_test`: `11`, `structured_output_test`: `6`).
- End-to-end smoke test: `./target/debug/run memory:roundtrip "smoke test" session "t1,t2" "" "/tmp/run-smoke-test.db"` -> exited `0` (`Round-trip verification succeeded`).
- Independent read-only diff audit (`T00006 Diff Auditor`, conversation `15df999bd3bc41be5d17422c7bb7ccdf`): confirmed ACs and surfaced the `@shell sh` `...rest` cross-interpreter edge case and `@shell bash` test annotation, both resolved before completion.
- `mothership spec validate`: verified valid (`6/6`).
