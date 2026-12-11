//! Integration tests for RFC004 function signature notation

#![allow(clippy::unwrap_used)]
#![allow(clippy::expect_used)]

mod common;

use common::*;
use std::process::Command;

#[test]
fn test_simple_params_named_substitution() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
greet(name) echo "Hello, $name!"
"#,
    );

    let output = Command::new(&binary)
        .arg("greet")
        .arg("Alice")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, Alice!"));
}

#[test]
fn test_params_with_defaults() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
greet(name = "World") echo "Hello, $name!"
"#,
    );

    // Test with argument
    let output = Command::new(&binary)
        .arg("greet")
        .arg("Alice")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, Alice!"));

    // Test without argument (should use default)
    let output = Command::new(&binary)
        .arg("greet")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"));
}

#[test]
fn test_multiple_params_with_mixed_defaults() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
deploy(env, version = "latest") echo "Deploying $version to $env"
"#,
    );

    // Test with both arguments
    let output = Command::new(&binary)
        .arg("deploy")
        .arg("production")
        .arg("v1.2.3")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Deploying v1.2.3 to production"));

    // Test with only required argument
    let output = Command::new(&binary)
        .arg("deploy")
        .arg("staging")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Deploying latest to staging"));
}

#[test]
fn test_rest_parameter() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
echo_all(...args) echo "Args: ${args[*]}"
"#,
    );

    let output = Command::new(&binary)
        .arg("echo_all")
        .arg("foo")
        .arg("bar")
        .arg("baz")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Args: foo bar baz"));
}

#[test]
fn test_mixed_params_and_rest() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
run_command(container, ...command) echo "Running in $container: ${command[*]}"
"#,
    );

    let output = Command::new(&binary)
        .arg("run_command")
        .arg("my-app")
        .arg("ls")
        .arg("-la")
        .arg("/app")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Running in my-app: ls -la /app"));
}

#[test]
fn test_block_function_with_params() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
deploy(env, version) {
    echo "Environment: $env"
    echo "Version: $version"
}
"#,
    );

    let output = Command::new(&binary)
        .arg("deploy")
        .arg("production")
        .arg("v2.0.0")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Environment: production"));
    assert!(stdout.contains("Version: v2.0.0"));
}

#[test]
fn test_backward_compatibility_positional() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# Old style without params - should still work
greet() echo "Hello, $1!"
"#,
    );

    let output = Command::new(&binary)
        .arg("greet")
        .arg("Bob")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, Bob!"));
}

#[test]
fn test_params_with_positional_fallback() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# New style with params but also using $1 should work
greet(name) echo "Hello, $name (also $1)!"
"#,
    );

    let output = Command::new(&binary)
        .arg("greet")
        .arg("Charlie")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, Charlie (also Charlie)!"));
}

#[test]
fn test_function_keyword_with_params() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
function greet(name) echo "Hello, $name!"
"#,
    );

    let output = Command::new(&binary)
        .arg("greet")
        .arg("Dave")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, Dave!"));
}

#[test]
fn test_quoted_default_value() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
greet(greeting = "Hello, World") echo "$greeting"
"#,
    );

    let output = Command::new(&binary)
        .arg("greet")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World"));
}

#[test]
fn test_bash_rest_preserves_spaces_and_globs() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    // Create matching files so unquoted glob expansion would be caught
    std::fs::write(temp_dir.path().join("alpha.rs"), "").unwrap();
    std::fs::write(temp_dir.path().join("beta.rs"), "").unwrap();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell bash
t(...targets) {
    echo "count=${#targets[@]}"
    for item in "${targets[@]}"; do
        printf '[%s]\n' "$item"
    done
}
"#,
    );

    let output = Command::new(&binary)
        .arg("t")
        .arg("a b")
        .arg("*.rs")
        .arg("c")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("count=3"), "stdout: {stdout}");
    assert!(
        stdout.contains("[a b]\n[*.rs]\n[c]"),
        "Expected exact token boundaries without glob expansion, got:\n{stdout}"
    );
}

