//! CLI flag tests (--version, --list, --help, --inspect, --generate-completion, --install-completion)

#![allow(clippy::unwrap_used)]
#![allow(clippy::expect_used)]

mod common;

use common::*;
use std::process::Command;

/// Helper to create a Command with test environment
/// Sets `RUN_NO_GLOBAL_MERGE` to isolate tests from user's ~/.runfile
fn test_command_local(binary: &std::path::PathBuf) -> Command {
    let mut cmd = Command::new(binary);
    cmd.env("RUN_NO_GLOBAL_MERGE", "1");
    cmd
}

#[test]
fn test_version_flag() {
    let binary = get_binary_path();
    let output = test_command_local(&binary)
        .arg("--version")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(PKG_VERSION));
}

#[test]
fn test_list_flag_no_runfile() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let output = test_command_local(&binary)
        .arg("--list")
        .current_dir(temp_dir.path())
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("No Runfile found"));
}

#[test]
fn test_list_flag_with_functions() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
build() echo "Building..."
test() echo "Testing..."
deploy() echo "Deploying..."
"#,
    );

    let output = test_command_local(&binary)
        .arg("--list")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Available functions")); // Changed to match new format
    assert!(stdout.contains("build"));
    assert!(stdout.contains("test"));
    assert!(stdout.contains("deploy"));
}

#[test]
fn test_list_flag_short() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
hello() echo "Hello, World!"
"#,
    );

    let output = test_command_local(&binary)
        .arg("-l")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("hello"));
}

#[test]
fn test_generate_completion_bash() {
    let binary = get_binary_path();
    let output = test_command_local(&binary)
        .arg("--generate-completion")
        .arg("bash")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("#!/usr/bin/env bash"));
    assert!(stdout.contains("_run_complete"));
    assert!(stdout.contains("complete -F _run_complete run"));
}

#[test]
fn test_generate_completion_zsh() {
    let binary = get_binary_path();
    let output = test_command_local(&binary)
        .arg("--generate-completion")
        .arg("zsh")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("#compdef run"));
    assert!(stdout.contains("_run"));
}

#[test]
fn test_generate_completion_fish() {
    let binary = get_binary_path();
    let output = test_command_local(&binary)
        .arg("--generate-completion")
        .arg("fish")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("# Fish completion script"));
    assert!(stdout.contains("complete -c run"));
}

#[test]
fn test_install_completion_zsh() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let output = test_command_local(&binary)
        .arg("--install-completion")
        .arg("zsh")
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Installed completion"));
}

#[test]
fn test_install_completion_bash() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let output = test_command_local(&binary)
        .arg("--install-completion")
        .arg("bash")
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Installed completion"));
}

#[test]
fn test_install_completion_fish() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let output = test_command_local(&binary)
        .arg("--install-completion")
        .arg("fish")
        .env("HOME", temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Installed completion"));
}

#[test]
fn test_install_completion_auto_detect_fails_with_unknown_shell() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    let output = test_command_local(&binary)
        .arg("--install-completion")
        .env("HOME", temp_dir.path())
        .env("SHELL", "/bin/unknown_shell")
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.to_lowercase().contains("could not detect shell"));
}

#[test]
fn test_update_flag_already_up_to_date() {
    let binary = get_binary_path();
    let output = test_command_local(&binary)
        .arg("--update")
        .env("RUN_UPDATE_LATEST_VERSION", PKG_VERSION)
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("already up to date"),
        "Expected 'already up to date', got: {stdout}"
    );
}

#[cfg(unix)]
#[test]
fn test_update_flag_replaces_standalone_binary() {
    use std::fs;

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    // Copy the current binary to a standalone path outside ~/.cargo/bin
    let standalone_bin = temp_dir.path().join("run");
    fs::copy(&binary, &standalone_bin).expect("copy binary");

    // Prepare a mock release archive at <temp>/v99.0.0/run-<target>.tar.gz
    let target = match (std::env::consts::ARCH, std::env::consts::OS) {
        ("x86_64", "linux") => "x86_64-unknown-linux-gnu",
        ("x86_64", "macos") => "x86_64-apple-darwin",
        ("aarch64", "macos") => "aarch64-apple-darwin",
        _ => return,
    };
    let release_dir = temp_dir.path().join("v99.0.0");
    let payload_dir = temp_dir.path().join("payload");
    fs::create_dir_all(&release_dir).unwrap();
    fs::create_dir_all(&payload_dir).unwrap();

    let mock_bin = payload_dir.join("run");
    fs::write(&mock_bin, "#!/bin/sh\necho \"run 99.0.0\"\n").unwrap();
    let archive_path = release_dir.join(format!("run-{target}.tar.gz"));
    let tar_status = Command::new("tar")
        .args([
            "-czf",
            archive_path.to_str().unwrap(),
            "-C",
            payload_dir.to_str().unwrap(),
            "run",
        ])
        .status()
        .expect("create tar.gz");
    assert!(tar_status.success());

    let download_base = format!("file://{}", temp_dir.path().display());
    let output = Command::new(&standalone_bin)
        .arg("--update")
        .env("RUN_NO_GLOBAL_MERGE", "1")
        .env("RUN_UPDATE_LATEST_VERSION", "99.0.0")
        .env("RUN_UPDATE_DOWNLOAD_BASE", &download_base)
        .output()
        .expect("run --update");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Updated run to 99.0.0"), "stdout: {stdout}");

    // Verify the binary on disk was replaced and is executable
    let ver_output = Command::new(&standalone_bin)
        .arg("--version")
        .output()
        .expect("run replaced binary");
    assert_eq!(
        String::from_utf8_lossy(&ver_output.stdout).trim(),
        "run 99.0.0"
    );
}

