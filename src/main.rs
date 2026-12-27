//! svgvet CLI + MCP stdio server.
//!
//! Exit codes: 0 = pass, 1 = findings on the `--fail-on` axis,
//! 2 = usage or I/O error. svgvet only reports; it never modifies a file.

use std::io::{BufRead, Read, Write};
use std::process::ExitCode;

use svgvet::json::{self, Value};
use svgvet::{check_svg, Axis, Lang, Report, Severity};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
svgvet — vet AI-generated SVG before it enters your repo (report-only, never rewrites)

USAGE:
    svgvet check <file...> [--json] [--fail-on security|quality|any]
    svgvet mcp                 MCP server over stdio (tool: check_svg)
    svgvet --help | --version
    --lang zh|en               interface language (default: locale —
                               LC_ALL/LC_MESSAGES/LANG containing zh → 中文)

CHECK:
    <file...>            SVG files to vet; use - to read stdin
    --json               machine-readable report on stdout (field names and
                         message values stay English in both languages)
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

const HELP_ZH: &str = "\
svgvet — AI 生成的 SVG 入库前体检（只报不改，绝不重写文件）

用法：
    svgvet check <文件...> [--json] [--fail-on security|quality|any]
    svgvet mcp                 stdio 上的 MCP 服务器（工具：check_svg）
    svgvet --help | --version
    --lang zh|en               界面语言（默认跟随 locale：
                               LC_ALL/LC_MESSAGES/LANG 含 zh → 中文，否则英文）

check 体检：
    <文件...>            要体检的 SVG 文件；用 - 从 stdin 读取
    --json               stdout 输出机器可读报告（两种语言下字段名与
                         message 值都保持英文，方便 agent/CI 稳定解析）
    --fail-on <轴>       哪条轴有发现就算未通过（默认 any）。
                         该轴上任何发现（包括警告）都以退出码 1 结束。

双轴：
    安全 security  脚本、foreignObject/iframe、on* 事件处理属性、
                   javascript:/data: 链接、外部链接/资源引用、SMIL
                   animate/set、CSS url()/@import、DOCTYPE ENTITY、
                   xml-stylesheet 等
    质量 quality   缺 xmlns/viewBox、viewBox 格式错误、NaN/Infinity
                   坐标、无绘图元素、空 path、全 fill:none 空白迹象、
                   活 <text>、内嵌 base64 位图、裸 &、标签未闭合、
                   散文/代码围栏混入文件等

严重程度：严重 critical > 高 high > 警告 warn。发现带稳定代码（SEC001…、QUA001…）。

退出码：0 通过 · 1 所选 --fail-on 轴有发现 · 2 用法 / I/O 错误

不是清洗器：svgvet 只报告，不清洗，也不能保证一份 SVG 安全。
要清洗请用 DOMPurify 或 svg-hush，洗完再跑一遍 svgvet 复核。
";

fn help(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => HELP_ZH,
        Lang::En => HELP,
    }
}

/// Pick the message for `lang` (Chinese first argument, English second).
fn t<'a>(lang: Lang, zh: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

