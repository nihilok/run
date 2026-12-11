//! Polyglot language tests (Python, Node, Ruby, shebang)

#![allow(clippy::unwrap_used)]
#![allow(clippy::expect_used)]

mod common;

use common::*;
use std::process::Command;

// Python tests

#[test]
fn test_shell_attribute_python() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell python
math() {
    import sys
    result = 10 + 20
    print(f"Result: {result}")
}
"#,
    );

    if is_python_available() {
        let output = Command::new(&binary)
            .arg("math")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Result: 30"));
    }
}

#[test]
fn test_shell_attribute_python_with_args() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell python
greet() {
    import sys
    name = sys.argv[1] if len(sys.argv) > 1 else "World"
    print(f"Hello, {name}!")
}
"#,
    );

    if is_python_available() {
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
}

#[test]
fn test_shell_python_multiline_with_loop() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell python
loop() {
    for i in range(1, 4):
        print(f"Number: {i}")
}
"#,
    );

    if is_python_available() {
        let output = Command::new(&binary)
            .arg("loop")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Number: 1"));
        assert!(stdout.contains("Number: 2"));
        assert!(stdout.contains("Number: 3"));
    }
}

#[test]
fn test_shebang_python_basic() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
py() {
    #!/usr/bin/env python3
    print("Hello from Python shebang")
}
"#,
    );

    if is_python_available() {
        let output = Command::new(&binary)
            .arg("py")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Hello from Python shebang"));
    }
}

#[test]
fn test_shebang_python3_explicit() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
py3() {
    #!/usr/bin/python3
    print("Explicit python3")
}
"#,
    );

    if is_python_available() {
        let output = Command::new(&binary)
            .arg("py3")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Explicit python3"));
    }
}

// Node tests

#[test]
fn test_shell_attribute_node() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r"
# @shell node
js() {
    const result = 15 + 25;
    console.log(`Result: ${result}`);
}
",
    );

    if is_node_available() {
        let output = Command::new(&binary)
            .arg("js")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Result: 40"));
    }
}

#[test]
fn test_shell_attribute_node_with_args() {
    if !is_node_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell node
greet() {
    const args = process.argv.slice(1);
    if (args.length > 0) {
        console.log(`Hello, ${args[0]}!`);
    } else {
        console.log("Hello, World!");
    }
}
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
fn test_shell_node_multiline_with_loop() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r"
# @shell node
loop() {
    for (let i = 1; i <= 3; i++) {
        console.log(`Count: ${i}`);
    }
}
",
    );

    if is_node_available() {
        let output = Command::new(&binary)
            .arg("loop")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Count: 1"));
        assert!(stdout.contains("Count: 2"));
        assert!(stdout.contains("Count: 3"));
    }
}

#[test]
fn test_shebang_node() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
node_func() {
    #!/usr/bin/env node
    console.log("Hello from Node shebang");
}
"#,
    );

    if is_node_available() {
        let output = Command::new(&binary)
            .arg("node_func")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Hello from Node shebang"));
    }
}

// Ruby tests

#[test]
fn test_shell_attribute_ruby() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell ruby
rb() {
    result = 5 * 6
    puts "Result: #{result}"
}
"#,
    );

    if is_ruby_available() {
        let output = Command::new(&binary)
            .arg("rb")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Result: 30"));
    }
}

#[test]
fn test_shebang_ruby() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
ruby_func() {
    #!/usr/bin/env ruby
    puts "Hello from Ruby shebang"
}
"#,
    );

    if is_ruby_available() {
        let output = Command::new(&binary)
            .arg("ruby_func")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");

        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Hello from Ruby shebang"));
    }
}

#[test]
fn test_no_shebang_uses_default_shell() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
test() {
    echo "Default shell"
}
"#,
    );

    let output = Command::new(&binary)
        .arg("test")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Default shell"));
}

// Polyglot named parameter tests

#[test]
fn test_python_named_param() {
    if !is_python_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell python
greet(name) {
    print(f"Hello, {name}!")
}
"#,
    );

    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"), "stdout: {stdout}");
}

#[test]
fn test_python_named_param_with_default() {
    if !is_python_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell python
greet(name, greeting = "Hello") {
    print(f"{greeting}, {name}!")
}
"#,
    );

    // Test with default
    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"), "stdout: {stdout}");

    // Test overriding default
    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .arg("Hi")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hi, World!"), "stdout: {stdout}");
}

#[test]
fn test_node_named_param() {
    if !is_node_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r"
# @shell node
greet(name) {
    console.log(`Hello, ${name}!`);
}
",
    );

    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"), "stdout: {stdout}");
}

