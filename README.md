# svgvet

> 🧭 **One entry point**: this tool is now collected under
> [guardvet 守验](https://github.com/xiaoyuzhou21/guardvet) (one binary + one MCP server +
> one routing Skill, with the full tool index and install guide).
> This repo stays and remains usable; maintenance is now a slower weekly pass —
> bug fixes and real-world reports still welcome. Main line:
> [pipefit](https://github.com/xiaoyuzhou21/pipefit) · Featured:
> [unpackvet](https://github.com/xiaoyuzhou21/unpackvet).

**Before AI-generated SVG enters your repo: vet it on two axes — security and quality. Report only, never rewrites.**

**🌐 语言 / Language：[中文说明](README.zh-CN.md) · [English](README.md) · [中文演示](demo/README.zh-CN.md) · [拖放演示页 demo/index.html](demo/index.html)** · CLI 中文界面：`svgvet --lang zh --help`（默认跟随 locale）

An LLM (or a stranger on the internet) hands you an `.svg`. It might contain a
`<script>`, an `onload=` handler, a tracking pixel loaded via `<image href>`,
an XXE-flavoured `<!ENTITY …>` — or it might simply be broken: prose and
markdown fences pasted around the markup, `NaN` coordinates, no `viewBox`,
an empty `<path>`, a base64 PNG wearing an SVG costume. svgvet checks both
axes in one pass and tells you exactly what it found, with line numbers,
stable codes, JSON output and exit codes an AI agent (or CI) can act on.

```console
$ svgvet check examples/evil.svg
examples/evil.svg: 16 security, 1 quality finding(s)
  [security/critical] SEC009 line 2: DOCTYPE declares ENTITY (XXE / entity-expansion risk in XML parsers)
  [security/critical] SEC003 line 3: <svg> has event-handler attribute onload= (inline script)
  [security/critical] SEC001 line 10: <script> element: executes when the SVG is opened as a document
  ...
svgvet: 1 file(s), 16 security finding(s), 1 quality finding(s), fail-on=any -> FAIL
$ echo $?
1
```

## Desktop app (no command line, direct install)

Drag an SVG in for a two-axis vet: security (script, handlers, external refs, SMIL…) and quality (viewBox, empty paths, embedded rasters…). Report-only, never rewrites.

**[⬇️ Download the desktop app (v0.1.3, same page as the CLI)](https://github.com/xiaoyuzhou21/svgvet/releases/tag/v0.1.3)**: macOS `.dmg` / Windows `setup.exe` / Linux `.deb` (plus a portable AppImage) — double-click to install, no tar.gz unpacking. Unsigned build (no certificate bought): macOS right-click → Open on first launch; Windows SmartScreen → More info → Run anyway. Intel Mac not covered yet. See [app/README.md](app/README.md) (Chinese).

## Install (one line / let your AI do it / manual)

macOS / Linux, one line (detects OS/arch, verifies SHA256, installs to `~/.local/bin`, no sudo):

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/svgvet/main/install.sh | sh
```

Windows PowerShell:

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/svgvet/main/install.ps1 | iex
```

> Wary of `curl | sh`? Fair. The script is short — read [install.sh](install.sh) first, or grab the package for your OS from [Releases](https://github.com/xiaoyuzhou21/svgvet/releases) and check it against `SHA256SUMS.txt`. Verify with `svgvet --version`.

**Let your AI install it** — paste this one sentence to your AI agent:

> Please install svgvet for me: download the build for my OS from the latest Release at https://github.com/xiaoyuzhou21/svgvet, verify its SHA256, put it on my PATH, run `svgvet --version` to verify, then tell me how to use it (in one line: vet an SVG before it enters your repo: `svgvet <file.svg>`).

With a Rust toolchain, install from [crates.io](https://crates.io/crates/svgvet): `cargo install svgvet`

## ⚠️ svgvet is not a sanitizer

svgvet **only reports**. It never modifies, cleans or "fixes" a file, and a
clean report **does not guarantee an SVG is safe** — it is a rough scanner,
not a parser-grade security boundary, and novel obfuscations can slip past
any scanner. To actually clean an SVG, use a real sanitizer such as
[DOMPurify](https://github.com/cure53/DOMPurify) or
[svg-hush](https://github.com/cloudflare/svg-hush), then re-run svgvet on the
result as a second opinion. Treat untrusted SVG as untrusted code: prefer
serving it with a restrictive `Content-Security-Policy` / `Content-Disposition`
and never inline it into a page without sanitizing.

## Install

Zero dependencies, a single small Rust binary (~420 KiB). Download a
prebuilt archive for Linux / macOS / Windows from
[Releases](https://github.com/xiaoyuzhou21/svgvet/releases) (verify against
`SHA256SUMS.txt`), or build from source:

```console
cargo build --release
./target/release/svgvet --help
```

## Usage

```console
svgvet check <file...> [--json] [--fail-on security|quality|any]
svgvet mcp                 # MCP server over stdio (tool: check_svg)
svgvet --help | --version
```

- `check` accepts several files at once; `-` reads stdin.
- `--json` prints a machine-readable report (`files[]` with per-file
  `findings[]`, a `summary`, and `errors[]`).
- `--fail-on` picks which axis fails the run (default `any`). Any finding on
  that axis — `warn` included — exits `1`. Use `--fail-on security` as a hard
  gate while quality warnings are still being cleaned up.
- Exit codes: `0` pass · `1` findings on the `--fail-on` axis ·
  `2` usage or I/O error.

### For AI agents

- **CLI**: run `svgvet check candidate.svg --json`, branch on the exit code,
  feed the findings back to the model that generated the SVG.
- **MCP**: `svgvet mcp` speaks MCP over stdio and exposes one tool,
  `check_svg`, accepting `svg` (inline text), `path`, or `paths`, plus an
  optional `fail_on`. It returns the same JSON report as structured content.
- **Skill**: see [`skills/svgvet/SKILL.md`](skills/svgvet/SKILL.md) for an
  agent skill describing the intake workflow.

```json
{ "mcpServers": { "svgvet": { "command": "svgvet", "args": ["mcp"] } } }
```

## What it checks

Severity is `critical` > `high` > `warn`. Codes are stable (`SEC…` security,
`QUA…` quality) so agents and CI can allow-list or escalate specific ones.

### Security axis

| Code | Check |
|---|---|
| SEC001 | `<script>` element |
| SEC002 | `<foreignObject>` (embedded HTML) |
| SEC003 | `on*` event-handler attributes (`onload`, `onclick`, …) |
| SEC004 | `javascript:` / `vbscript:` URIs (incl. entity/whitespace-obfuscated) |
| SEC005 | `data:` hrefs (`data:text/html`, `data:image/svg+xml` = critical; embedded raster = warn) |
| SEC006 | external `href`/`use`/`image` references and cross-file references |
| SEC007 | SMIL `<animate>`/`<set>`/… (animating `href` = critical, otherwise warn) |
| SEC008 | CSS `@import` and `url()` loads in `<style>` / `style=` |
| SEC009 | `DOCTYPE` / `ENTITY` declarations (XXE, entity expansion) |
| SEC010 | `<iframe>`, `<embed>`, `<object>`, `<form>`, `<link>`, `<meta refresh>`, `xml-stylesheet`, media elements |
| SEC011 | external DTD (`SYSTEM`/`PUBLIC`) |
| SEC012 | legacy scriptable CSS (`expression()`, `behavior:`, `-moz-binding`) |

### Quality axis

| Code | Check |
|---|---|
| QUA001 | missing or wrong `xmlns` on the root `<svg>` |
| QUA002 | missing or malformed `viewBox` |
| QUA003 | `NaN` / `Infinity` in attribute values (coordinates, transforms) |
| QUA004 | no drawing elements at all (renders blank) |
| QUA005 | empty/missing path `d`, or moveto-only path |
| QUA006 | every shape `fill:none` with no visible stroke / fully hidden (blank signs) |
| QUA007 | live `<text>` (font-dependent rendering) |
| QUA008 | embedded base64 raster image |
| QUA009 | bare unescaped `&` |
| QUA010 | unclosed / mismatched / stray tags (rough balance check) |
| QUA011 | prose or markdown code fences mixed into the file |
| QUA012 | empty file / no `<svg>` root |
| QUA013 | duplicate `id` |
| QUA015 | very large file (>1 MB warn, >5 MB high) |
| QUA016 | no `<title>` (accessibility / asset naming) |
| QUA017 | deprecated `xlink:href` |
| QUA019 | reference to a non-existent `#id` (broken gradient/filter/use) |
| QUA020 | root `width`/`height` zero or negative |

Checks are deliberately rough in places (tag balance, blank detection) and
say so in their messages. Comments and CDATA are masked out, so a commented
`<script>` does not fire — with two deliberate exceptions where masking
would hide live content: inside `<style>`, CDATA and `<!-- … -->` wrappers
are unwrapped before the CSS check (`@import`/`url()` in there still fire),
CSS escapes are decoded before checking (so `@\69mport` and `u\72l(…)`
report like the plain forms), and comment/PI scanning follows HTML
tokenization, so abruptly or
incorrectly closed comments (`<!-->`, `<!--->`, `<!-- --!>`) and bogus
comments (`<?x>`) end where a browser ends them instead of swallowing the
markup after them. Where XML and HTML parsers disagree, svgvet reports
conservatively rather than staying silent; that can mean a finding for
content a strict XML parser would treat as inert (e.g. CSS inside an HTML
comment in `<style>`). Findings per code are capped at 20 so a pathological
file cannot flood the report.

## Examples

- [`examples/good.svg`](examples/good.svg) — clean, exits `0`.
- [`examples/evil.svg`](examples/evil.svg) — script, handlers, XXE, external
  refs, SMIL href swap… exits `1`.
- [`examples/broken.svg`](examples/broken.svg) — chat output pasted into a
  file: fences, prose, `NaN`, empty path, bare `&`, unclosed `<g>`… exits `1`.

## Development

```console
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Related tools

Same author, same idea — small zero-dependency Rust tools that report
before something enters your repo or leaves your machine:

- [pipefit](https://github.com/xiaoyuzhou21/pipefit) — is your CLI agent-friendly? 16 checks, 100 points.
- [unpackvet](https://github.com/xiaoyuzhou21/unpackvet) — vet ZIP/TAR archives before extracting.
- [sendvet](https://github.com/xiaoyuzhou21/sendvet) — check what is hiding inside an Office file before you send it.
- [allowvet](https://github.com/xiaoyuzhou21/allowvet) — cross-agent allowlist audit for Claude Code / Codex / Cursor.
- [enclofit](https://github.com/xiaoyuzhou21/enclofit) — parametric electronics enclosure generator (JSON in, STL out).

MIT © Alejandro. See [SECURITY.md](SECURITY.md),
[CONTRIBUTING.md](CONTRIBUTING.md) and [CHANGELOG.md](CHANGELOG.md).

## MCP Registry

- MCP Registry name: `mcp-name: io.github.xiaoyuzhou21/svgvet`
- 作为 MCP 服务器运行 / Run as an MCP server (stdio): `svgvet mcp`