#[test]
fn test_bash_rest_empty_and_set_u() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell bash
t(...targets) {
    echo "count=${#targets[@]}"
    set -u
    echo "still_ok=${#targets[@]}"
    printf '[%s]\n' ${targets[@]+"${targets[@]}"}
}
"#,
    );

    let output = Command::new(&binary)
        .arg("t")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("count=0"), "stdout: {stdout}");
    assert!(stdout.contains("still_ok=0"), "stdout: {stdout}");
}

#[test]
fn test_bash_optional_leading_params_before_rest() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell bash
deploy(env, version = "latest", ...flags) {
    echo "env=$env version=$version count=${#flags[@]}"
    for f in "${flags[@]}"; do
        printf 'flag:[%s]\n' "$f"
    done
    for raw in "$@"; do
        printf 'raw:[%s]\n' "$raw"
    done
}
"#,
    );

    // Fewer args than positional_count (optional version omitted, 0 flags)
    let output_short = Command::new(&binary)
        .args(["deploy", "prod"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output_short.status.success(),
        "Expected success when optional param omitted before ...rest. stderr: {}",
        String::from_utf8_lossy(&output_short.stderr)
    );
    let stdout_short = String::from_utf8_lossy(&output_short.stdout);
    assert!(
        stdout_short.contains("env=prod version=latest count=0"),
        "stdout: {stdout_short}"
    );

    // Full args with spaced/globbed rest flags
    let output_full = Command::new(&binary)
        .args(["deploy", "prod", "v2.0", "dry run", "--glob=*.rs"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output_full.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output_full.stderr)
    );
    let stdout_full = String::from_utf8_lossy(&output_full.stdout);
    assert!(
        stdout_full.contains("env=prod version=v2.0 count=2"),
        "stdout: {stdout_full}"
    );
    assert!(
        stdout_full.contains("flag:[dry run]\nflag:[--glob=*.rs]"),
        "stdout: {stdout_full}"
    );
    assert!(
        stdout_full.contains("raw:[dry run]\nraw:[--glob=*.rs]"),
        "stdout: {stdout_full}"
    );
}

#[test]
fn test_posix_sh_rest_compat() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell sh
show_sh(prefix, ...args) {
    echo "prefix=$prefix flat=$args"
    printf '[%s]\n' "$@"
}
"#,
    );

    let output = Command::new(&binary)
        .args(["show_sh", "p", "a b", "c"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("prefix=p flat=a b c"), "stdout: {stdout}");
    assert!(stdout.contains("[a b]\n[c]"), "stdout: {stdout}");
}

#[test]
fn test_typed_param_validation_shell_valid() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let marker = temp_dir.path().join("body_executed.marker");

    create_runfile(
        temp_dir.path(),
        &format!(
            r#"
show_simple(label: str, count: int) echo "simple:$label:$count"

check_types(label: str, count: int, ratio: float, flag: bool, cfg: object) {{
    touch "{}"
    echo "ok:$label:$count:$ratio:$flag:$cfg"
}}
"#,
            marker.display()
        ),
    );

    // Valid simple and block invocations (including empty str, negative int, scientific float, Yes bool, JSON object)
    let ok_simple = Command::new(&binary)
        .args(["show_simple", "", "-42"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        ok_simple.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ok_simple.stderr)
    );
    assert!(String::from_utf8_lossy(&ok_simple.stdout).contains("simple::-42"));

    let ok_block = Command::new(&binary)
        .args(["check_types", "hi", "500", "3.14", "Yes", r#"{"a":1}"#])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        ok_block.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ok_block.stderr)
    );
    assert!(marker.exists());
}