#[test]
fn test_node_named_param_with_default() {
    if !is_node_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell node
greet(name, greeting = "Hello") {
    console.log(`${greeting}, ${name}!`);
}
"#,
    );

    // Test with default
    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"), "stdout: {stdout}");

    // Test overriding default
    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .arg("Hi")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hi, World!"), "stdout: {stdout}");
}

#[test]
fn test_python_no_params_still_works() {
    if !is_python_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell python
hello() {
    print("Hello, World!")
}
"#,
    );

    let output = Command::new(&binary)
        .arg("hello")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"), "stdout: {stdout}");
}

#[test]
fn test_ruby_named_param() {
    if !is_ruby_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell ruby
greet(name) {
    puts "Hello, #{name}!"
}
"#,
    );

    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"), "stdout: {stdout}");
}

#[test]
fn test_ruby_named_param_with_default() {
    if !is_ruby_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r##"
# @shell ruby
greet(name, greeting = "Hello") {
    puts "#{greeting}, #{name}!"
}
"##,
    );

    // Test with default
    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, World!"), "stdout: {stdout}");

    // Test overriding default
    let output = Command::new(&binary)
        .arg("greet")
        .arg("World")
        .arg("Hi")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hi, World!"), "stdout: {stdout}");
}

#[test]
fn test_shell_attribute_bash_explicit() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell bash
bash_func() {
    echo "Explicit bash"
}
"#,
    );

    let output = Command::new(&binary)
        .arg("bash_func")
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Explicit bash"));
}

