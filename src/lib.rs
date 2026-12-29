//! svgvet — read-only, two-axis vetting for AI-generated SVG before it enters
//! a repository. It only reports; it never rewrites, cleans or "fixes" a file.
//!
//! Two axes:
//! * **security** — script / event handlers / `javascript:` & `data:` hrefs /
//!   external references / SMIL / CSS `url()` & `@import` / DOCTYPE entities /
//!   embedded HTML (`foreignObject`, `iframe`, …).
//! * **quality** — missing `xmlns`/`viewBox`, NaN/Infinity coordinates, empty
//!   or invisible drawing, live `<text>`, embedded base64 raster, bare `&`,
//!   unclosed tags, prose / code fences pasted around the SVG.
//!
//! This is a scanner, not a sanitizer and not a guarantee of safety. To clean
//! an SVG use a real sanitizer such as DOMPurify or svg-hush.

pub mod i18n;
pub mod json;

pub use i18n::Lang;

use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Security,
    Quality,
}

impl Axis {
    pub fn as_str(self) -> &'static str {
        match self {
            Axis::Security => "security",
            Axis::Quality => "quality",
        }
    }
    /// Human-report label; `as_str` stays the stable JSON value.
    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Axis::Security, Lang::Zh) => "安全",
            (Axis::Quality, Lang::Zh) => "质量",
            _ => self.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warn = 1,
    High = 2,
    Critical = 3,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::High => "high",
            Severity::Warn => "warn",
        }
    }
    /// Human-report label; `as_str` stays the stable JSON value.
    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Severity::Critical, Lang::Zh) => "严重",
            (Severity::High, Lang::Zh) => "高",
            (Severity::Warn, Lang::Zh) => "警告",
            _ => self.as_str(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub axis: Axis,
    pub severity: Severity,
    pub code: &'static str,
    /// English message; also the JSON `message` value (stable for agents).
    pub message: String,
    /// Chinese rendering of `message` for the human report.
    pub message_zh: String,
    /// 1-based line number, 0 when not applicable.
    pub line: usize,
}

impl Finding {
    pub fn message_for(&self, lang: Lang) -> &str {
        match lang {
            Lang::Zh => &self.message_zh,
            Lang::En => &self.message,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub name: String,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn count(&self, axis: Axis) -> usize {
        self.findings.iter().filter(|f| f.axis == axis).count()
    }
    pub fn max_severity(&self) -> Option<Severity> {
        self.findings.iter().map(|f| f.severity).max()
    }
    /// `fail_on`: "security" | "quality" | "any". Any finding (warn included)
    /// on the selected axis fails.
    pub fn fails(&self, fail_on: &str) -> bool {
        match fail_on {
            "security" => self.count(Axis::Security) > 0,
            "quality" => self.count(Axis::Quality) > 0,
            _ => !self.findings.is_empty(),
        }
    }
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\"file\":\"");
        out.push_str(&json::escape(&self.name));
        out.push_str("\",\"ok\":");
        out.push_str(if self.findings.is_empty() {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"counts\":{\"security\":");
        out.push_str(&self.count(Axis::Security).to_string());
        out.push_str(",\"quality\":");
        out.push_str(&self.count(Axis::Quality).to_string());
        out.push_str(",\"critical\":");
        out.push_str(
            &self
                .findings
                .iter()
                .filter(|f| f.severity == Severity::Critical)
                .count()
                .to_string(),
        );
        out.push_str(",\"high\":");
        out.push_str(
            &self
                .findings
                .iter()
                .filter(|f| f.severity == Severity::High)
                .count()
                .to_string(),
        );
        out.push_str(",\"warn\":");
        out.push_str(
            &self
                .findings
                .iter()
                .filter(|f| f.severity == Severity::Warn)
                .count()
                .to_string(),
        );
        out.push_str("},\"findings\":[");
        for (i, f) in self.findings.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"axis\":\"");
            out.push_str(f.axis.as_str());
            out.push_str("\",\"severity\":\"");
            out.push_str(f.severity.as_str());
            out.push_str("\",\"code\":\"");
            out.push_str(f.code);
            out.push_str("\",\"line\":");
            out.push_str(&f.line.to_string());
            out.push_str(",\"message\":\"");
            out.push_str(&json::escape(&f.message));
            out.push_str("\"}");
        }
        out.push_str("]}");
        out
    }
}

// ---------------------------------------------------------------------------
// Rough tag scanner. Not an XML parser: it tokenizes tags/attributes well
// enough to audit, and deliberately keeps going on malformed input so one
// broken file still yields a full report instead of a parse error.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Tag {
    name: String,                 // lowercased, prefix kept (e.g. "svg:script")
    attrs: Vec<(String, String)>, // names lowercased
    line: usize,
    closing: bool,
    self_closing: bool,
    end: usize, // byte index just past '>'
}