#[test]
fn test_typed_param_validation_shell_invalid() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let marker = temp_dir.path().join("body_executed.marker");

    create_runfile(
        temp_dir.path(),
        &format!(
            r#"
show_simple(label: str, count: int) echo "simple:$label:$count"

check_types(label: str, count: int, ratio: float, flag: bool, cfg: object) {{
    touch "{}"
    echo "ok:$label:$count:$ratio:$flag:$cfg"
}}
"#,
            marker.display()
        ),
    );

    // Invalid invocations must NOT execute body and must exit with code 2
    let cases = [
        (
            ["check_types", "hi", "abc", "1.0", "true", "{}"],
            "count",
            "abc",
            "integer",
        ),
        (
            ["check_types", "hi", "3.14", "1.0", "true", "{}"],
            "count",
            "3.14",
            "integer",
        ),
        (
            ["check_types", "hi", "1", "NaN", "true", "{}"],
            "ratio",
            "NaN",
            "number",
        ),
        (
            ["check_types", "hi", "1", "inf", "true", "{}"],
            "ratio",
            "inf",
            "number",
        ),
        (
            ["check_types", "hi", "1", "1.0", "maybe", "{}"],
            "flag",
            "maybe",
            "boolean",
        ),
        (
            ["check_types", "hi", "1", "1.0", "2", "{}"],
            "flag",
            "2",
            "boolean",
        ),
        (
            ["check_types", "hi", "1", "1.0", "false", "[1,2]"],
            "cfg",
            "[1,2]",
            "JSON object",
        ),
        (
            ["check_types", "hi", "1", "1.0", "false", "{bad"],
            "cfg",
            "{bad",
            "JSON object",
        ),
    ];

    for (args, param, bad_val, expected_hint) in cases {
        let out = Command::new(&binary)
            .args(args)
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");
        assert_eq!(out.status.code(), Some(2), "args: {args:?}");
        assert!(
            !marker.exists(),
            "body must not run for invalid args: {args:?}"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("check_types"), "stderr: {stderr}");
        assert!(stderr.contains(param), "stderr: {stderr}");
        assert!(stderr.contains(bad_val), "stderr: {stderr}");
        assert!(stderr.contains(expected_hint), "stderr: {stderr}");
    }

    // Invalid simple function fails cleanly before execution with exit 2
    let bad_simple = Command::new(&binary)
        .args(["show_simple", "x", "not_int"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(bad_simple.status.code(), Some(2));
    let stderr_simple = String::from_utf8_lossy(&bad_simple.stderr);
    assert!(
        stderr_simple.contains("show_simple"),
        "stderr: {stderr_simple}"
    );
    assert!(stderr_simple.contains("count"), "stderr: {stderr_simple}");
    assert!(stderr_simple.contains("not_int"), "stderr: {stderr_simple}");
}

#[test]
fn test_typed_param_omitted_optional_default_passes() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
q(min: int = 500) echo "min=$min"
"#,
    );

    let out = Command::new(&binary)
        .arg("q")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("min=500"));
}