/// Pull `--lang zh|en` / `--lang=zh` out of the argument list wherever it
/// appears (before/after the subcommand, among check flags), stopping at
/// `--`. Explicit choice beats the locale. Err carries the bad value.
fn extract_lang(args: &[String]) -> Result<(Option<Lang>, Vec<String>), String> {
    let mut lang = None;
    let mut rest = Vec::new();
    let mut i = 0;
    let mut only_files = false;
    while i < args.len() {
        let arg = &args[i];
        if only_files {
            rest.push(arg.clone());
        } else if arg == "--" {
            only_files = true;
            rest.push(arg.clone());
        } else if arg == "--lang" {
            i += 1;
            match args.get(i) {
                Some(v) => match Lang::parse(v) {
                    Some(l) => lang = Some(l),
                    None => return Err(v.clone()),
                },
                None => return Err(String::new()),
            }
        } else if let Some(v) = arg.strip_prefix("--lang=") {
            match Lang::parse(v) {
                Some(l) => lang = Some(l),
                None => return Err(v.to_string()),
            }
        } else {
            rest.push(arg.clone());
        }
        i += 1;
    }
    Ok((lang, rest))
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let (explicit, args) = match extract_lang(&raw) {
        Ok(pair) => pair,
        Err(bad) => {
            let lang = Lang::from_env();
            if bad.is_empty() {
                eprintln!(
                    "{}",
                    t(
                        lang,
                        "svgvet: --lang 需要一个值：zh 或 en",
                        "svgvet: --lang needs a value: zh or en"
                    )
                );
            } else {
                eprintln!(
                    "svgvet: --lang {} {bad:?} ({})",
                    t(lang, "只接受 zh 或 en，收到", "accepts only zh or en, got"),
                    t(lang, "例：--lang zh", "e.g. --lang zh")
                );
            }
            return ExitCode::from(2);
        }
    };
    let lang = explicit.unwrap_or_else(Lang::from_env);
    match args.first().map(|s| s.as_str()) {
        Some("check") => run_check(&args[1..], lang),
        Some("mcp") => run_mcp(lang),
        Some("--help") | Some("-h") | Some("help") | None => {
            print!("{}", help(lang));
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
            eprintln!(
                "svgvet: {} {other:?}\n\n{}",
                t(lang, "未知命令", "unknown command"),
                help(lang)
            );
            ExitCode::from(2)
        }
    }
}

