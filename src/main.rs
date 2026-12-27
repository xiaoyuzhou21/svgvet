//! svgvet CLI + MCP stdio server.
//!
//! Exit codes: 0 = pass, 1 = findings on the `--fail-on` axis,
//! 2 = usage or I/O error. svgvet only reports; it never modifies a file.

use std::io::{BufRead, Read, Write};
use std::process::ExitCode;

use svgvet::json::{self, Value};
use svgvet::{check_svg, Axis, Report, Severity};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
svgvet — vet AI-generated SVG before it enters your repo (report-only, never rewrites)

USAGE:
    svgvet check <file...> [--json] [--fail-on security|quality|any]
    svgvet mcp                 MCP server over stdio (tool: check_svg)
    svgvet --help | --version

CHECK:
    <file...>            SVG files to vet; use - to read stdin
    --json               machine-readable report on stdout
    --fail-on <axis>     which axis fails the run (default: any).
                         Any finding on that axis, warn included, exits 1.

AXES:
    security  script, foreignObject/iframe, on* handlers, javascript:/data:
              hrefs, external href/use/image refs, SMIL animate/set,
              CSS url()/@import, DOCTYPE ENTITY, xml-stylesheet, …
    quality   missing xmlns/viewBox, malformed viewBox, NaN/Infinity
              coordinates, no drawing elements, empty path, all-fill-none
              blank signs, live <text>, embedded base64 raster, bare &,
              unclosed tags, prose/code fences mixed into the file, …

SEVERITY: critical > high > warn. Findings carry stable codes (SEC001…, QUA001…).

EXIT CODES: 0 pass · 1 findings on the --fail-on axis · 2 usage / I/O error

