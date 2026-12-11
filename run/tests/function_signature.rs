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