impl Tag {
    fn local(&self) -> &str {
        self.name.rsplit(':').next().unwrap_or(&self.name)
    }
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

struct Scan {
    tags: Vec<Tag>,
    /// Content with comments and CDATA blanked out (newlines/length kept),
    /// so raw-text checks do not fire inside them.
    masked: String,
    doctypes: Vec<(usize, String)>, // (line, raw)
    pis: Vec<(usize, String)>,      // processing instructions
    unclosed_comment_or_cdata: Vec<usize>,
}

fn line_of(content: &str, byte_idx: usize) -> usize {
    content[..byte_idx.min(content.len())]
        .bytes()
        .filter(|&b| b == b'\n')
        .count()
        + 1
}

fn scan(content: &str) -> Scan {
    let bytes = content.as_bytes();
    let mut masked: Vec<u8> = bytes.to_vec();
    let mut tags = Vec::new();
    let mut doctypes = Vec::new();
    let mut pis = Vec::new();
    let mut unclosed = Vec::new();
    let mut i = 0usize;

    let blank = |masked: &mut Vec<u8>, from: usize, to: usize| {
        for b in masked.iter_mut().take(to).skip(from) {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    };

    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &content[i..];
        if let Some(after) = rest.strip_prefix("<!--") {
            // HTML tokenization ends a comment at the earliest of `-->` and
            // the incorrectly-closed `--!>`, and `<!-->` / `<!--->` are
            // abruptly-closed empty comments. An XML-only scan for `-->`
            // would mask live markup after those forms (e.g.
            // `<!--><script>…`), so honour all of them.
            let stop = if after.starts_with('>') {
                Some(i + 5)
            } else if after.starts_with("->") {
                Some(i + 6)
            } else {
                let normal = after.find("-->").map(|end| (end, 3));
                let bang = after.find("--!>").map(|end| (end, 4));
                [normal, bang]
                    .into_iter()
                    .flatten()
                    .min_by_key(|(end, _)| *end)
                    .map(|(end, len)| i + 4 + end + len)
            };
            match stop {
                Some(stop) => {
                    blank(&mut masked, i, stop);
                    i = stop;
                }
                None => {
                    unclosed.push(line_of(content, i));
                    blank(&mut masked, i, bytes.len());
                    break;
                }
            }
        } else if let Some(stripped) = rest.strip_prefix("<![CDATA[") {
            match stripped.find("]]>") {
                Some(end) => {
                    let stop = i + 9 + end + 3;
                    blank(&mut masked, i, stop);
                    i = stop;
                }
                None => {
                    unclosed.push(line_of(content, i));
                    blank(&mut masked, i, bytes.len());
                    break;
                }
            }
        } else if rest.starts_with("<?") {
            // In HTML `<?…>` is a bogus comment ending at the first `>`,
            // while an XML processing instruction ends at `?>`. Scanning
            // only for `?>` would skip live markup after e.g. `<?x>` when a
            // later `?>` exists, so end at the first `>` either way (for a
            // well-formed PI that is the `>` of `?>`).
            match rest.find('>') {
                Some(end) => {
                    let raw = &rest[2..end];
                    pis.push((
                        line_of(content, i),
                        raw.strip_suffix('?').unwrap_or(raw).to_string(),
                    ));
                    i += end + 1;
                }
                None => {
                    unclosed.push(line_of(content, i));
                    break;
                }
            }
        } else if rest.starts_with("<!") {
            // Only a real DOCTYPE may carry an internal subset [ ... ] whose
            // entity declarations contain '>', so only it tracks brackets.
            // Anything else (`<!ENTITY …>`, `<![cdata[…>`, bogus comments)
            // ends at the first '>' as in HTML; bracket tracking there
            // would mask markup after a stray '['.
            let is_doctype = rest
                .as_bytes()
                .get(2..9)
                .map(|word| word.eq_ignore_ascii_case(b"doctype"))
                .unwrap_or(false)
                && matches!(rest.as_bytes().get(9), Some(b) if b.is_ascii_whitespace() || *b == b'>' || *b == b'[');
            let stop = if is_doctype {
                let mut j = i + 2;
                let mut depth = 0i32;
                while j < bytes.len() {
                    match bytes[j] {
                        b'[' => depth += 1,
                        b']' => depth -= 1,
                        b'>' if depth <= 0 => break,
                        _ => {}
                    }
                    j += 1;
                }
                (j + 1).min(bytes.len())
            } else {
                rest.find('>').map(|end| i + end + 1).unwrap_or(bytes.len())
            };
            doctypes.push((line_of(content, i), content[i..stop].to_string()));
            i = stop;
        } else {
            match parse_tag(content, i) {
                Some(tag) => {
                    i = tag.end;
                    tags.push(tag);
                }
                None => {
                    i += 1; // stray '<' in text; bare-& / prose checks may fire
                }
            }
        }
    }

    Scan {
        tags,
        masked: String::from_utf8_lossy(&masked).into_owned(),
        doctypes,
        pis,
        unclosed_comment_or_cdata: unclosed,
    }
}

fn parse_tag(content: &str, start: usize) -> Option<Tag> {
    let bytes = content.as_bytes();
    let mut i = start + 1;
    let mut closing = false;
    if bytes.get(i) == Some(&b'/') {
        closing = true;
        i += 1;
    }
    let name_start = i;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'-' | b'_' | b':' | b'.'))
    {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let name = content[name_start..i].to_ascii_lowercase();
    let mut attrs: Vec<(String, String)> = Vec::new();
    let mut self_closing = false;
    loop {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        match bytes.get(i) {
            None => return None, // unterminated tag
            Some(b'>') => {
                i += 1;
                break;
            }
            Some(b'/') => {
                if bytes.get(i + 1) == Some(&b'>') {
                    self_closing = true;
                    i += 2;
                    break;
                }
                i += 1;
            }
            Some(_) => {
                let attr_start = i;
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && !matches!(bytes[i], b'=' | b'>' | b'/')
                {
                    i += 1;
                }
                if i == attr_start {
                    i += 1;
                    continue;
                }
                let attr_name = content[attr_start..i].to_ascii_lowercase();
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                let mut value = String::new();
                if bytes.get(i) == Some(&b'=') {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    match bytes.get(i) {
                        Some(&q @ (b'"' | b'\'')) => {
                            i += 1;
                            let vstart = i;
                            while i < bytes.len() && bytes[i] != q {
                                i += 1;
                            }
                            value = content[vstart..i].to_string();
                            if i < bytes.len() {
                                i += 1; // closing quote
                            }
                        }
                        _ => {
                            let vstart = i;
                            while i < bytes.len()
                                && !bytes[i].is_ascii_whitespace()
                                && bytes[i] != b'>'
                            {
                                i += 1;
                            }
                            value = content[vstart..i].to_string();
                            if value.ends_with('/') && bytes.get(i) == Some(&b'>') {
                                value.pop();
                                self_closing = true;
                            }
                        }
                    }
                }
                attrs.push((attr_name, value));
            }
        }
    }
    Some(Tag {
        name,
        attrs,
        line: line_of(content, start),
        closing,
        self_closing,
        end: i,
    })
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

struct Sink {
    findings: Vec<Finding>,
    per_code: HashMap<&'static str, usize>,
}

impl Sink {
    fn new() -> Self {
        Sink {
            findings: Vec::new(),
            per_code: HashMap::new(),
        }
    }
    fn push(
        &mut self,
        axis: Axis,
        severity: Severity,
        code: &'static str,
        line: usize,
        message: String,
    ) {
        // Cap repeats of the same code so a pathological file cannot flood
        // the report (the first 20 occurrences are plenty to act on).
        let n = self.per_code.entry(code).or_insert(0);
        *n += 1;
        if *n <= 20 {
            let message_zh = i18n::translate_zh(code, &message);
            self.findings.push(Finding {
                axis,
                severity,
                code,
                message,
                message_zh,
                line,
            });
        }
    }
    fn sec(&mut self, severity: Severity, code: &'static str, line: usize, message: String) {
        self.push(Axis::Security, severity, code, line, message);
    }
    fn qua(&mut self, severity: Severity, code: &'static str, line: usize, message: String) {
        self.push(Axis::Quality, severity, code, line, message);
    }
}

/// Decode numeric character references and a few named ones, then strip
/// whitespace/control characters, so `java&#x09;script:` style obfuscation
/// still matches a scheme check. Lowercased.
fn normalize_uri(raw: &str) -> String {
    let mut decoded = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(idx) = rest.find('&') {
        decoded.push_str(&rest[..idx]);
        let tail = &rest[idx..];
        if let Some(semi) = tail.find(';') {
            let entity = &tail[1..semi];
            let ch = if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = entity.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                match entity {
                    "colon" => Some(':'),
                    "Tab" => Some('\t'),
                    "NewLine" => Some('\n'),
                    "amp" => Some('&'),
                    _ => None,
                }
            };
            if let Some(ch) = ch {
                decoded.push(ch);
                rest = &tail[semi + 1..];
                continue;
            }
        }
        decoded.push('&');
        rest = &tail[1..];
    }
    decoded.push_str(rest);
    decoded
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect::<String>()
        .to_ascii_lowercase()
}