#[test]
fn test_python_typed_param_validation() {
    if !is_python_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let marker = temp_dir.path().join("py_executed.marker");

    create_runfile(
        temp_dir.path(),
        &format!(
            r#"
# @shell python
calc(count: int, ratio: float, flag: bool, cfg: object) {{
    open("{}", "w").close()
    print(f"{{type(count).__name__}}={{count}} {{type(ratio).__name__}}={{ratio}} {{type(flag).__name__}}={{flag}} {{type(cfg).__name__}}={{cfg['k']}}")
}}
"#,
            marker.display()
        ),
    );

    let ok_out = Command::new(&binary)
        .args(["calc", "42", "2.5", "yes", r#"{"k":"v"}"#])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        ok_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ok_out.stderr)
    );
    assert!(marker.exists());
    let stdout = String::from_utf8_lossy(&ok_out.stdout);
    assert!(
        stdout.contains("int=42 float=2.5 bool=True dict=v"),
        "stdout: {stdout}"
    );
    std::fs::remove_file(&marker).unwrap();

    // Missing required arg fails cleanly before running Python body
    let missing_out = Command::new(&binary)
        .args(["calc", "42"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(missing_out.status.code(), Some(2));
    assert!(
        !marker.exists(),
        "Python body must not run when required args are missing"
    );
    let missing_stderr = String::from_utf8_lossy(&missing_out.stderr);
    assert!(missing_stderr.contains("ratio"), "stderr: {missing_stderr}");

    // Invalid typed args fail cleanly in Rust with exit code 2 (no Python Traceback)
    let bad_out = Command::new(&binary)
        .args(["calc", "abc", "2.5", "yes", r#"{"k":"v"}"#])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(bad_out.status.code(), Some(2));
    assert!(
        !marker.exists(),
        "Python body must not run on invalid typed arg"
    );
    let stderr = String::from_utf8_lossy(&bad_out.stderr);
    assert!(!stderr.contains("Traceback"), "stderr: {stderr}");
    assert!(stderr.contains("calc"), "stderr: {stderr}");
    assert!(stderr.contains("count"), "stderr: {stderr}");
    assert!(stderr.contains("abc"), "stderr: {stderr}");
}

#[test]
fn test_node_typed_param_validation() {
    if !is_node_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let marker = temp_dir.path().join("node_executed.marker");

    create_runfile(
        temp_dir.path(),
        &format!(
            r#"
# @shell node
check(count: int, cfg: object, flag: bool = true) {{
    require("fs").writeFileSync("{}", "1");
    console.log(typeof count + "=" + count + " " + typeof cfg + "=" + cfg.ok + " " + typeof flag + "=" + flag);
}}
"#,
            marker.display()
        ),
    );

    let ok_out = Command::new(&binary)
        .args(["check", "7", r#"{"ok":true}"#, "no"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        ok_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ok_out.stderr)
    );
    assert!(marker.exists());
    assert!(String::from_utf8_lossy(&ok_out.stdout).contains("number=7 object=true boolean=false"));
    std::fs::remove_file(&marker).unwrap();

    // Previously parseInt("abc", 10) silently produced NaN inside Node; now rejected pre-execution
    let bad_out = Command::new(&binary)
        .args(["check", "abc", r#"{"ok":true}"#])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(bad_out.status.code(), Some(2));
    assert!(
        !marker.exists(),
        "Node body must not run on invalid typed arg"
    );
    let stderr = String::from_utf8_lossy(&bad_out.stderr);
    assert!(stderr.contains("count"), "stderr: {stderr}");
    assert!(stderr.contains("abc"), "stderr: {stderr}");
}

#[test]
fn test_ruby_typed_param_validation() {
    if !is_ruby_available() {
        return;
    }

    let binary = get_binary_path();
    let temp_dir = create_temp_dir();
    let marker = temp_dir.path().join("ruby_executed.marker");

    create_runfile(
        temp_dir.path(),
        &format!(
            r##"
# @shell ruby
check(count: int, ratio: float, flag: bool = true) {{
    File.write("{}", "1")
    puts "#{{count}}:#{{ratio}}:#{{flag}}"
}}
"##,
            marker.display()
        ),
    );

    let ok_out = Command::new(&binary)
        .args(["check", "12", "3.5", "NO"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert!(
        ok_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ok_out.stderr)
    );
    assert!(marker.exists());
    assert!(String::from_utf8_lossy(&ok_out.stdout).contains("12:3.5:false"));
    std::fs::remove_file(&marker).unwrap();

    // Previously "abc".to_i silently coerced to 0 in Ruby; now rejected pre-execution
    let bad_out = Command::new(&binary)
        .args(["check", "abc", "3.5"])
        .current_dir(temp_dir.path())
        .output()
        .expect("Failed to execute command");
    assert_eq!(bad_out.status.code(), Some(2));
    assert!(
        !marker.exists(),
        "Ruby body must not run on invalid typed arg"
    );
    let stderr = String::from_utf8_lossy(&bad_out.stderr);
    assert!(stderr.contains("count"), "stderr: {stderr}");
    assert!(stderr.contains("abc"), "stderr: {stderr}");
}

#[test]
fn test_polyglot_exit_code_propagation_stream_and_structured() {
    let binary = get_binary_path();
    let temp_dir = create_temp_dir();

    create_runfile(
        temp_dir.path(),
        r#"
# @shell python
py_fail() {
    import sys
    print("py stdout")
    print("py stderr", file=sys.stderr)
    sys.exit(2)
}

# @shell node
node_fail() {
    console.error("node stderr");
    process.exit(3);
}

# @shell ruby
ruby_fail() {
    warn "ruby stderr"
    exit 4
}
"#,
    );

    if is_python_available() {
        let py_stream = Command::new(&binary)
            .arg("py_fail")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");
        assert_eq!(py_stream.status.code(), Some(2));
        let py_stderr = String::from_utf8_lossy(&py_stream.stderr);
        assert!(py_stderr.contains("py stderr"), "stderr: {py_stderr}");
        assert!(
            !py_stderr.contains("command failed (exit code"),
            "unexpected wrapper line: {py_stderr}"
        );

        let py_json = Command::new(&binary)
            .args(["-o", "json", "py_fail"])
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");
        assert_eq!(py_json.status.code(), Some(2));
        let json: serde_json::Value = serde_json::from_slice(&py_json.stdout).expect("valid JSON");
        assert_eq!(json["success"], false);
        assert_eq!(json["outputs"][0]["exit_code"], 2);

        let py_md = Command::new(&binary)
            .args(["-o", "markdown", "py_fail"])
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");
        assert_eq!(py_md.status.code(), Some(2));
        let md = String::from_utf8_lossy(&py_md.stdout);
        assert!(md.contains("**Exit Code:** 2"), "md: {md}");
    }

    if is_node_available() {
        let node_stream = Command::new(&binary)
            .arg("node_fail")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");
        assert_eq!(node_stream.status.code(), Some(3));
        assert!(
            !String::from_utf8_lossy(&node_stream.stderr).contains("command failed (exit code")
        );
    }

    if is_ruby_available() {
        let ruby_stream = Command::new(&binary)
            .arg("ruby_fail")
            .current_dir(temp_dir.path())
            .output()
            .expect("Failed to execute command");
        assert_eq!(ruby_stream.status.code(), Some(4));
        assert!(
            !String::from_utf8_lossy(&ruby_stream.stderr).contains("command failed (exit code")
        );
    }
}