#[test]
fn test_missing_required_cli_args_exits_2_without_executing_body_or_deps() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let dep_marker = temp_dir.path().join("dep.marker");
    let body_marker = temp_dir.path().join("body.marker");

    create_runfile(
        temp_dir.path(),
        &format!(
            r#"
prep() {{
    touch "{}"
    echo "prep"
}}

# @depends prep
deploy(env: str, region: str, tag = "latest") {{
    touch "{}"
    echo "deploy $env $region $tag"
}}
"#,
            dep_marker.display(),
            body_marker.display()
        ),
    );

    let missing_all_out = Command::new(&binary)
        .arg("deploy")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(missing_all_out.status.code(), Some(2));
    assert!(
        !dep_marker.exists(),
        "dep must not run when required args are missing"
    );
    assert!(
        !body_marker.exists(),
        "body must not run when required args are missing"
    );
    let stderr_all = String::from_utf8_lossy(&missing_all_out.stderr);
    assert!(stderr_all.contains("deploy"), "stderr: {stderr_all}");
    assert!(stderr_all.contains("env, region"), "stderr: {stderr_all}");

    let partial_out = Command::new(&binary)
        .args(["deploy", "prod"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(partial_out.status.code(), Some(2));
    assert!(!dep_marker.exists());
    assert!(!body_marker.exists());
    let stderr_partial = String::from_utf8_lossy(&partial_out.stderr);
    assert!(
        stderr_partial.contains("region"),
        "stderr: {stderr_partial}"
    );
}

#[test]
fn test_extra_positional_args_rejected_without_rest() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let dep_marker = temp_dir.path().join("dep.marker");
    let body_marker = temp_dir.path().join("body.marker");

    create_runfile(
        temp_dir.path(),
        &format!(
            r#"
prep() touch "{}"

# @depends prep
fixed(a, b = "x") {{
    touch "{}"
    echo "fixed:$a:$b"
}}

simple_fixed(a) echo "simple:$a"
"#,
            dep_marker.display(),
            body_marker.display()
        ),
    );

    let out = Command::new(&binary)
        .args(["fixed", "1", "2", "3"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(out.status.code(), Some(2));
    assert!(!dep_marker.exists(), "dep must not run on extra args");
    assert!(!body_marker.exists(), "body must not run on extra args");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("fixed"), "stderr: {stderr}");
    assert!(stderr.contains('2'), "stderr: {stderr}");
    assert!(stderr.contains('3'), "stderr: {stderr}");

    let simple_out = Command::new(&binary)
        .args(["simple_fixed", "one", "two"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(simple_out.status.code(), Some(2));
    let simple_stderr = String::from_utf8_lossy(&simple_out.stderr);
    assert!(
        simple_stderr.contains("simple_fixed"),
        "stderr: {simple_stderr}"
    );
}

#[test]
fn test_rest_param_accepts_extra_positional_args() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell bash
variadic(head, ...tail) {
    echo "head=$head tail_count=${#tail[@]}"
    printf '[%s]\n' "${tail[@]}"
}
"#,
    );

    let out = Command::new(&binary)
        .args(["variadic", "first", "a", "b", "c", "d"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("head=first tail_count=4"),
        "stdout: {stdout}"
    );
    assert!(stdout.contains("[a]\n[b]\n[c]\n[d]"), "stdout: {stdout}");
}

#[test]
fn test_parameterless_function_forwards_dollar_hash_and_at() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
inspect_args() {
    echo "count=$#"
    for item in "$@"; do
        printf 'item:[%s]\n' "$item"
    done
    if [ $# -gt 0 ]; then
        shift
        echo "after=$# next=$1"
    fi
}

simple_count() echo "simple_count=$# first=$1"
"#,
    );

    let out_empty = Command::new(&binary)
        .arg("inspect_args")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(out_empty.status.success());
    let stdout_empty = String::from_utf8_lossy(&out_empty.stdout);
    assert!(stdout_empty.contains("count=0"), "stdout: {stdout_empty}");
    assert!(!stdout_empty.contains("item:["), "stdout: {stdout_empty}");

    let out_args = Command::new(&binary)
        .args(["inspect_args", "alpha beta", "gamma", "$literal"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        out_args.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_args.stderr)
    );
    let stdout_args = String::from_utf8_lossy(&out_args.stdout);
    assert!(stdout_args.contains("count=3"), "stdout: {stdout_args}");
    assert!(
        stdout_args.contains("item:[alpha beta]\nitem:[gamma]\nitem:[$literal]"),
        "stdout: {stdout_args}"
    );
    assert!(
        stdout_args.contains("after=2 next=gamma"),
        "stdout: {stdout_args}"
    );

    let simple_out = Command::new(&binary)
        .args(["simple_count", "one", "two"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(simple_out.status.success());
    let simple_stdout = String::from_utf8_lossy(&simple_out.stdout);
    assert!(
        simple_stdout.contains("simple_count=2 first=one"),
        "stdout: {simple_stdout}"
    );
}
