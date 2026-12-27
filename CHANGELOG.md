# Changelog

All notable changes to svgvet are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/); versions follow SemVer.

## [Unreleased]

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

## [0.1.0] - 2026-12-28

Local prototype, not yet published.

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