fn run_check(args: &[String], lang: Lang) -> ExitCode {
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
                    eprintln!(
                        "{}",
                        t(
                            lang,
                            "svgvet: --fail-on 只能是 security、quality、any 之一",
                            "svgvet: --fail-on needs one of: security, quality, any"
                        )
                    );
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
            eprintln!(
                "svgvet: {} {arg:?} ({})",
                t(lang, "未知参数", "unknown flag"),
                t(lang, "见 svgvet --help", "see svgvet --help")
            );
            return ExitCode::from(2);
        } else {
            files.push(arg.clone());
        }
        i += 1;
    }
    if files.is_empty() {
        eprintln!(
            "{}\n\n{}",
            t(
                lang,
                "svgvet: check 至少需要一个文件（或用 - 读 stdin）",
                "svgvet: check needs at least one file (or - for stdin)"
            ),
            help(lang)
        );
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
            print_human(report, lang);
        }
        for (file, err) in &errors {
            eprintln!("{file}: {}: {err}", t(lang, "错误", "error"));
        }
        let sec: usize = reports.iter().map(|r| r.count(Axis::Security)).sum();
        let qua: usize = reports.iter().map(|r| r.count(Axis::Quality)).sum();
        let verdict = if !errors.is_empty() {
            t(lang, "错误", "ERROR")
        } else if any_fail {
            t(lang, "未通过", "FAIL")
        } else {
            t(lang, "通过", "PASS")
        };
        if lang.is_zh() {
            println!(
                "svgvet: {} 个文件，{} 项安全发现，{} 项质量发现，fail-on={} -> {}",
                reports.len(),
                sec,
                qua,
                fail_on,
                verdict
            );
        } else {
            println!(
                "svgvet: {} file(s), {} security finding(s), {} quality finding(s), fail-on={} -> {}",
                reports.len(),
                sec,
                qua,
                fail_on,
                verdict
            );
        }
    }

    if !errors.is_empty() {
        ExitCode::from(2)
    } else if any_fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn print_human(report: &Report, lang: Lang) {
    if report.findings.is_empty() {
        println!(
            "{}: {}",
            report.name,
            t(lang, "通过 — 无发现", "ok — no findings")
        );
        return;
    }
    if lang.is_zh() {
        println!(
            "{}: {} 项安全、{} 项质量发现",
            report.name,
            report.count(Axis::Security),
            report.count(Axis::Quality)
        );
    } else {
        println!(
            "{}: {} security, {} quality finding(s)",
            report.name,
            report.count(Axis::Security),
            report.count(Axis::Quality)
        );
    }
    for f in &report.findings {
        if lang.is_zh() {
            println!(
                "  [{}/{}] {} 第 {} 行：{}",
                f.axis.label(lang),
                f.severity.label(lang),
                f.code,
                f.line,
                f.message_for(lang)
            );
        } else {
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

fn run_mcp(lang: Lang) -> ExitCode {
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
        if let Some(response) = handle_rpc(&line, lang) {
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

fn handle_rpc(line: &str, lang: Lang) -> Option<String> {
    let req = match json::parse(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(rpc_error(
                &Value::Null,
                -32700,
                &format!("{}: {e}", t(lang, "解析错误", "parse error")),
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
        "tools/call" => Some(handle_tool_call(&id, req.get("params"), lang)),
        m if m.starts_with("notifications/") => None,
        _ => {
            if is_notification {
                None
            } else {
                Some(rpc_error(
                    &id,
                    -32601,
                    &format!("{}: {method}", t(lang, "方法不存在", "method not found")),
                ))
            }
        }
    }
}

const TOOLS_LIST: &str = r#"{"tools":[{"name":"check_svg","description":"SVG 入库前体检：安全+质量双轴只报不改，返回带代码/严重程度/行号的发现。不清洗、不保证安全；清洗请用 DOMPurify/svg-hush。| Vet SVG content or files before they enter a repo: two-axis (security + quality) report-only check. Returns findings with codes/severities/lines. Does not clean or guarantee safety; use DOMPurify/svg-hush to sanitize.","inputSchema":{"type":"object","properties":{"svg":{"type":"string","description":"要体检的 SVG 文档文本 | SVG document text to check"},"name":{"type":"string","description":"svg 内容的显示名（默认 <inline>）| Display name for svg content (default <inline>)"},"path":{"type":"string","description":"要体检的一个 SVG 文件路径 | Path to one SVG file to check"},"paths":{"type":"array","items":{"type":"string"},"description":"要体检的 SVG 文件路径列表 | Paths to SVG files to check"},"fail_on":{"type":"string","enum":["security","quality","any"],"description":"哪条轴有发现算未通过（默认 any）| Which axis fails (default any)"}}}}]}"#;

fn handle_tool_call(id: &Value, params: Option<&Value>, lang: Lang) -> String {
    let params = match params {
        Some(p) => p,
        None => return rpc_error(id, -32602, t(lang, "缺少 params", "missing params")),
    };
    let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
    if name != "check_svg" {
        return rpc_error(
            id,
            -32602,
            &format!("{}: {name}", t(lang, "未知工具", "unknown tool")),
        );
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
            None => {
                return tool_error(
                    id,
                    t(
                        lang,
                        "check_svg 的 path 必须是字符串",
                        "check_svg path must be a string",
                    ),
                )
            }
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
                                &if lang.is_zh() {
                                    format!("check_svg 的 paths[{index}] 必须是字符串")
                                } else {
                                    format!("check_svg paths[{index}] must be a string")
                                },
                            );
                        }
                    }
                }
            }
            None => {
                return tool_error(
                    id,
                    t(
                        lang,
                        "check_svg 的 paths 必须是字符串数组",
                        "check_svg paths must be an array of strings",
                    ),
                )
            }
        }
    }
    for path in &paths {
        match std::fs::read_to_string(path) {
            Ok(text) => reports.push(check_svg(path, &text)),
            Err(e) => errors.push((path.clone(), e.to_string())),
        }
    }

    if reports.is_empty() && errors.is_empty() {
        return tool_error(
            id,
            t(
                lang,
                "check_svg 需要 svg、path、paths 之一",
                "check_svg needs one of: svg, path, paths",
            ),
        );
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
