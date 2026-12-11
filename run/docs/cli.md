# CLI usage

Most commands follow `run <function> [args...]`. The CLI also offers discovery, completions, structured output, and an MCP server mode.

## Common commands
- Call a function: `run deploy staging v1.2.3`
- List available functions: `run --list`
- Execute a script file directly: `run ./script.run`
- Start the interactive REPL (no args): `run`

## Flags
- `--list` — print all callable functions in the current Runfile.
- `--inspect` — output the MCP JSON schema for all functions (descriptions, parameters, defaults).
- `--show-script` — print the generated shell script that would be executed, without running it. Useful for debugging parameter injection and transpilation.
- `--serve-mcp` — start the MCP server so AI agents can call your functions.
- `--working-dir PATH` (alias `--runfile`) — point `run` at a specific project directory.
- `-o, --output-format stream|json|markdown` — choose how results are emitted; `json`/`markdown` use structured output when supported by the function.
- `-p, --parallel` — run independent `@depends` tasks in parallel.
- `-j, --jobs <N>` — limit maximum parallel worker threads (`-j 1` forces sequential execution).
- `--install-completion [SHELL]` — install shell completions (auto-detects if omitted).
- `--generate-completion SHELL` — print completion script without installing.
- `--update` — check for a newer release and update `run` via its install method (Homebrew, Scoop, AUR, Cargo, or GitHub Release binary).

## Output formats
- `stream` (default): stream stdout/stderr directly.
- `json`: emit structured results when a function returns them (falls back to streamed output otherwise).
- `markdown`: format structured results for MCP/AI-friendly rendering.

## Exit codes
- When a shell or polyglot function (or a `@depends` dependency, sequentially or with `--parallel`) exits with a non-zero exit code `N`, `run` exits with that exact code `N` in `stream`, `json`, and `markdown` modes (emitting structured output before exiting when `-o json` or `-o markdown` is active).
- In `stream` mode, child non-zero exit codes propagate cleanly without an extra `run` error wrapper line on stderr.
- Signal-terminated subprocesses map to `128 + signal` on Unix (or `1` if no signal number is available).
- `run`-level argument validation failures (missing required arguments, invalid typed values, or extra positional arguments on fixed-arity functions) exit with code `2` and an error message on stderr; other `run`-level failures (missing Runfile, parse errors, unknown function, invalid `@cd`) exit with code `1`.

## Completions
```bash
run --install-completion       # detects shell
run --generate-completion zsh  # print script for manual install
```
Supports `bash`, `zsh`, `fish`, and `powershell`.

## Working with multiple Runfiles
`run` searches upward from the current directory. Use `--working-dir` to target a different project, or create a `~/.runfile` for global utilities that are searched after the local Runfile.
