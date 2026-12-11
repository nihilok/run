# Arguments

`run` maps CLI arguments into shell variables based on the function signature. This page covers how parameters, defaults, and rest arguments work.

## Parameter mapping
- Signature parameters become shell variables with the same name.
  ```bash
  greet(name) echo "Hello, $name!"
  # run greet Alice  -> prints "Hello, Alice!"
  ```
- Parameters stay positional: the first CLI token maps to the first parameter, and so on.
- Legacy `$1`, `$2`, `$@` work alongside named parameters for backward compatibility.
- Functions without declared parameters (`f() { ... }` or `f() cmd`) forward CLI arguments natively (`"$@"`), so `$#`, `$1`, and `"$@"` see the actual CLI arguments passed.

## Defaults and required parameters
- Provide defaults in the signature to make parameters optional:
  ```bash
  deploy(env, version = "latest") echo "Deploying $version to $env"
  # run deploy staging        -> uses version "latest"
  # run deploy staging v1.2.3 -> overrides the default
  ```
- Calls missing a required argument fail before execution with exit code `2` and an error message naming the missing parameter(s).
- Functions that declare named parameters without a `...rest` parameter reject extra positional arguments beyond the declared parameters (failing before execution with exit code `2` and an error naming the function, maximum expected count, and received count). Add a `...rest` parameter to accept arbitrary extra positional arguments.
- Default values may be quoted; the target shell expands them.

## Rest parameters
Capture any remaining arguments with `...name`:
```bash
echo_all(...args) echo "Args: ${args[*]}"
# run echo_all foo bar -> Args: foo bar
```

- **In Bash (default on Unix / `# @shell bash`):** `...args` is bound as a Bash array (`local -a args=("$@")`).
  - Use `"${args[@]}"` to forward or iterate over elements while preserving spaces and preventing glob expansion:
    ```bash
    # @shell bash
    t(...targets) {
        printf '[%s]\n' "${targets[@]}"
    }
    # run t "a b" "*.rs" -> [a b] and [*.rs]
    ```
  - Use `"${args[*]}"` when you want all elements joined into a single string (using bare `"$args"` on a Bash array only expands the first element).
- **In POSIX `sh` (`# @shell sh`):** `...args` falls back to a space-joined string (`$*`) because POSIX `sh` does not support arrays. Prefer `"$@"` when forwarding the variadic tail in `# @shell sh` (or in cross-shell snippets) so token boundaries and globs stay intact:
  ```bash
  # @shell sh
  wrap(cmd, ...args) {
      "$cmd" "$@"
  }
  ```
  (Because `run` shifts past leading named parameters before running the body, `"$@"` contains only the variadic tail.)

## Polyglot parameter mapping
Named parameters also work in Python, Node.js, and Ruby functions. `run` auto-generates variable declarations so you can use parameter names directly:

```bash
# @shell python
greet(name, greeting = "Hello") {
    print(f"{greeting}, {name}!")
}
```

Type hints apply real conversions in polyglot scripts: `int` wraps in `int()`/`parseInt()`/`.to_i`, `float` wraps in `float()`/`parseFloat()`/`.to_f`, `bool` performs truth-checking, and `object` parses a JSON string via `json.loads()`/`JSON.parse()`. See [Polyglot commands](./polyglot-commands.md) for the full mapping table.

## Types in signatures
Type hints (`str`/`string`, `int`/`integer`, `float`/`number`, `bool`/`boolean`, `object`/`obj`/`dict`) drive MCP schema generation, polyglot value conversion, **and pre-execution runtime validation** in both shell and polyglot functions (as well as MCP `tools/call` type checking). Invalid arguments fail before executing the function body with exit code `2` on the CLI (or JSON-RPC `-32602` in MCP):
- `str`/`string` — accepts any string value (including empty strings `""`).
- `int`/`integer` — base-10 signed integers (`i64`, e.g., `0`, `500`, `-42`; rejects non-integers like `abc`, `3.14`, or `""`).
- `float`/`number` — finite floating-point numbers (e.g., `3.14`, `-0.5`, `42`, `1e5`; rejects `abc`, `NaN`, `inf`, or `""`).
- `bool`/`boolean` — `true`, `false`, `1`, `0`, `yes`, or `no` (case-insensitive; rejects unrecognized values like `maybe` or `2`).
- `object`/`obj`/`dict` — valid JSON object syntax (`{...}`, e.g., `'{"key":"value"}'`; rejects invalid JSON or non-object JSON literals such as arrays, numbers, or strings). In MCP `tools/call`, must be a JSON object.

Omitted optional typed parameters (e.g. `q(min: int = 500)` called as `run q`) use their declared default without error.

Signature type hints take precedence over any type keyword in a matching `@arg` attribute. The `@arg` type is only consulted when the function has no typed signature (e.g., legacy shell functions using `$1`, `$2`). See [`@arg` type vs. signature type hint](./attributes-and-interpreters.md#descriptions-and-args) for the full precedence rules.

## Quoting and spaces
Arguments are passed as plain CLI tokens. Quote values containing spaces or shell-sensitive characters:
```bash
run deploy "staging us-east" "v1.2.3"
```

When forwarding an optional string parameter (for example `filter = ""`) to another command, bare `"$filter"` passes an empty `""` argument when omitted, while unquoted `$filter` word-splits values with spaces. Use standard shell alternate-value expansion `${name:+"$name"}` to pass the argument only when non-empty while keeping spaces intact:
```bash
search(pattern, filter = "") {
    rg ${filter:+"$filter"} "$pattern"
}
```

See [Variables](./variables.md) for environment handling and variable resolution.