NOT A SANITIZER: svgvet reports, it does not clean and cannot guarantee an
SVG is safe. To clean one, use DOMPurify or svg-hush, then re-run svgvet.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("check") => run_check(&args[1..]),
        Some("mcp") => run_mcp(),
        Some("--help") | Some("-h") | Some("help") | None => {
            print!("{HELP}");
            if args.is_empty() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            }
        }
        Some("--version") | Some("-V") | Some("version") => {
            println!("svgvet {VERSION}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("svgvet: unknown command {other:?}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

fn run_check(args: &[String]) -> ExitCode {
    let mut json_out = false;
    let mut fail_on = "any".to_string();
    let mut files: Vec<String> = Vec::new();
    let mut i = 0;
    let mut only_files = false;
    while i < args.len() {
        let arg = &args[i];
        if only_files {
            files.push(arg.clone());
        } else if arg == "--" {
            only_files = true;
        } else if arg == "--json" {
            json_out = true;
        } else if arg == "--fail-on" {
            i += 1;
            match args.get(i) {
                Some(v) if matches!(v.as_str(), "security" | "quality" | "any") => {
                    fail_on = v.clone();
                }
                _ => {
                    eprintln!("svgvet: --fail-on needs one of: security, quality, any");
                    return ExitCode::from(2);
                }
            }
        } else if let Some(v) = arg.strip_prefix("--fail-on=") {
            if matches!(v, "security" | "quality" | "any") {
                fail_on = v.to_string();
            } else {
                eprintln!("svgvet: --fail-on needs one of: security, quality, any");
                return ExitCode::from(2);
            }
        } else if arg.starts_with('-') && arg != "-" {
            eprintln!("svgvet: unknown flag {arg:?} (see svgvet --help)");
            return ExitCode::from(2);
        } else {
            files.push(arg.clone());
        }
        i += 1;
    }
    if files.is_empty() {
        eprintln!("svgvet: check needs at least one file (or - for stdin)\n\n{HELP}");
        return ExitCode::from(2);
    }

    let mut reports: Vec<Report> = Vec::new();
    let mut errors: Vec<(String, String)> = Vec::new();
    for file in &files {
        let content = if file == "-" {
            let mut buf = String::new();
            match std::io::stdin().read_to_string(&mut buf) {
                Ok(_) => Ok(buf),
                Err(e) => Err(e.to_string()),
            }
        } else {
            std::fs::read_to_string(file).map_err(|e| e.to_string())
        };
        match content {
            Ok(text) => {
                let name = if file == "-" {
                    "<stdin>"
                } else {
                    file.as_str()
                };
                reports.push(check_svg(name, &text));
            }
            Err(e) => errors.push((file.clone(), e)),
        }
    }

    let any_fail = reports.iter().any(|r| r.fails(&fail_on));

    if json_out {
        println!("{}", reports_json(&reports, &errors, &fail_on, any_fail));
    } else {
        for report in &reports {
            print_human(report);
        }
        for (file, err) in &errors {
            eprintln!("{file}: error: {err}");
        }
        let sec: usize = reports.iter().map(|r| r.count(Axis::Security)).sum();
        let qua: usize = reports.iter().map(|r| r.count(Axis::Quality)).sum();
        println!(
            "svgvet: {} file(s), {} security finding(s), {} quality finding(s), fail-on={} -> {}",
            reports.len(),
            sec,
            qua,
            fail_on,
            if !errors.is_empty() {
                "ERROR"
            } else if any_fail {
                "FAIL"
            } else {
                "PASS"
            }
        );
    }

    if !errors.is_empty() {
        ExitCode::from(2)
    } else if any_fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn print_human(report: &Report) {
    if report.findings.is_empty() {
        println!("{}: ok — no findings", report.name);
        return;
    }
    println!(
        "{}: {} security, {} quality finding(s)",
        report.name,
        report.count(Axis::Security),
        report.count(Axis::Quality)
    );
    for f in &report.findings {
        println!(
            "  [{}/{}] {} line {}: {}",
            f.axis.as_str(),
            f.severity.as_str(),
            f.code,
            f.line,
            f.message
        );
    }
}

fn reports_json(
    reports: &[Report],
    errors: &[(String, String)],
    fail_on: &str,
    any_fail: bool,
) -> String {
    let sec: usize = reports.iter().map(|r| r.count(Axis::Security)).sum();
    let qua: usize = reports.iter().map(|r| r.count(Axis::Quality)).sum();
    let crit: usize = reports
        .iter()
        .flat_map(|r| &r.findings)
        .filter(|f| f.severity == Severity::Critical)
        .count();
    let mut out = String::new();
    out.push_str("{\"tool\":\"svgvet\",\"version\":\"");
    out.push_str(VERSION);
    out.push_str("\",\"fail_on\":\"");
    out.push_str(fail_on);
    out.push_str("\",\"ok\":");
    out.push_str(if any_fail || !errors.is_empty() {
        "false"
    } else {
        "true"
    });
    out.push_str(",\"summary\":{\"files\":");
    out.push_str(&reports.len().to_string());
    out.push_str(",\"security\":");
    out.push_str(&sec.to_string());
    out.push_str(",\"quality\":");
    out.push_str(&qua.to_string());
    out.push_str(",\"critical\":");
    out.push_str(&crit.to_string());
    out.push_str(",\"errors\":");
    out.push_str(&errors.len().to_string());
    out.push_str("},\"files\":[");
    for (i, r) in reports.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&r.to_json());
    }
    out.push_str("],\"errors\":[");
    for (i, (file, err)) in errors.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"file\":\"");
        out.push_str(&json::escape(file));
        out.push_str("\",\"error\":\"");
        out.push_str(&json::escape(err));
        out.push_str("\"}");
    }
    out.push_str("]}");
    out
}

// ---------------------------------------------------------------------------
// MCP over stdio (newline-delimited JSON-RPC 2.0)
// ---------------------------------------------------------------------------

fn run_mcp() -> ExitCode {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_rpc(&line) {
            let _ = writeln!(stdout, "{response}");
            let _ = stdout.flush();
        }
    }
    ExitCode::SUCCESS
}

fn rpc_result(id: &Value, result_json: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{}}}",
        id.to_string_compact(),
        result_json
    )
}

fn rpc_error(id: &Value, code: i64, message: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":{},\"message\":\"{}\"}}}}",
        id.to_string_compact(),
        code,
        json::escape(message)
    )
}