fn is_external_ref(normalized: &str) -> bool {
    // Browsers resolve scheme variants without the usual slashes —
    // `https:host`, `https:/host`, `https:\\host` — to `https://host/`,
    // and backslash forms `\\host`, `/\host`, `\/host` to the
    // protocol-relative `//host`. Match the scheme / separator pair, not
    // just the canonical spelling.
    ["http:", "https:", "file:", "ftp:", "blob:", "ws:", "wss:"]
        .iter()
        .any(|scheme| normalized.starts_with(scheme))
        || normalized.starts_with("//")
        || normalized.starts_with("\\\\")
        || normalized.starts_with("/\\")
        || normalized.starts_with("\\/")
}

/// A relative file reference like `icons.svg#x`, `../a.png`, `/abs/path`.
fn is_relative_file_ref(normalized: &str) -> bool {
    if normalized.is_empty() || normalized.starts_with('#') {
        return false;
    }
    // Anything with a scheme was handled elsewhere.
    if normalized.contains(':') {
        return false;
    }
    normalized.contains('.') || normalized.contains('/')
}

fn check_uri_attr(sink: &mut Sink, tag: &Tag, attr: &str, raw: &str) {
    let v = normalize_uri(raw);
    let shown: String = raw.trim().chars().take(80).collect();
    if v.starts_with("javascript:") || v.starts_with("vbscript:") || v.starts_with("livescript:") {
        sink.sec(
            Severity::Critical,
            "SEC004",
            tag.line,
            format!("<{}> {attr} uses a script URI: {shown:?}", tag.local()),
        );
        return;
    }
    if let Some(rest) = v.strip_prefix("data:") {
        let media = rest.split([';', ',']).next().unwrap_or("");
        if matches!(
            media,
            "text/html"
                | "image/svg+xml"
                | "application/xhtml+xml"
                | "text/javascript"
                | "application/javascript"
        ) {
            sink.sec(
                Severity::Critical,
                "SEC005",
                tag.line,
                format!("<{}> {attr} embeds a data:{media} document", tag.local()),
            );
        } else if matches!(
            media,
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/avif"
        ) {
            sink.sec(
                Severity::Warn,
                "SEC005",
                tag.line,
                format!(
                    "<{}> {attr} embeds a data:{media} raster (verify the payload really is that type)",
                    tag.local()
                ),
            );
        } else {
            sink.sec(
                Severity::High,
                "SEC005",
                tag.line,
                format!("<{}> {attr} uses a data: URI ({media})", tag.local()),
            );
        }
        return;
    }
    if is_external_ref(&v) {
        if tag.local() == "a" {
            sink.sec(
                Severity::Warn,
                "SEC006",
                tag.line,
                format!("<a> links to an external URL: {shown:?}"),
            );
        } else {
            sink.sec(
                Severity::High,
                "SEC006",
                tag.line,
                format!(
                    "<{}> {attr} references an external resource: {shown:?} (tracking / supply-chain / offline breakage)",
                    tag.local()
                ),
            );
        }
        return;
    }
    if is_relative_file_ref(&v)
        && matches!(tag.local(), "use" | "image" | "feimage" | "script" | "link")
    {
        sink.sec(
            Severity::High,
            "SEC006",
            tag.line,
            format!(
                "<{}> {attr} references another file: {shown:?} (not self-contained; may not resolve where the SVG is used)",
                tag.local()
            ),
        );
    }
}

