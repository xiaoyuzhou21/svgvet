# Changelog

All notable changes to svgvet are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/); versions follow SemVer.

## [0.1.2] - 2026-12-28

### 修复 / Fixed

- CSS 转义不再能藏住外部加载：检查前先按 CSS Syntax 解转义，
  `@\69mport`、`u\72l(…)`、`url("https\://…")` 这类浏览器照样执行的
  写法现在报 SEC008（转义的 `expression(` / `javascript:` 同理报
  SEC012 / SEC004）；无害转义（字体名、`url(#id)` 内部引用）不误报。
  此前这类文件会得到干净报告——干净报告不等于安全，只报不改口径不变。
- CSS escapes can no longer hide external loads: CSS is unescaped per
  CSS Syntax before checking, so `@\69mport`, `u\72l(…)` and
  `url("https\://…")` — all honoured by browsers — now report SEC008
  (escaped `expression(` / `javascript:` likewise report SEC012 / SEC004);
  harmless escapes (font names, internal `url(#id)`) stay clean. Such
  files previously got a clean report; a clean report is not a safety
  guarantee, and svgvet still only reports, never rewrites.

## [0.1.1] - 2026-12-28

### 新增 / Added

- 中文界面：`--lang zh|en` 显式选择，默认跟随 locale
  （`LC_ALL` > `LC_MESSAGES` > `LANG`，含 `zh` 即中文）。help、人类报告、
  错误信息、MCP 工具描述全部双语（中文在前）；全部发现代码
  （SEC001–SEC012、QUA001–QUA020）都有中文消息。JSON 字段名与 `message`
  值保持英文，agent/CI 解析不变。只报不改口径不变。
- Chinese interface: `--lang zh|en`, defaulting to the locale
  (`LC_ALL` > `LC_MESSAGES` > `LANG`; containing `zh` means Chinese).
  Help, human report, errors and the MCP tool description are bilingual
  (Chinese first); every finding code (SEC001–SEC012, QUA001–QUA020) has a
  Chinese message. JSON field names and `message` values stay English, so
  agent/CI parsing is unchanged. Still report-only, never rewrites.
- Release 说明改为双语中文在前（含中文表头的下载表）。
- Release notes are now bilingual, Chinese first, with a download table
  whose headers are Chinese.

## [0.1.0] - 2026-12-28

### Fixed

- `<style>` CSS wrapped in CDATA or `<!-- … -->` is now unwrapped before the
  CSS check, so `@import` / external `url()` there report SEC008 instead of
  being masked out.
- External-reference detection (SEC006) now catches scheme variants
  browsers resolve to external URLs: `https:host`, `https:/host`,
  `https:\\host`, and backslash protocol-relative forms (`\\host`, `/\host`).
- Comment/PI scanning follows HTML tokenization: abruptly/incorrectly
  closed comments (`<!-->`, `<!--->`, `<!-- --!>`) and bogus comments
  (`<?x>`, `<!…>`) no longer swallow following markup such as `<script>`.
- MCP `check_svg`: non-string `path` / `paths` entries (or a non-array
  `paths`) are now an error instead of being silently dropped.
- CI smoke asserts exit code exactly 1 for the failing examples; the
  release workflow grants `contents: write` only to the publish job and
  verifies the tag matches the `Cargo.toml` version before building.

### Added

- `svgvet check <file...> [--json] [--fail-on security|quality|any]`:
  two-axis, report-only vetting of AI-generated / untrusted SVG.
  - Security axis (SEC001–SEC012): `<script>`, `<foreignObject>`, `on*`
    event handlers, `javascript:`/`data:` hrefs, external `href`/`use`/
    `image` references, SMIL `<animate>`/`<set>`, CSS `@import`/`url()`,
    DOCTYPE/ENTITY (XXE), `<iframe>` and other embedding elements,
    external DTDs, legacy scriptable CSS.
  - Quality axis (QUA001–QUA020): missing/wrong `xmlns`, missing/malformed
    `viewBox`, NaN/Infinity coordinates, no drawing elements, empty path,
    all-`fill:none` blank signs, live `<text>`, embedded base64 raster,
    bare `&`, unclosed tags (rough), prose/code fences mixed into the file,
    duplicate `id`, oversized files, missing `<title>`, deprecated
    `xlink:href`, broken `#id` references, zero/negative root size.
  - Severity grading `critical` > `high` > `warn`, stable codes, line
    numbers, human and JSON reports, exit codes 0/1/2, stdin via `-`.
- `svgvet mcp`: MCP server over stdio exposing the `check_svg` tool
  (`svg` text, `path`, or `paths`; optional `fail_on`).
- Agent skill at `skills/svgvet/SKILL.md` (also `SKILL.md`).
- Examples `examples/good.svg`, `examples/evil.svg`, `examples/broken.svg`
  and a Chinese walkthrough in `demo/README.zh-CN.md`.
- English and Chinese READMEs, honestly stating svgvet is not a sanitizer
  (use DOMPurify / svg-hush to clean).
- CI (fmt/clippy/test) and a 5-platform release workflow with SHA256
  checksums.
- Zero dependencies; single Rust binary.