fn handle_rpc(line: &str) -> Option<String> {
    let req = match json::parse(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(rpc_error(
                &Value::Null,
                -32700,
                &format!("parse error: {e}"),
            ));
        }
    };
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let is_notification = req.get("id").is_none();
    match method {
        "initialize" => {
            let proto = req
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(|p| p.as_str())
                .unwrap_or("2024-11-05");
            Some(rpc_result(
                &id,
                &format!(
                    "{{\"protocolVersion\":\"{}\",\"capabilities\":{{\"tools\":{{}}}},\"serverInfo\":{{\"name\":\"svgvet\",\"version\":\"{}\"}}}}",
                    json::escape(proto),
                    VERSION
                ),
            ))
        }
        "ping" => Some(rpc_result(&id, "{}")),
        "tools/list" => Some(rpc_result(&id, TOOLS_LIST)),
        "tools/call" => Some(handle_tool_call(&id, req.get("params"))),
        m if m.starts_with("notifications/") => None,
        _ => {
            if is_notification {
                None
            } else {
                Some(rpc_error(
                    &id,
                    -32601,
                    &format!("method not found: {method}"),
                ))
            }
        }
    }
}

const TOOLS_LIST: &str = r#"{"tools":[{"name":"check_svg","description":"Vet SVG content or files before they enter a repo: two-axis (security + quality) report-only check. Returns findings with codes/severities/lines. Does not clean or guarantee safety; use DOMPurify/svg-hush to sanitize.","inputSchema":{"type":"object","properties":{"svg":{"type":"string","description":"SVG document text to check"},"name":{"type":"string","description":"Display name for svg content (default <inline>)"},"path":{"type":"string","description":"Path to one SVG file to check"},"paths":{"type":"array","items":{"type":"string"},"description":"Paths to SVG files to check"},"fail_on":{"type":"string","enum":["security","quality","any"],"description":"Which axis fails (default any)"}}}}]}"#;

fn handle_tool_call(id: &Value, params: Option<&Value>) -> String {
    let params = match params {
        Some(p) => p,
        None => return rpc_error(id, -32602, "missing params"),
    };
    let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
    if name != "check_svg" {
        return rpc_error(id, -32602, &format!("unknown tool: {name}"));
    }
    let args = params.get("arguments").cloned().unwrap_or(Value::Null);
    let fail_on = args
        .get("fail_on")
        .and_then(|v| v.as_str())
        .filter(|v| matches!(*v, "security" | "quality" | "any"))
        .unwrap_or("any");

    let mut reports: Vec<Report> = Vec::new();
    let mut errors: Vec<(String, String)> = Vec::new();

    if let Some(svg) = args.get("svg").and_then(|v| v.as_str()) {
        let display = args
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("<inline>");
        reports.push(check_svg(display, svg));
    }
    let mut paths: Vec<String> = Vec::new();
    if let Some(p) = args.get("path") {
        match p.as_str() {
            Some(p) => paths.push(p.to_string()),
            None => return tool_error(id, "check_svg path must be a string"),
        }
    }
    if let Some(value) = args.get("paths") {
        match value.as_arr() {
            Some(arr) => {
                for (index, item) in arr.iter().enumerate() {
                    match item.as_str() {
                        Some(p) => paths.push(p.to_string()),
                        // Never silently drop a requested file: a non-string
                        // entry is a caller error, not a file to skip.
                        None => {
                            return tool_error(
                                id,
                                &format!("check_svg paths[{index}] must be a string"),
                            );
                        }
                    }
                }
            }
            None => return tool_error(id, "check_svg paths must be an array of strings"),
        }
    }
    for path in &paths {
        match std::fs::read_to_string(path) {
            Ok(text) => reports.push(check_svg(path, &text)),
            Err(e) => errors.push((path.clone(), e.to_string())),
        }
    }

    if reports.is_empty() && errors.is_empty() {
        return tool_error(id, "check_svg needs one of: svg, path, paths");
    }
    let any_fail = reports.iter().any(|r| r.fails(fail_on));
    let report_json = reports_json(&reports, &errors, fail_on, any_fail);
    let is_error = !errors.is_empty();
    rpc_result(
        id,
        &format!(
            "{{\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"structuredContent\":{},\"isError\":{}}}",
            json::escape(&report_json),
            report_json,
            is_error
        ),
    )
}

fn tool_error(id: &Value, message: &str) -> String {
    rpc_result(
        id,
        &format!(
            "{{\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"isError\":true}}",
            json::escape(message)
        ),
    )
}