/// Strip CDATA / HTML-comment wrappers from a `<style>` body, keeping the
/// CSS inside them visible to `check_css` (see the call site for why).
fn unwrap_style_css(raw: &str) -> String {
    raw.replace("<![CDATA[", " ")
        .replace("]]>", " ")
        .replace("<!--", " ")
        .replace("--!>", " ")
        .replace("-->", " ")
}

/// Decode CSS escapes (`\69` = `i`, `\:` = `:`) per CSS Syntax, so escaped
/// spellings like `@\69mport` or `u\72l(…)` — which browsers honour exactly
/// like the plain forms — cannot slip past the substring checks below.
fn css_unescape(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            None => out.push('\u{fffd}'),
            Some('\n' | '\r' | '\u{0c}') => {
                // Backslash-newline is not a valid escape; drop both so the
                // halves cannot rejoin into a keyword we would miss either.
                chars.next();
            }
            Some(h) if h.is_ascii_hexdigit() => {
                let mut hex = String::new();
                while hex.len() < 6 {
                    match chars.peek() {
                        Some(h) if h.is_ascii_hexdigit() => {
                            hex.push(*h);
                            chars.next();
                        }
                        _ => break,
                    }
                }
                // One whitespace after a hex escape is part of the escape.
                match chars.peek() {
                    Some('\r') => {
                        chars.next();
                        if chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                    }
                    Some(' ' | '\t' | '\n' | '\u{0c}') => {
                        chars.next();
                    }
                    _ => {}
                }
                let cp = u32::from_str_radix(&hex, 16).unwrap_or(0);
                out.push(
                    char::from_u32(cp)
                        .filter(|&c| c != '\0')
                        .unwrap_or('\u{fffd}'),
                );
            }
            Some(_) => out.push(chars.next().unwrap()),
        }
    }
    out
}

fn check_css(sink: &mut Sink, css: &str, line: usize, where_: &str) {
    let unescaped = css_unescape(css);
    let lower = unescaped.to_ascii_lowercase();
    if lower.contains("@import") {
        sink.sec(
            Severity::High,
            "SEC008",
            line,
            format!("{where_} uses @import (external stylesheet load)"),
        );
    }
    if lower.contains("expression(")
        || lower.contains("behavior:")
        || lower.contains("-moz-binding")
    {
        sink.sec(
            Severity::High,
            "SEC012",
            line,
            format!("{where_} uses a legacy scriptable CSS construct (expression/behavior/-moz-binding)"),
        );
    }
    if normalize_uri(&unescaped).contains("javascript:") {
        sink.sec(
            Severity::Critical,
            "SEC004",
            line,
            format!("{where_} contains a javascript: URI"),
        );
    }
    // url(...) targets
    let mut rest = lower.as_str();
    while let Some(idx) = rest.find("url(") {
        let tail = &rest[idx + 4..];
        let end = tail.find(')').unwrap_or(tail.len());
        let target = tail[..end].trim().trim_matches(['"', '\'']);
        let v = normalize_uri(target);
        if v.starts_with('#') {
            // internal paint-server reference: fine
        } else if v.starts_with("data:") {
            sink.sec(
                Severity::High,
                "SEC008",
                line,
                format!("{where_} embeds a data: URI via CSS url()"),
            );
        } else if !v.is_empty() {
            sink.sec(
                Severity::High,
                "SEC008",
                line,
                format!("{where_} loads an external resource via CSS url({target})"),
            );
        }
        rest = &tail[end.min(tail.len())..];
        if rest.is_empty() {
            break;
        }
    }
}

const DRAWING: &[&str] = &[
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text", "image", "use",
];
const SHAPES: &[&str] = &[
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon",
];
/// HTML void elements that may appear inside <foreignObject> without a
/// closing tag; the rough tag-balance check should not flag them.
const VOID: &[&str] = &[
    "br", "hr", "img", "input", "meta", "link", "area", "base", "col", "embed", "source", "track",
    "wbr",
];

// ---------------------------------------------------------------------------
// The check itself
// ---------------------------------------------------------------------------

/// Last value of `prop` in an inline `style` attribute, lowercased.
/// Declarations are parsed properly (split on `;`, then first `:`) so
/// `fill-opacity:0.5` is never mistaken for `opacity:0`.
fn style_decl(style: &str, prop: &str) -> Option<String> {
    let mut found = None;
    for decl in style.split(';') {
        if let Some((name, value)) = decl.split_once(':') {
            if name.trim().eq_ignore_ascii_case(prop) {
                let value = value.trim().to_ascii_lowercase();
                found = Some(
                    value
                        .strip_suffix("!important")
                        .map(|v| v.trim().to_string())
                        .unwrap_or(value),
                );
            }
        }
    }
    found
}

/// True when a CSS/attribute numeric value is exactly zero (`0`, `0.00`,
/// `0%`, `0px`). `0.5` is not zero; `var(--x)` / `calc(…)` are unknown
/// and return false so the rough blank check never guesses.
fn is_zero_number(value: &str) -> bool {
    let v = value.trim();
    let num: String = v
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        .collect();
    let rest = &v[num.len()..];
    if num.is_empty() || !rest.chars().all(|c| c.is_ascii_alphabetic() || c == '%') {
        return false;
    }
    num.parse::<f64>().map(|n| n == 0.0).unwrap_or(false)
}

/// Effective presentation value: inline style wins over the attribute.
fn effective(tag: &Tag, prop: &str) -> Option<String> {
    tag.attr("style")
        .and_then(|style| style_decl(style, prop))
        .or_else(|| tag.attr(prop).map(|v| v.trim().to_ascii_lowercase()))
}

