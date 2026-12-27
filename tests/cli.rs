use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_svgvet"))
}

fn example(name: &str) -> String {
    format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn good_example_exits_zero() {
    let out = bin()
        .args(["check", &example("good.svg")])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn evil_example_exits_one_and_json_parses() {
    let out = bin()
        .args(["check", &example("evil.svg"), "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let parsed = svgvet::json::parse(&String::from_utf8_lossy(&out.stdout)).unwrap();
    assert_eq!(parsed.get("ok"), Some(&svgvet::json::Value::Bool(false)));
    let summary = parsed.get("summary").unwrap();
    assert!(matches!(summary.get("critical"), Some(svgvet::json::Value::Num(n)) if *n >= 4.0));
}

#[test]
fn broken_example_fails_quality_but_not_security_gate() {
    // broken.svg has one security warn (embedded data:image), so the
    // security gate also trips; quality must trip regardless.
    let out = bin()
        .args(["check", &example("broken.svg"), "--fail-on", "quality"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let out = bin()
        .args(["check", &example("good.svg"), "--fail-on=security"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn missing_file_and_bad_usage_exit_two() {
    let out = bin()
        .args(["check", "/nonexistent/nope.svg"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = bin().args(["check"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = bin()
        .args(["check", "--fail-on", "bogus", "x.svg"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = bin().args(["frobnicate"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn stdin_check() {
    let mut child = bin()
        .args(["check", "-", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><title>t</title><rect width="9" height="9" fill="red" onclick="x()"/></svg>"##)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("SEC003"));
}

#[test]
fn mcp_stdio_round_trip() {
    let mut child = bin()
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2024-11-05"}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"check_svg","arguments":{{"svg":"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><script>x()</script></svg>"}}}}}}"#
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{stdout}");
    let init = svgvet::json::parse(lines[0]).unwrap();
    assert_eq!(
        init.get("result")
            .and_then(|r| r.get("serverInfo"))
            .and_then(|s| s.get("name"))
            .and_then(|n| n.as_str()),
        Some("svgvet")
    );
    let list = svgvet::json::parse(lines[1]).unwrap();
    let tools = list
        .get("result")
        .and_then(|r| r.get("tools"))
        .and_then(|t| t.as_arr())
        .unwrap();
    assert_eq!(tools[0].get("name").unwrap().as_str(), Some("check_svg"));
    let call = svgvet::json::parse(lines[2]).unwrap();
    let structured = call
        .get("result")
        .and_then(|r| r.get("structuredContent"))
        .unwrap();
    assert_eq!(
        structured.get("ok"),
        Some(&svgvet::json::Value::Bool(false))
    );
}

#[test]
fn mcp_non_string_paths_are_an_error_not_silently_dropped() {
    let mut child = bin()
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        // Mixed array: the valid entry must not make the bad one vanish.
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"check_svg","arguments":{{"paths":["{}" ,42]}}}}}}"#,
            // Escape: on Windows the path contains backslashes, which are
            // invalid raw inside a JSON string.
            svgvet::json::escape(&example("good.svg"))
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"check_svg","arguments":{{"paths":"good.svg"}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"check_svg","arguments":{{"path":42}}}}}}"#
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{stdout}");
    for (line, needle) in lines.iter().zip([
        "paths[1] must be a string",
        "paths must be an array",
        "path must be a string",
    ]) {
        let parsed = svgvet::json::parse(line).unwrap();
        let result = parsed.get("result").unwrap();
        assert_eq!(
            result.get("isError"),
            Some(&svgvet::json::Value::Bool(true)),
            "{line}"
        );
        assert!(line.contains(needle), "{line}");
    }
}
