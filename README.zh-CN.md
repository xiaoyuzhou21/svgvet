# svgvet

> 🧭 **统一入口**：这个小工具现在收在 [guardvet 守验](https://github.com/xiaoyuzhou21/guardvet) 一个入口里
> （一个二进制 + 一个 MCP 服务器 + 一个路由 Skill，全部工具清单与安装方法都在里面）。
> 本仓保留、照常可用，维护降频为周巡检，修 bug 和真实反馈照样欢迎。
> 主线在 [pipefit](https://github.com/xiaoyuzhou21/pipefit)，主推 [unpackvet](https://github.com/xiaoyuzhou21/unpackvet)。

**AI 生成的 SVG 入库前，先过双轴审查：安全轴 + 质量轴。只报不改，绝不重写你的文件。**

**🌐 语言 / Language：[中文说明](README.zh-CN.md) · [English](README.md) · [中文演示](demo/README.zh-CN.md) · [拖放演示页 demo/index.html](demo/index.html)** · CLI 中文界面：`svgvet --lang zh --help`（默认跟随 locale）

大模型（或者网上随便哪个人）递给你一个 `.svg`。里面可能藏着 `<script>`、
`onload=` 事件、`<image href>` 加载的追踪像素、XXE 味道的 `<!ENTITY …>`；
也可能只是单纯地坏了：散文和 markdown 代码围栏粘在标记周围、坐标里有
`NaN`、没有 `viewBox`、空 `<path>`、一张 base64 PNG 披着 SVG 的皮。
svgvet 一次检查两条轴，把发现逐条报出来：带行号、稳定代码、JSON 输出和
AI agent（或 CI）能直接据以行动的退出码。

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

## 桌面 App（不用命令行，直接安装）

把 SVG 文件拖进窗口，安全轴（脚本/事件/外链/SMIL…）+ 质量轴（viewBox/空路径/内嵌位图…）双查，中文报告带行号。只报不改、不上传。

**[⬇️ 下载桌面 App（v0.1.3，与命令行版同页）](https://github.com/xiaoyuzhou21/svgvet/releases/tag/v0.1.3)**：macOS `.dmg` / Windows `setup.exe` / Linux `.deb`（另有免安装 AppImage），双击安装即可，不用解压 tar.gz。未签名（没买证书）：macOS 首次右键点 App → 打开；Windows 点「更多信息 → 仍要运行」。Intel Mac 暂未覆盖。说明见 [app/README.md](app/README.md)。

## 安装（一键 / 让 AI 装 / 手动）

macOS / Linux 一行搞定（自动识别系统、校验 SHA256、装到 `~/.local/bin`，不用 sudo）：

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/svgvet/main/install.sh | sh
```

Windows PowerShell：

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/svgvet/main/install.ps1 | iex
```

> 不放心 `curl | sh` 很正常：脚本很短，先打开 [install.sh](install.sh) 看完再跑，或者到 [Releases](https://github.com/xiaoyuzhou21/svgvet/releases) 手动下载对应系统的包并核对 `SHA256SUMS.txt`。装好后运行 `svgvet --version` 验证。

**让 AI 帮你装**——把这一句话复制给你的 AI agent：

> 请帮我安装 svgvet：从 https://github.com/xiaoyuzhou21/svgvet 的最新 Release 下载适合我系统的版本，校验 SHA256，装到 PATH 并运行 `svgvet --version` 验证，装好告诉我怎么用（一句话：SVG 进仓库前体检：`svgvet <文件.svg>`）。

有 Rust 工具链也可以从 [crates.io](https://crates.io/crates/svgvet) 装：`cargo install svgvet`

## ⚠️ svgvet 不是 sanitizer（清洗器）

svgvet **只报告**。它不修改、不清洗、不“修复”任何文件；一份干净的报告
**不保证这个 SVG 安全**——它是一个粗检扫描器，不是解析器级别的安全边界，
新型混淆手法有可能绕过任何扫描器。真正清洗 SVG 请用
[DOMPurify](https://github.com/cure53/DOMPurify) 或
[svg-hush](https://github.com/cloudflare/svg-hush) 这类成熟 sanitizer，
清洗完再跑一遍 svgvet 当第二意见。不受信任的 SVG 要当不受信任的代码对待：
对外提供时配严格的 `Content-Security-Policy` / `Content-Disposition`，
未经清洗绝不要内联进页面。

## 安装

零依赖，单个小体积 Rust 二进制（约 420 KiB）。可从
[Releases](https://github.com/xiaoyuzhou21/svgvet/releases) 下载
Linux / macOS / Windows 预编译包（用 `SHA256SUMS.txt` 校验），或从源码构建：

```console
cargo build --release
./target/release/svgvet --help
```

## 用法

```console
svgvet check <file...> [--json] [--fail-on security|quality|any]
svgvet mcp                 # MCP stdio 服务（工具：check_svg）
svgvet --help | --version
```

- `check` 可一次查多个文件；`-` 表示读 stdin。
- `--json` 输出机器可读报告（`files[]` 含每文件 `findings[]`，另有
  `summary` 与 `errors[]`）。
- `--fail-on` 选择哪条轴触发失败（默认 `any`）。该轴上任何发现——包括
  `warn`——都以退出码 `1` 结束。质量警告还没清完时，可用
  `--fail-on security` 先把安全轴设为硬门禁。
- 退出码：`0` 通过 · `1` 所选轴有发现 · `2` 用法或 I/O 错误。

### 给 AI agent 用

- **CLI**：跑 `svgvet check candidate.svg --json`，按退出码分支，把发现
  回喂给生成这个 SVG 的模型去改。
- **MCP**：`svgvet mcp` 以 stdio 提供 MCP 服务，只有一个工具 `check_svg`，
  接受 `svg`（内联文本）、`path` 或 `paths`，可选 `fail_on`，返回同一份
  JSON 报告作为 structured content。
- **Skill**：见 [`skills/svgvet/SKILL.md`](skills/svgvet/SKILL.md)，
  描述了 agent 入库审查的工作流。

```json
{ "mcpServers": { "svgvet": { "command": "svgvet", "args": ["mcp"] } } }
```

## 查什么

分级 `critical` > `high` > `warn`。代码稳定（`SEC…` 安全、`QUA…` 质量），
agent 和 CI 可以按代码做白名单或升级处理。

### 安全轴

| 代码 | 检查 |
|---|---|
| SEC001 | `<script>` 元素 |
| SEC002 | `<foreignObject>`（内嵌 HTML） |
| SEC003 | `on*` 事件处理属性（`onload`、`onclick` 等） |
| SEC004 | `javascript:` / `vbscript:` URI（含实体/空白混淆） |
| SEC005 | `data:` href（`data:text/html`、`data:image/svg+xml` 为 critical；内嵌位图为 warn） |
| SEC006 | 外部 `href`/`use`/`image` 引用与跨文件引用 |
| SEC007 | SMIL `<animate>`/`<set>` 等（动画改 `href` 为 critical，其余 warn） |
| SEC008 | `<style>` / `style=` 里的 CSS `@import` 与 `url()` 加载 |
| SEC009 | `DOCTYPE` / `ENTITY` 声明（XXE、实体展开） |
| SEC010 | `<iframe>`、`<embed>`、`<object>`、`<form>`、`<link>`、`<meta refresh>`、`xml-stylesheet`、媒体元素 |
| SEC011 | 外部 DTD（`SYSTEM`/`PUBLIC`） |
| SEC012 | 老式可脚本化 CSS（`expression()`、`behavior:`、`-moz-binding`） |

### 质量轴

| 代码 | 检查 |
|---|---|
| QUA001 | 根 `<svg>` 缺 `xmlns` 或命名空间不对 |
| QUA002 | `viewBox` 缺失或畸形 |
| QUA003 | 属性值里有 `NaN` / `Infinity`（坐标、变换） |
| QUA004 | 完全没有绘制元素（渲染为空白） |
| QUA005 | path 的 `d` 为空/缺失，或只有 moveto |
| QUA006 | 所有形状 `fill:none` 且无可见描边 / 全部隐藏（空白迹象） |
| QUA007 | 活 `<text>`（渲染依赖字体） |
| QUA008 | 内嵌 base64 位图 |
| QUA009 | 裸 `&` 未转义 |
| QUA010 | 标签未闭合/错配/多余闭合（粗检） |
| QUA011 | 散文或 markdown 代码围栏混入文件 |
| QUA012 | 空文件 / 没有 `<svg>` 根元素 |
| QUA013 | `id` 重复 |
| QUA015 | 文件过大（>1 MB warn，>5 MB high） |
| QUA016 | 没有 `<title>`（无障碍 / 素材命名） |
| QUA017 | 已弃用的 `xlink:href` |
| QUA019 | 引用不存在的 `#id`（渐变/滤镜/use 断裂） |
| QUA020 | 根 `width`/`height` 为零或负数 |

部分检查刻意是粗检（标签配平、空白判定），消息里会明说。注释和 CDATA
会被屏蔽，注释里的 `<script>` 不会误报——但有两个刻意的例外，因为屏蔽
会藏住活内容：`<style>` 内部的 CDATA 和 `<!-- … -->` 包裹会在 CSS 检查前
解包（里面的 `@import`/`url()` 照样报）；CSS 检查前先解转义，
`@\69mport`、`u\72l(…)` 这类转义写法和普通写法一样报；注释与处理指令的扫描遵循 HTML
分词规则，提前闭合或错误闭合的注释（`<!-->`、`<!--->`、`<!-- --!>`）与
伪注释（`<?x>`）在浏览器结束它们的位置结束，不会吞掉后面的标记。XML 与
HTML 解析器意见不一致时，svgvet 宁可保守报告也不沉默；这意味着严格 XML
解析器视为惰性的内容也可能被报（例如 `<style>` 里 HTML 注释中的 CSS）。
每个代码最多报 20 条，病态文件也刷不了屏。

## 示例

- [`examples/good.svg`](examples/good.svg) —— 干净，退出码 `0`。
- [`examples/evil.svg`](examples/evil.svg) —— 脚本、事件、XXE、外部引用、
  SMIL 改 href……退出码 `1`。
- [`examples/broken.svg`](examples/broken.svg) —— 聊天输出直接粘成文件：
  围栏、散文、`NaN`、空 path、裸 `&`、未闭合 `<g>`……退出码 `1`。

## 开发

```console
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## 相关工具

同一作者、同一思路——小体积零依赖 Rust 工具，在东西进仓库或离开你的
机器之前先体检报告：

- [pipefit](https://github.com/xiaoyuzhou21/pipefit) —— 你的 CLI 对 Agent 友好吗？16 项检查 100 分。
- [unpackvet](https://github.com/xiaoyuzhou21/unpackvet) —— 解压前先体检 ZIP/TAR。
- [sendvet](https://github.com/xiaoyuzhou21/sendvet) —— 发送 Office 文件前先查里面藏着什么。
- [allowvet](https://github.com/xiaoyuzhou21/allowvet) —— 跨 agent 放行规则审计（Claude Code / Codex / Cursor）。
- [enclofit](https://github.com/xiaoyuzhou21/enclofit) —— 参数化电子外壳生成器（JSON 进，STL 出）。

MIT © Alejandro。见 [SECURITY.md](SECURITY.md)、
[CONTRIBUTING.md](CONTRIBUTING.md)、[CHANGELOG.md](CHANGELOG.md)。
