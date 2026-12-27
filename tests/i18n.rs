//! Language selection: `--lang zh|en` beats the locale; the locale
//! (LC_ALL > LC_MESSAGES > LANG, containing `zh`) is the default.
//! JSON field names and `message` values stay English in both languages.

use std::process::Command;

use svgvet::{check_svg, Lang};

fn bin() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_svgvet"));
    // Isolate from the developer/CI locale unless a test sets it.
    cmd.env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("LANG", "C");
    cmd
}

fn example(name: &str) -> String {
    format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn stdout(args: &[&str]) -> (Option<i32>, String) {
    let out = bin().args(args).output().unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn locale_detection_precedence() {
    assert_eq!(Lang::detect(Some("zh_CN.UTF-8"), None, None), Lang::Zh);
    assert_eq!(
        Lang::detect(Some("en_US.UTF-8"), None, Some("zh_CN")),
        Lang::En
    );
    assert_eq!(
        Lang::detect(Some(""), Some("zh_TW"), Some("en_US")),
        Lang::Zh
    );
    assert_eq!(Lang::detect(None, None, Some("zh")), Lang::Zh);
    assert_eq!(Lang::detect(None, None, Some("C.UTF-8")), Lang::En);
    assert_eq!(Lang::detect(None, None, None), Lang::En);
    assert_eq!(Lang::parse("zh"), Some(Lang::Zh));
    assert_eq!(Lang::parse("zh-CN"), Some(Lang::Zh));
    assert_eq!(Lang::parse("en_US.UTF-8"), Some(Lang::En));
    assert_eq!(Lang::parse("fr"), None);
}

#[test]
fn help_chinese_and_english() {
    let (code, out) = stdout(&["--lang", "zh", "--help"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("入库前体检"), "{out}");
    assert!(out.contains("只报不改"), "{out}");
    assert!(out.contains("事件处理"), "{out}");
    assert!(out.contains("退出码：0 通过"), "{out}");

    let (code, out) = stdout(&["--lang=en", "--help"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("USAGE:"), "{out}");
    assert!(out.contains("--lang zh|en"), "{out}");
}

#[test]
fn locale_env_selects_chinese_and_explicit_lang_wins() {
    let out = bin()
        .env("LANG", "zh_CN.UTF-8")
        .args(["check", &example("good.svg")])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("通过 — 无发现"));

    // LC_ALL=en overrides LANG=zh; --lang zh overrides both.
    let out = bin()
        .env("LC_ALL", "en_US.UTF-8")
        .env("LANG", "zh_CN.UTF-8")
        .args(["check", &example("good.svg")])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("ok — no findings"));

    let out = bin()
        .env("LC_ALL", "en_US.UTF-8")
        .args(["check", &example("good.svg"), "--lang", "zh"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("通过 — 无发现"));
}

#[test]
fn chinese_report_terms_and_english_json() {
    let (code, out) = stdout(&["check", &example("evil.svg"), "--lang", "zh"]);
    assert_eq!(code, Some(1));
    for needle in [
        "项安全",
        "[安全/严重] SEC001",
        "脚本元素",
        "事件处理属性",
        "外部资源",
        "[质量/警告] QUA017",
        "未通过",
    ] {
        assert!(out.contains(needle), "missing {needle} in:\n{out}");
    }

    // JSON: field names and message values stay English even with --lang zh.
    let (code, out) = stdout(&["check", &example("evil.svg"), "--lang", "zh", "--json"]);
    assert_eq!(code, Some(1));
    let parsed = svgvet::json::parse(&out).unwrap();
    assert_eq!(parsed.get("ok"), Some(&svgvet::json::Value::Bool(false)));
    assert!(out.contains("\"axis\":\"security\""), "{out}");
    assert!(out.contains("\"severity\":\"critical\""), "{out}");
    assert!(out.contains("executes when the SVG is opened"), "{out}");
}

#[test]
fn chinese_errors_and_bad_lang() {
    let out = bin().args(["--lang", "zh", "frobnicate"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("未知命令"));

    let out = bin()
        .args(["check", "--lang", "zh", "--fail-on", "bogus", "x.svg"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("只能是"));

    let out = bin().args(["--lang", "fr", "--help"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--lang"));
}

/// Every finding code the scanner can emit must have a real Chinese
/// rendering (contains CJK, differs from the English message) — this
/// guards the translation templates against new untranslated codes.
#[test]
fn every_finding_code_has_chinese_message() {
    let big = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><!--{}--><rect width=\"9\" height=\"9\" fill=\"red\"/></svg>",
        "x".repeat(1_100_000)
    );
    let cases: Vec<String> = vec![
        String::new(), // QUA012 empty
        "hello, no svg here".into(),
        big, // QUA015
        "prose\n```\n<svg></svg>\ntrailing".into(), // QUA011 x3, QUA001/002/004/016
        "<!DOCTYPE svg SYSTEM \"https://evil.example/x.dtd\"><svg xmlns=\"http://example.com/wrong\" viewBox=\"bad\" width=\"0\" height=\"-1\"><rect width=\"1\" height=\"1\" fill=\"red\"/></svg>".into(), // SEC011 QUA001 QUA002 QUA020 QUA016
        "<!DOCTYPE svg><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><rect width=\"9\" height=\"9\" fill=\"red\"/></svg>".into(), // SEC009 warn
        "<!ENTITY x \"y\"><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><rect width=\"9\" height=\"9\" fill=\"red\"/></svg>".into(), // SEC009 entity
        "<?xml-stylesheet href=\"https://evil.example/x.css\"?><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><rect width=\"9\" height=\"9\" fill=\"red\"/></svg>".into(), // SEC010 pi
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><!-- never closed".into(), // QUA010 unterminated
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><script>x()</script><foreignObject/><iframe/><embed/><link href=\"x.css\"/><meta http-equiv=\"refresh\" content=\"0\"/><meta charset=\"utf-8\"/><video src=\"v.mp4\"/></svg>".into(), // SEC001/002/010 variants
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\" onload=\"x()\"><title>t</title><a href=\"https://example.com/\">x</a><a href=\"javascript:x()\">y</a><image href=\"data:text/html;base64,PHNjcmlwdD4=\"/><image href=\"data:application/pdf;base64,AAAA\"/><use href=\"other.svg#i\"/></svg>".into(), // SEC003/004/005/006
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><style>@import 'x.css'; .a{width:expression(x())} .b{fill:url(data:image/png;base64,AA)} .c{fill:url(https://evil.example/p.png)} .d{fill:url(javascript:x())}</style><rect width=\"9\" height=\"9\" fill=\"red\" style=\"fill:url(https://evil.example/q.png)\"/></svg>".into(), // SEC008/012/004 css
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><set attributeName=\"href\" to=\"https://example.com\"/><animate attributeName=\"href\" values=\"javascript:x()\"/><animate attributeName=\"opacity\" values=\"1;0\"/></svg>".into(), // SEC007 variants
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 NaN 10\"><title>t</title><path d=\"\"/><path d=\"M1 1\"/><text>Tom & Jerry</text><rect id=\"a\" x=\"NaN\" width=\"1\" height=\"1\" fill=\"red\"/><rect id=\"a\" width=\"1\" height=\"1\" fill=\"red\"/><circle r=\"1\" fill=\"url(#nope)\"/></svg>".into(), // QUA002/003/005/007/009/013/019
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><rect width=\"9\" height=\"9\" fill=\"none\"/></svg>".into(), // QUA006
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><image href=\"data:image/png;base64,iVBORw0KGgo=\" width=\"1\" height=\"1\"/></svg>".into(), // QUA008 + SEC005 warn
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title><g><rect width=\"1\" height=\"1\" fill=\"red\"/></svg></span>".into(), // QUA010 unclosed + stray
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 10 10\"><title>t</title><use xlink:href=\"#a\"/><rect id=\"a\" width=\"1\" height=\"1\" fill=\"red\"/></svg>".into(), // QUA017
    ];
    let mut seen = std::collections::HashSet::new();
    for case in &cases {
        let report = check_svg("case.svg", case);
        for f in &report.findings {
            seen.insert(f.code);
            assert!(
                f.message_zh
                    .chars()
                    .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
                "{} zh message has no Chinese: {:?} (en: {:?})",
                f.code,
                f.message_zh,
                f.message
            );
            assert_ne!(f.message_zh, f.message, "{} untranslated", f.code);
        }
    }
    // The full code catalogue (SEC001-012, QUA001-013/015-017/019/020).
    for code in [
        "SEC001", "SEC002", "SEC003", "SEC004", "SEC005", "SEC006", "SEC007", "SEC008", "SEC009",
        "SEC010", "SEC011", "SEC012", "QUA001", "QUA002", "QUA003", "QUA004", "QUA005", "QUA006",
        "QUA007", "QUA008", "QUA009", "QUA010", "QUA011", "QUA012", "QUA013", "QUA015", "QUA016",
        "QUA017", "QUA019", "QUA020",
    ] {
        assert!(seen.contains(code), "test cases never emitted {code}");
    }
}
