use svgvet::{check_svg, Axis, Severity};

fn codes(svg: &str) -> Vec<&'static str> {
    check_svg("test.svg", svg)
        .findings
        .iter()
        .map(|f| f.code)
        .collect()
}

fn wrap(inner: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><title>t</title>{inner}</svg>"##
    )
}

#[test]
fn good_svg_is_clean() {
    let svg = wrap(r##"<rect width="10" height="10" fill="#123456"/>"##);
    let report = check_svg("good.svg", &svg);
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    assert!(!report.fails("any"));
}

#[test]
fn script_and_event_handlers_are_critical() {
    let svg =
        wrap(r##"<script>alert(1)</script><rect width="9" height="9" fill="red" onload="x()"/>"##);
    let report = check_svg("evil.svg", &svg);
    assert!(codes(&svg).contains(&"SEC001"));
    assert!(codes(&svg).contains(&"SEC003"));
    assert_eq!(report.max_severity(), Some(Severity::Critical));
    assert!(report.fails("security"));
    assert!(!report.fails("quality") || report.count(Axis::Quality) > 0);
}

#[test]
fn foreign_object_and_iframe() {
    let svg = wrap(
        r##"<foreignObject><div xmlns="http://www.w3.org/1999/xhtml"><iframe src="https://x.example/"></iframe></div></foreignObject><rect width="9" height="9" fill="red"/>"##,
    );
    let c = codes(&svg);
    assert!(c.contains(&"SEC002"), "{c:?}");
    assert!(c.contains(&"SEC010"), "{c:?}");
    assert!(c.contains(&"SEC006"), "{c:?}"); // external iframe src
}

#[test]
fn javascript_and_data_hrefs() {
    let svg = wrap(
        r##"<a href="javascript:alert(1)"><rect width="9" height="9" fill="red"/></a><a href="java&#x09;script:alert(2)"><circle r="2" fill="red"/></a><image href="data:text/html;base64,PHNjcmlwdD4="/>"##,
    );
    let c = codes(&svg);
    assert_eq!(c.iter().filter(|x| **x == "SEC004").count(), 2, "{c:?}");
    assert!(c.contains(&"SEC005"), "{c:?}");
}

#[test]
fn external_use_and_image_refs() {
    let svg = wrap(
        r##"<use href="https://cdn.example/sprite.svg#i"/><use href="icons.svg#i"/><image href="//cdn.example/p.png"/><rect width="9" height="9" fill="red"/>"##,
    );
    let c = codes(&svg);
    assert_eq!(c.iter().filter(|x| **x == "SEC006").count(), 3, "{c:?}");
}

#[test]
fn internal_use_ref_is_fine() {
    let svg = wrap(r##"<defs><path id="p" d="M0 0L9 9L0 9Z" fill="red"/></defs><use href="#p"/>"##);
    assert!(check_svg("ok.svg", &svg).findings.is_empty());
}

#[test]
fn smil_set_href_is_critical_plain_animate_warns() {
    let svg = wrap(
        r##"<rect width="9" height="9" fill="red"/><set attributeName="href" to="javascript:x()"/><animate attributeName="opacity" values="1;0"/>"##,
    );
    let report = check_svg("smil.svg", &svg);
    let smil: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.code == "SEC007")
        .collect();
    assert_eq!(smil.len(), 2);
    assert!(smil.iter().any(|f| f.severity == Severity::Critical));
    assert!(smil.iter().any(|f| f.severity == Severity::Warn));
}

#[test]
fn style_import_and_external_url() {
    let svg = wrap(
        r##"<style>@import "https://x.example/a.css"; .a{fill:url(https://x.example/p.png)}</style><rect class="a" width="9" height="9"/>"##,
    );
    let c = codes(&svg);
    assert!(c.iter().filter(|x| **x == "SEC008").count() >= 2, "{c:?}");
}

#[test]
fn css_escapes_do_not_hide_import_or_url() {
    // Browsers honour CSS escapes in identifiers and strings, so the
    // escaped spellings load exactly like the plain forms.
    let svg = wrap(
        r##"<style>@\69mport "https://evil.example/a.css"; .a{fill:u\72l(https://evil.example/p.png)} .b{fill:url("https\://evil.example/q.png")}</style><rect class="a" width="9" height="9" style="background:\75rl(https://evil.example/r.png)"/>"##,
    );
    let c = codes(&svg);
    assert_eq!(c.iter().filter(|x| **x == "SEC008").count(), 4, "{c:?}");
    // Escaped legacy constructs and script URIs are caught too.
    let svg = wrap(
        r##"<rect width="9" height="9" fill="red" style="width:expr\65ssion(alert(1));background:url(javascr\69pt:alert(1))"/>"##,
    );
    let c = codes(&svg);
    assert!(c.contains(&"SEC012"), "{c:?}");
    assert!(c.contains(&"SEC004"), "{c:?}");
    // Harmless escapes (font name, internal paint server) stay clean.
    let svg = wrap(
        r##"<defs><linearGradient id="g"/></defs><style>.a{font-family:\41rial;fill:url(#g)}</style><rect class="a" width="9" height="9"/>"##,
    );
    assert!(check_svg("ok.svg", &svg).findings.is_empty());
}

#[test]
fn doctype_entity_is_critical() {
    let svg = concat!(
        "<!DOCTYPE svg [ <!ENTITY xxe SYSTEM \"file:///etc/passwd\"> ]>",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><title>t</title>",
        "<rect width=\"9\" height=\"9\" fill=\"red\"/></svg>"
    );
    let report = check_svg("xxe.svg", svg);
    assert!(report
        .findings
        .iter()
        .any(|f| f.code == "SEC009" && f.severity == Severity::Critical));
}

#[test]
fn missing_xmlns_and_viewbox() {
    let c = codes(r##"<svg><title>t</title><rect width="9" height="9" fill="red"/></svg>"##);
    assert!(c.contains(&"QUA001"), "{c:?}");
    assert!(c.contains(&"QUA002"), "{c:?}");
}

#[test]
fn malformed_viewbox() {
    for vb in ["0 0 10", "0 0 -10 10", "0 0 10 0", "a b c d"] {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}"><title>t</title><rect width="9" height="9" fill="red"/></svg>"##
        );
        assert!(codes(&svg).contains(&"QUA002"), "viewBox {vb}");
    }
}

#[test]
fn nan_and_infinity_coordinates() {
    let svg = wrap(r##"<rect x="NaN" y="-Infinity" width="9" height="9" fill="red"/>"##);
    assert!(codes(&svg).contains(&"QUA003"));
}

#[test]
fn no_drawing_and_empty_path() {
    let empty = wrap(r##"<defs><linearGradient id="g"/></defs>"##);
    assert!(codes(&empty).contains(&"QUA004"));
    let svg = wrap(r##"<path d=""/><path d="M1 1"/>"##);
    assert_eq!(codes(&svg).iter().filter(|x| **x == "QUA005").count(), 2);
}

#[test]
fn all_fill_none_looks_blank_but_stroke_saves_it() {
    let blank = wrap(r##"<rect width="9" height="9" fill="none"/><circle r="3" fill="none"/>"##);
    assert!(codes(&blank).contains(&"QUA006"));
    let stroked = wrap(r##"<rect width="9" height="9" fill="none" stroke="red"/>"##);
    assert!(!codes(&stroked).contains(&"QUA006"));
}

#[test]
fn partial_opacity_is_not_blank_but_zero_opacity_is() {
    // Regression: substring matching flagged `opacity:0.5` and
    // `fill-opacity:0.5` as fully transparent (QUA006 false positive).
    for inner in [
        r##"<rect width="9" height="9" style="opacity:0.5"/>"##,
        r##"<rect width="9" height="9" style="fill-opacity:0.5"/>"##,
        r##"<rect width="9" height="9" opacity="0.05"/>"##,
        r##"<rect width="9" height="9" fill="none" stroke="red" stroke-opacity="0.5"/>"##,
    ] {
        assert!(!codes(&wrap(inner)).contains(&"QUA006"), "{inner}");
    }
    for inner in [
        r##"<rect width="9" height="9" style="opacity:0"/>"##,
        r##"<rect width="9" height="9" style="opacity: 0.00 !important"/>"##,
        r##"<rect width="9" height="9" opacity="0%"/>"##,
        r##"<rect width="9" height="9" fill-opacity="0"/>"##,
        // fill:none saved only by a stroke that cannot paint:
        r##"<rect width="9" height="9" fill="none" stroke="red" stroke-width="0"/>"##,
        r##"<rect width="9" height="9" fill="none" stroke="red" style="stroke-opacity:0"/>"##,
        r##"<line x1="0" y1="0" x2="9" y2="9" stroke="red" stroke-width="0px"/>"##,
    ] {
        assert!(codes(&wrap(inner)).contains(&"QUA006"), "{inner}");
    }
}

#[test]
fn utf8_bom_is_not_prose() {
    let svg = format!(
        "\u{feff}{}",
        wrap(r##"<rect width="9" height="9" fill="red"/>"##)
    );
    let report = check_svg("bom.svg", &svg);
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}

#[test]
fn live_text_and_base64_raster() {
    let svg =
        wrap(r##"<text x="1" y="5">hi</text><image href="data:image/png;base64,iVBORw0KGgo="/>"##);
    let c = codes(&svg);
    assert!(c.contains(&"QUA007"), "{c:?}");
    assert!(c.contains(&"QUA008"), "{c:?}");
}

#[test]
fn bare_ampersand() {
    let svg = wrap(
        r##"<text x="1" y="5">Tom &amp; Jerry & Spike</text><rect width="9" height="9" fill="red"/>"##,
    );
    assert_eq!(codes(&svg).iter().filter(|x| **x == "QUA009").count(), 1);
}

#[test]
fn unclosed_and_stray_tags() {
    let svg = wrap(r##"<g><rect width="9" height="9" fill="red"/></span>"##);
    assert!(codes(&svg).contains(&"QUA010"));
}

#[test]
fn prose_and_code_fence() {
    let svg = format!(
        "Here you go:\n```svg\n{}\n```\nHope it helps!",
        wrap(r##"<rect width="9" height="9" fill="red"/>"##)
    );
    let c = codes(&svg);
    assert!(c.iter().filter(|x| **x == "QUA011").count() >= 2, "{c:?}");
}

#[test]
fn comment_content_does_not_trigger_script_check() {
    let svg =
        wrap(r##"<!-- <script>alert(1)</script> --><rect width="9" height="9" fill="red"/>"##);
    assert!(!codes(&svg).contains(&"SEC001"));
    assert!(check_svg("c.svg", &svg).findings.is_empty());
}

#[test]
fn broken_internal_ref_and_duplicate_id() {
    let svg = wrap(
        r##"<rect id="a" width="9" height="9" fill="url(#nope)"/><circle id="a" r="2" fill="red"/>"##,
    );
    let c = codes(&svg);
    assert!(c.contains(&"QUA019"), "{c:?}");
    assert!(c.contains(&"QUA013"), "{c:?}");
}

#[test]
fn fail_on_axis_selection() {
    // Quality-only problem: missing viewBox.
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><title>t</title><rect width="9" height="9" fill="red"/></svg>"##;
    let report = check_svg("q.svg", svg);
    assert!(report.fails("quality"));
    assert!(report.fails("any"));
    assert!(!report.fails("security"));
}

#[test]
fn json_report_shape() {
    let report = check_svg("x.svg", &wrap(r##"<script>x()</script>"##));
    let parsed = svgvet::json::parse(&report.to_json()).unwrap();
    assert_eq!(parsed.get("file").unwrap().as_str(), Some("x.svg"));
    assert_eq!(parsed.get("ok"), Some(&svgvet::json::Value::Bool(false)));
    let findings = parsed.get("findings").unwrap().as_arr().unwrap();
    assert!(findings
        .iter()
        .any(|f| f.get("code").unwrap().as_str() == Some("SEC001")));
}

#[test]
fn style_cdata_and_comment_wrappers_do_not_hide_css() {
    // CDATA is how XML SVG carries live CSS inside <style>; HTML-comment
    // wrapped CSS is applied by HTML parsers. Neither may mask @import/url().
    for body in [
        r##"<![CDATA[@import url(https://evil.example/a.css);]]>"##,
        r##"<!-- @import url(https://evil.example/a.css); -->"##,
        r##"<![CDATA[.a{fill:url(https://evil.example/p.png)}]]>"##,
        r##"<!-- .a{fill:url(https://evil.example/p.png)} -->"##,
    ] {
        let svg = wrap(&format!(
            r##"<style>{body}</style><rect width="9" height="9" fill="red"/>"##
        ));
        assert!(codes(&svg).contains(&"SEC008"), "{body}: {:?}", codes(&svg));
    }
    // A <style> that is itself commented out stays masked.
    let svg = wrap(
        r##"<!-- <style>@import url(https://evil.example/a.css);</style> --><rect width="9" height="9" fill="red"/>"##,
    );
    assert!(!codes(&svg).contains(&"SEC008"), "{:?}", codes(&svg));
    // Benign CDATA CSS with an internal paint reference stays clean.
    let svg = wrap(
        r##"<defs><linearGradient id="g"/></defs><style><![CDATA[.a{fill:url(#g)}]]></style><rect class="a" width="9" height="9"/>"##,
    );
    assert!(
        check_svg("ok.svg", &svg).findings.is_empty(),
        "{:?}",
        check_svg("ok.svg", &svg).findings
    );
}

#[test]
fn external_ref_scheme_variants() {
    // Browsers resolve all of these to an external https:// URL.
    let svg = wrap(
        r##"<image href="https:evil.example/a.png"/><image href="https:\\evil.example\b.png"/><image href="http:/evil.example/c.png"/><use href="\\evil.example/sprite.svg#i"/><use href="/\evil.example/sprite.svg#i"/><rect width="9" height="9" fill="red"/>"##,
    );
    let c = codes(&svg);
    assert_eq!(c.iter().filter(|x| **x == "SEC006").count(), 5, "{c:?}");
}

#[test]
fn html_early_comment_and_pi_closings_do_not_hide_script() {
    // Abruptly / incorrectly closed comments and bogus-comment PIs end
    // where HTML tokenization ends them; the script after is live markup.
    for prefix in [
        "<!-->",
        "<!--->",
        "<!-- --!>",
        "<!-- x --!>",
        "<?x>",
        "<?x y>",
        "<!bogus>",
        "<![cdata[>",
        "<!\u{e9}\u{e9}\u{e9}\u{e9}>",
    ] {
        let svg = wrap(&format!(
            r##"{prefix}<script>alert(1)</script><rect width="9" height="9" fill="red"/>"##
        ));
        assert!(
            codes(&svg).contains(&"SEC001"),
            "{prefix}: {:?}",
            codes(&svg)
        );
    }
    // Well-formed XML PI and comment still behave: no script finding, and
    // xml-stylesheet is still caught.
    let svg = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?><?xml-stylesheet href="https://evil.example/a.css"?>{}"##,
        wrap(r##"<!-- <script>alert(1)</script> --><rect width="9" height="9" fill="red"/>"##)
    );
    let c = codes(&svg);
    assert!(!c.contains(&"SEC001"), "{c:?}");
    assert!(c.contains(&"SEC010"), "{c:?}");
}