#[test]
fn test_exact_exit_code_propagation_stream_and_structured() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
exit_two() {
    echo "usage err" >&2
    exit 2
}

exit_42() echo "out before 42" && exit 42

ret_three() {
    return 3
}
"#,
    );

    let out_two = test_command_local(&binary)
        .arg("exit_two")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(out_two.status.code(), Some(2));
    let stderr_two = String::from_utf8_lossy(&out_two.stderr);
    assert!(stderr_two.contains("usage err"), "stderr: {stderr_two}");
    assert!(
        !stderr_two.contains("syntax error in the function body"),
        "unexpected exit-2 hint: {stderr_two}"
    );
    assert!(
        !stderr_two.contains("command failed (exit code"),
        "unexpected wrapper line: {stderr_two}"
    );

    let out_ret = test_command_local(&binary)
        .arg("ret_three")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(out_ret.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&out_ret.stderr).trim(), "");

    // Stream, JSON, and Markdown modes all exit 42 while still printing structured output
    let out_stream = test_command_local(&binary)
        .arg("exit_42")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(out_stream.status.code(), Some(42));
    assert_eq!(String::from_utf8_lossy(&out_stream.stderr).trim(), "");

    let out_json = test_command_local(&binary)
        .args(["-o", "json", "exit_42"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(out_json.status.code(), Some(42));
    let json: serde_json::Value = serde_json::from_slice(&out_json.stdout).expect("valid JSON");
    assert_eq!(json["success"], false);
    assert_eq!(json["outputs"][0]["exit_code"], 42);

    let out_md = test_command_local(&binary)
        .args(["-o", "markdown", "exit_42"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(out_md.status.code(), Some(42));
    let md_stdout = String::from_utf8_lossy(&out_md.stdout);
    assert!(md_stdout.contains("Failed"), "md: {md_stdout}");
    assert!(md_stdout.contains("**Exit Code:** 42"), "md: {md_stdout}");
}

#[test]
fn test_dependency_failure_propagates_exit_code_sequential_and_parallel() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
dep_fail() {
    echo "dep failed" >&2
    exit 7
}

dep_ok() echo "dep ok"

# @depends dep_fail, dep_ok
target() echo "should not run"

# @depends dep_fail, dep_ok
# @parallel
parallel_target() echo "should not run"
"#,
    );

    let seq_out = test_command_local(&binary)
        .args(["-j", "1", "target"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(seq_out.status.code(), Some(7));
    assert!(!String::from_utf8_lossy(&seq_out.stdout).contains("should not run"));
    assert!(
        !String::from_utf8_lossy(&seq_out.stderr).contains("command failed (exit code"),
        "stderr: {}",
        String::from_utf8_lossy(&seq_out.stderr)
    );

    let par_out = test_command_local(&binary)
        .arg("parallel_target")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(par_out.status.code(), Some(7));
    assert!(!String::from_utf8_lossy(&par_out.stdout).contains("should not run"));

    let par_json = test_command_local(&binary)
        .args(["-o", "json", "parallel_target"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(par_json.status.code(), Some(7));
    let json: serde_json::Value = serde_json::from_slice(&par_json.stdout).expect("valid JSON");
    assert_eq!(json["success"], false);
}

#[test]
fn test_run_level_errors_still_emit_error_prefix() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @cd ./does_not_exist
bad_cd() echo "hi"
"#,
    );

    let missing_fn = test_command_local(&binary)
        .arg("no_such_function")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(missing_fn.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing_fn.stderr)
            .contains("error: Function 'no_such_function' not found")
    );

    let bad_cd = test_command_local(&binary)
        .arg("bad_cd")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(bad_cd.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_cd.stderr).contains("error: directory specified in @cd"));

    // Script file execution propagates exact non-zero exit code
    let script_path = temp_dir.path().join("fail.run");
    std::fs::write(&script_path, "exit 9\n").unwrap();
    let script_out = test_command_local(&binary)
        .arg(&script_path)
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(script_out.status.code(), Some(9));
}

#[cfg(unix)]
#[test]
fn test_signal_terminated_process_exit_code() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r"
killed() {
    kill -TERM $$
}
",
    );

    let stream_out = test_command_local(&binary)
        .arg("killed")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(stream_out.status.code(), Some(128 + 15));

    let json_out = test_command_local(&binary)
        .args(["-o", "json", "killed"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(json_out.status.code(), Some(128 + 15));
    let json: serde_json::Value = serde_json::from_slice(&json_out.stdout).expect("valid JSON");
    assert_eq!(json["outputs"][0]["exit_code"], 128 + 15);
}