/// Vet one SVG document held in memory. `name` is only used for the report.
pub fn check_svg(name: &str, content: &str) -> Report {
    // A UTF-8 BOM (common from Windows editors) is not prose before the
    // first tag; strip it so QUA011 does not fire on a clean file.
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut sink = Sink::new();
    let scanned = scan(content);
    let tags = &scanned.tags;
    let masked = &scanned.masked;
    let lower = masked.to_ascii_lowercase();

    if content.trim().is_empty() {
        sink.qua(Severity::High, "QUA012", 1, "file is empty".to_string());
        return finish(name, sink);
    }
    if content.len() > 5_000_000 {
        sink.qua(
            Severity::High,
            "QUA015",
            1,
            format!("file is {} KB; AI-generated SVG this large usually embeds raster data or runaway path data", content.len() / 1024),
        );
    } else if content.len() > 1_000_000 {
        sink.qua(
            Severity::Warn,
            "QUA015",
            1,
            format!(
                "file is {} KB; check for embedded raster / bloated path data",
                content.len() / 1024
            ),
        );
    }

    // --- prose / code fences pasted around (or instead of) the SVG --------
    if let Some(idx) = masked.find("```") {
        sink.qua(
            Severity::High,
            "QUA011",
            line_of(masked, idx),
            "markdown code fence (```) mixed into the file; this is chat output, not a clean .svg"
                .to_string(),
        );
    }
    if let Some(first_lt) = masked.find('<') {
        let before = &masked[..first_lt];
        if !before.trim().is_empty() {
            sink.qua(
                Severity::High,
                "QUA011",
                1,
                "prose before the first tag; the file does not start with XML/SVG".to_string(),
            );
        }
    }
    if let Some(root_close) = tags.iter().rev().find(|t| t.closing && t.local() == "svg") {
        let after = &masked[root_close.end..];
        if !after.trim().is_empty() {
            sink.qua(
                Severity::High,
                "QUA011",
                line_of(masked, root_close.end),
                "trailing content after </svg> (prose or a second document)".to_string(),
            );
        }
    }

    // --- DOCTYPE / entities / processing instructions ----------------------
    for (line, raw) in &scanned.doctypes {
        let up = raw.to_ascii_uppercase();
        if up.contains("<!ENTITY") || up.contains(" ENTITY ") || up.contains("\nENTITY") {
            sink.sec(
                Severity::Critical,
                "SEC009",
                *line,
                "DOCTYPE declares ENTITY (XXE / entity-expansion risk in XML parsers)".to_string(),
            );
        } else if up.starts_with("<!DOCTYPE") {
            if up.contains("SYSTEM") || up.contains("PUBLIC") {
                sink.sec(
                    Severity::High,
                    "SEC011",
                    *line,
                    "DOCTYPE references an external DTD (SYSTEM/PUBLIC)".to_string(),
                );
            } else {
                sink.sec(
                    Severity::Warn,
                    "SEC009",
                    *line,
                    "DOCTYPE present; plain SVG needs none, and some parsers handle it unsafely"
                        .to_string(),
                );
            }
        } else if up.starts_with("<!ENTITY") {
            sink.sec(
                Severity::Critical,
                "SEC009",
                *line,
                "ENTITY declaration outside a DOCTYPE".to_string(),
            );
        }
    }
    for (line, pi) in &scanned.pis {
        let p = pi.trim_start().to_ascii_lowercase();
        if p.starts_with("xml-stylesheet") {
            sink.sec(
                Severity::High,
                "SEC010",
                *line,
                "xml-stylesheet processing instruction loads an external stylesheet".to_string(),
            );
        }
    }
    for line in &scanned.unclosed_comment_or_cdata {
        sink.qua(
            Severity::High,
            "QUA010",
            *line,
            "unterminated comment, CDATA section or processing instruction".to_string(),
        );
    }

    // --- bare & ------------------------------------------------------------
    {
        let b = masked.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'&' {
                let tail = &masked[i + 1..];
                let ok = ["amp;", "lt;", "gt;", "quot;", "apos;"]
                    .iter()
                    .any(|e| tail.starts_with(e))
                    || (tail.starts_with('#')
                        && tail[1..]
                            .find(';')
                            .map(|s| {
                                let body = &tail[1..1 + s];
                                body.chars().all(|c| c.is_ascii_alphanumeric()) && !body.is_empty()
                            })
                            .unwrap_or(false));
                if !ok {
                    sink.qua(
                        Severity::High,
                        "QUA009",
                        line_of(masked, i),
                        "bare & is not valid XML; escape it as &amp;".to_string(),
                    );
                }
            }
            i += 1;
        }
    }

    // --- per-tag checks ------------------------------------------------------
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut internal_refs: Vec<(String, usize)> = Vec::new();
    let mut root: Option<&Tag> = None;
    let mut has_title = false;
    let mut drawing: Vec<&Tag> = Vec::new();
    let mut has_style_element = false;

    for tag in tags.iter().filter(|t| !t.closing) {
        let local = tag.local();
        if local == "svg" && root.is_none() {
            root = Some(tag);
        }
        if local == "title" {
            has_title = true;
        }
        if DRAWING.contains(&local) {
            drawing.push(tag);
        }
        if local == "style" {
            has_style_element = true;
        }

        // dangerous elements
        match local {
            "script" => sink.sec(
                Severity::Critical,
                "SEC001",
                tag.line,
                "<script> element: executes when the SVG is opened as a document".to_string(),
            ),
            "foreignobject" => sink.sec(
                Severity::Critical,
                "SEC002",
                tag.line,
                "<foreignObject> embeds arbitrary HTML inside the SVG".to_string(),
            ),
            "iframe" => sink.sec(
                Severity::Critical,
                "SEC010",
                tag.line,
                "<iframe> embeds an external document".to_string(),
            ),
            "embed" | "object" | "form" | "base" | "handler" | "listener" => sink.sec(
                Severity::High,
                "SEC010",
                tag.line,
                format!("<{local}> is an embedding/interactive element that does not belong in a static SVG asset"),
            ),
            "link" => sink.sec(
                Severity::High,
                "SEC010",
                tag.line,
                "<link> loads an external resource (e.g. stylesheet)".to_string(),
            ),
            "meta" => {
                let equiv = tag.attr("http-equiv").unwrap_or("").to_ascii_lowercase();
                if equiv.contains("refresh") {
                    sink.sec(
                        Severity::High,
                        "SEC010",
                        tag.line,
                        "<meta http-equiv=\"refresh\"> redirects when opened as a document".to_string(),
                    );
                } else {
                    sink.sec(
                        Severity::Warn,
                        "SEC010",
                        tag.line,
                        "<meta> element inside SVG".to_string(),
                    );
                }
            }
            "video" | "audio" | "source" | "track" => sink.sec(
                Severity::Warn,
                "SEC010",
                tag.line,
                format!("<{local}> media element inside SVG; external media will not travel with the asset"),
            ),
            _ => {}
        }

        // SMIL animation
        if matches!(
            local,
            "animate" | "set" | "animatetransform" | "animatemotion" | "mpath"
        ) {
            let attr_name = tag.attr("attributename").unwrap_or("").to_ascii_lowercase();
            let values = ["values", "to", "from", "by"]
                .iter()
                .filter_map(|a| tag.attr(a))
                .collect::<Vec<_>>()
                .join(";");
            let nv = normalize_uri(&values);
            if attr_name == "href" || attr_name == "xlink:href" {
                sink.sec(
                    Severity::Critical,
                    "SEC007",
                    tag.line,
                    format!("<{local}> animates href (SMIL can swap a link target after load, e.g. to a script URI)"),
                );
            } else if nv.contains("javascript:") || nv.contains("data:text/html") {
                sink.sec(
                    Severity::Critical,
                    "SEC007",
                    tag.line,
                    format!("<{local}> animates toward a script/data URI"),
                );
            } else {
                sink.sec(
                    Severity::Warn,
                    "SEC007",
                    tag.line,
                    format!("<{local}> SMIL animation: behaviour differs across renderers and sanitizers; confirm it is intended"),
                );
            }
        }

        // attributes
        for (attr, value) in &tag.attrs {
            if attr.len() > 2
                && attr.starts_with("on")
                && attr[2..].chars().all(|c| c.is_ascii_alphabetic())
            {
                sink.sec(
                    Severity::Critical,
                    "SEC003",
                    tag.line,
                    format!("<{local}> has event-handler attribute {attr}= (inline script)"),
                );
            }
            match attr.as_str() {
                "href" | "xlink:href" | "src" | "action" | "formaction" | "poster" | "data"
                    if !(local == "object" && attr == "data" && value.is_empty()) =>
                {
                    // `data` is only a URI on <object>; on other elements it
                    // is usually data-* style metadata, so only check there.
                    if attr != "data" || local == "object" {
                        check_uri_attr(&mut sink, tag, attr, value);
                    }
                }
                "style" => check_css(
                    &mut sink,
                    value,
                    tag.line,
                    &format!("<{local}> style attribute"),
                ),
                _ => {}
            }
            if attr == "xlink:href" {
                sink.qua(
                    Severity::Warn,
                    "QUA017",
                    tag.line,
                    format!("<{local}> uses deprecated xlink:href; plain href is the SVG2 form"),
                );
            }
            // NaN / Infinity in any attribute value (coordinates, transforms…)
            for token in value.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '+'))
            {
                let t = token.to_ascii_lowercase();
                if t == "nan" || t == "infinity" || t == "-infinity" || t == "+infinity" {
                    let shown_attr = if attr == "viewbox" { "viewBox" } else { attr };
                    sink.qua(
                        Severity::High,
                        "QUA003",
                        tag.line,
                        format!("<{local}> {shown_attr} contains {token}: non-finite coordinate, renderers drop or misplace the shape"),
                    );
                    break;
                }
            }
            // embedded base64 raster
            let nv = value.trim().to_ascii_lowercase();
            if nv.starts_with("data:image/") && nv.contains(";base64") {
                let size = if value.len() >= 1024 {
                    format!("~{} KB", value.len() / 1024)
                } else {
                    format!("~{} B", value.len())
                };
                sink.qua(
                    if value.len() > 100_000 {
                        Severity::High
                    } else {
                        Severity::Warn
                    },
                    "QUA008",
                    tag.line,
                    format!("<{local}> embeds a base64 raster image ({size} of attribute); the SVG is a wrapper around a bitmap, not vector art"),
                );
            }
            if attr == "id" && !value.is_empty() {
                if let Some(first) = ids.get(value) {
                    sink.qua(
                        Severity::Warn,
                        "QUA013",
                        tag.line,
                        format!("duplicate id {value:?} (first defined on line {first}); url(#…) references become ambiguous"),
                    );
                } else {
                    ids.insert(value.clone(), tag.line);
                }
            }
            if (attr == "href" || attr == "xlink:href") && value.trim().starts_with('#') {
                internal_refs.push((value.trim()[1..].to_string(), tag.line));
            }
            // url(#id) references in fill/stroke/filter/style/…
            let lv = value.to_ascii_lowercase();
            let mut rest = lv.as_str();
            let mut consumed = 0usize;
            while let Some(idx) = rest.find("url(#") {
                // Slice the original value so id case is preserved.
                let tail = &value[consumed + idx + 5..];
                let end = tail.find([')', '"', '\'', ' ']).unwrap_or(tail.len());
                if end > 0 {
                    internal_refs.push((tail[..end].to_string(), tag.line));
                }
                consumed += idx + 5 + end.min(tail.len());
                rest = &lv[consumed..];
                if rest.is_empty() {
                    break;
                }
            }
        }

        // element-specific quality checks
        match local {
            "path" => {
                let d = tag.attr("d").unwrap_or("").trim();
                if d.is_empty() {
                    sink.qua(
                        Severity::High,
                        "QUA005",
                        tag.line,
                        "<path> has an empty or missing d attribute: it draws nothing".to_string(),
                    );
                } else if !d.chars().any(|c| {
                    matches!(
                        c,
                        'L' | 'l'
                            | 'H'
                            | 'h'
                            | 'V'
                            | 'v'
                            | 'C'
                            | 'c'
                            | 'S'
                            | 's'
                            | 'Q'
                            | 'q'
                            | 'T'
                            | 't'
                            | 'A'
                            | 'a'
                            | 'Z'
                            | 'z'
                    )
                }) {
                    sink.qua(
                        Severity::Warn,
                        "QUA005",
                        tag.line,
                        "<path> d contains only moveto commands: it draws nothing visible"
                            .to_string(),
                    );
                }
            }
            "text" | "tspan" | "textpath" if local == "text" => {
                sink.qua(
                    Severity::Warn,
                    "QUA007",
                    tag.line,
                    "live <text>: rendering depends on fonts available where the SVG is used; outline it if the look must be fixed".to_string(),
                );
            }
            _ => {}
        }
    }

    // --- <style> element contents -------------------------------------------
    // Locate the element in `masked` (so a <style> inside a comment/CDATA
    // does not count), but read the CSS from the original text with CDATA
    // and HTML-comment wrappers unwrapped: inside <style>, <![CDATA[…]]>
    // is how XML SVG carries live CSS, and <!-- … --> wrapped CSS is
    // applied by HTML parsers, so masking either would hide @import/url().
    {
        let mut rest: &str = &lower;
        let mut offset = 0usize;
        while let Some(idx) = rest.find("<style") {
            let name_end = idx + "<style".len();
            if !matches!(rest.as_bytes().get(name_end), Some(b) if b.is_ascii_whitespace() || *b == b'>' || *b == b'/')
            {
                // e.g. <stylesheet>: not a style element, keep scanning.
                offset += name_end;
                rest = &lower[offset..];
                continue;
            }
            let after_open = match rest[idx..].find('>') {
                Some(gt) => idx + gt + 1,
                None => break,
            };
            // Self-closing <style/> has no CSS body.
            if rest[..after_open].ends_with("/>") {
                offset += after_open;
                rest = &lower[offset..];
                continue;
            }
            let mut close = rest.len();
            let mut search = after_open;
            while let Some(found) = rest[search..].find("</style") {
                let candidate = search + found;
                let cand_end = candidate + "</style".len();
                if rest.as_bytes().get(cand_end).is_none()
                    || matches!(rest.as_bytes().get(cand_end), Some(b) if b.is_ascii_whitespace() || *b == b'>' || *b == b'/')
                {
                    close = candidate;
                    break;
                }
                search = cand_end;
            }
            let css = unwrap_style_css(&content[offset + after_open..offset + close]);
            check_css(
                &mut sink,
                &css,
                line_of(masked, offset + idx),
                "<style> element",
            );
            // url(#id) refs inside CSS
            let lcss = css.to_ascii_lowercase();
            let mut r = lcss.as_str();
            let mut consumed = 0usize;
            while let Some(i2) = r.find("url(#") {
                let tail = &css[consumed + i2 + 5..];
                let end = tail.find([')', '"', '\'', ' ']).unwrap_or(tail.len());
                if end > 0 {
                    internal_refs.push((tail[..end].to_string(), line_of(masked, offset + idx)));
                }
                consumed += i2 + 5 + end.min(tail.len());
                r = &lcss[consumed..];
                if r.is_empty() {
                    break;
                }
            }
            offset += close;
            rest = &lower[offset..];
        }
    }

    // --- root element ---------------------------------------------------------
    match root {
        None => sink.qua(
            Severity::High,
            "QUA012",
            1,
            "no <svg> root element found".to_string(),
        ),
        Some(root) => {
            match root.attr("xmlns") {
                None => sink.qua(
                    Severity::Warn,
                    "QUA001",
                    root.line,
                    "root <svg> is missing xmlns=\"http://www.w3.org/2000/svg\"; standalone use (e.g. as <img>) may not render".to_string(),
                ),
                Some(ns) if ns.trim() != "http://www.w3.org/2000/svg" => sink.qua(
                    Severity::High,
                    "QUA001",
                    root.line,
                    format!("root <svg> xmlns is {ns:?}, not the SVG namespace"),
                ),
                _ => {}
            }
            match root.attr("viewbox") {
                None => sink.qua(
                    Severity::Warn,
                    "QUA002",
                    root.line,
                    "root <svg> has no viewBox: it will not scale cleanly to other sizes"
                        .to_string(),
                ),
                Some(vb) => {
                    let parts: Vec<&str> = vb
                        .split(|c: char| c.is_whitespace() || c == ',')
                        .filter(|p| !p.is_empty())
                        .collect();
                    let nums: Vec<Option<f64>> =
                        parts.iter().map(|p| p.parse::<f64>().ok()).collect();
                    let bad = parts.len() != 4
                        || nums
                            .iter()
                            .any(|n| n.map(|v| !v.is_finite()).unwrap_or(true))
                        || nums[2].map(|w| w <= 0.0).unwrap_or(true)
                        || nums[3].map(|h| h <= 0.0).unwrap_or(true);
                    if bad {
                        sink.qua(
                            Severity::High,
                            "QUA002",
                            root.line,
                            format!("viewBox {vb:?} is malformed (want four finite numbers, width/height > 0)"),
                        );
                    }
                }
            }
            for dim in ["width", "height"] {
                if let Some(v) = root.attr(dim) {
                    let num: String = v
                        .trim()
                        .chars()
                        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
                        .collect();
                    if let Ok(n) = num.parse::<f64>() {
                        if n <= 0.0 {
                            sink.qua(
                                Severity::Warn,
                                "QUA020",
                                root.line,
                                format!("root <svg> {dim}={v:?} is zero/negative: the asset renders at no size"),
                            );
                        }
                    }
                }
            }
        }
    }
    if root.is_some() && !has_title {
        sink.qua(
            Severity::Warn,
            "QUA016",
            root.map(|r| r.line).unwrap_or(1),
            "no <title>: screen readers and asset libraries get no name for this SVG".to_string(),
        );
    }

    // --- drawing presence / blankness -----------------------------------------
    if root.is_some() && drawing.is_empty() {
        sink.qua(
            Severity::High,
            "QUA004",
            root.map(|r| r.line).unwrap_or(1),
            "no drawing elements (path/rect/circle/…/text/image/use): the SVG renders blank"
                .to_string(),
        );
    } else if !drawing.is_empty() && !has_style_element {
        // Blank sign: every shape is fill:none with no visible stroke, or
        // fully transparent / display:none. Skipped when a <style> element
        // exists, because CSS classes could paint the shapes (rough check).
        let shapes: Vec<&&Tag> = drawing
            .iter()
            .filter(|t| SHAPES.contains(&t.local()))
            .collect();
        let non_shapes_visible = drawing.iter().any(|t| !SHAPES.contains(&t.local()));
        if !shapes.is_empty() && !non_shapes_visible {
            let invisible = |t: &Tag| -> bool {
                if effective(t, "display").as_deref() == Some("none")
                    || matches!(
                        effective(t, "visibility").as_deref(),
                        Some("hidden") | Some("collapse")
                    )
                    || effective(t, "opacity")
                        .map(|v| is_zero_number(&v))
                        .unwrap_or(false)
                {
                    return true;
                }
                // Fill paints unless it is none/transparent or fully
                // transparent via fill-opacity. (Substring matching here
                // used to flag `opacity:0.5` / `fill-opacity:0.5` as
                // blank; declarations are parsed instead.)
                let fill_invisible = matches!(
                    effective(t, "fill").as_deref(),
                    Some("none") | Some("transparent")
                ) || effective(t, "fill-opacity")
                    .map(|v| is_zero_number(&v))
                    .unwrap_or(false);
                let stroke_visible = match effective(t, "stroke").as_deref() {
                    None | Some("none") | Some("transparent") | Some("") => false,
                    Some(_) => {
                        !effective(t, "stroke-opacity")
                            .map(|v| is_zero_number(&v))
                            .unwrap_or(false)
                            && !effective(t, "stroke-width")
                                .map(|v| is_zero_number(&v))
                                .unwrap_or(false)
                    }
                };
                // line/polyline have no fill area; without a stroke they
                // are invisible regardless of fill.
                if matches!(t.local(), "line" | "polyline") {
                    return !stroke_visible;
                }
                fill_invisible && !stroke_visible
            };
            if shapes.iter().all(|t| invisible(t)) {
                sink.qua(
                    Severity::Warn,
                    "QUA006",
                    shapes[0].line,
                    "every shape is fill:none with no visible stroke (or fully transparent/hidden): the SVG likely renders blank".to_string(),
                );
            }
        }
    }

    // --- broken internal references -------------------------------------------
    {
        let mut seen: HashSet<String> = HashSet::new();
        for (id, line) in &internal_refs {
            if !ids.contains_key(id) && seen.insert(id.clone()) {
                sink.qua(
                    Severity::Warn,
                    "QUA019",
                    *line,
                    format!("reference to #{id} has no matching id in the file (broken gradient/filter/use)"),
                );
            }
        }
    }

    // --- tag balance (rough) ----------------------------------------------------
    {
        let mut stack: Vec<(&str, usize)> = Vec::new();
        for tag in tags {
            let local = tag.local();
            if tag.closing {
                if let Some(pos) = stack.iter().rposition(|(n, _)| *n == local) {
                    for (name, line) in stack.drain(pos + 1..) {
                        sink.qua(
                            Severity::High,
                            "QUA010",
                            line,
                            format!("<{name}> is not closed before </{local}>"),
                        );
                    }
                    stack.pop();
                } else {
                    sink.qua(
                        Severity::High,
                        "QUA010",
                        tag.line,
                        format!("stray closing tag </{local}> with no matching opening tag"),
                    );
                }
            } else if !tag.self_closing && !VOID.contains(&local) {
                stack.push((local, tag.line));
            }
        }
        for (name, line) in stack {
            sink.qua(
                Severity::High,
                "QUA010",
                line,
                format!("<{name}> is never closed"),
            );
        }
    }

    finish(name, sink)
}

fn finish(name: &str, sink: Sink) -> Report {
    let mut findings = sink.findings;
    // Security first, then severity (critical → warn), then line.
    findings.sort_by(|a, b| {
        let axis_rank = |f: &Finding| match f.axis {
            Axis::Security => 0,
            Axis::Quality => 1,
        };
        axis_rank(a)
            .cmp(&axis_rank(b))
            .then(b.severity.cmp(&a.severity))
            .then(a.line.cmp(&b.line))
            .then(a.code.cmp(b.code))
    });
    Report {
        name: name.to_string(),
        findings,
    }
}
