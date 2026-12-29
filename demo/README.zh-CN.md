# svgvet 中文演示

场景：AI 刚给你生成了三个 SVG，你要在入库前审查。仓库 `examples/` 里
正好有三个样本：一个干净的、一个藏了攻击的、一个是聊天输出直接粘坏的。

界面语言：默认跟随系统 locale（`LC_ALL`/`LC_MESSAGES`/`LANG` 含 `zh` 即中文），
也可显式指定 `--lang zh` / `--lang en`。下面演示用中文界面（`--lang zh`）；
`--json` 的字段名与 message 保持英文，方便 agent/CI 稳定解析。

先构建：

```console
cargo build --release
alias svgvet=./target/release/svgvet
```

## 1. 干净的：放行

```console
$ svgvet check examples/good.svg --lang zh
examples/good.svg: 通过 — 无发现
svgvet: 1 个文件，0 项安全发现，0 项质量发现，fail-on=any -> 通过
$ echo $?
0
```

有 `xmlns`、有 `viewBox`、有 `<title>`、内部渐变引用完整、无脚本无外链。
退出码 `0`，可以入库。（注意：这只代表“未发现已知问题模式”，
svgvet 不是 sanitizer，不保证绝对安全。）

## 2. 藏了攻击的：拦截

```console
$ svgvet check examples/evil.svg --lang zh
examples/evil.svg: 16 项安全、1 项质量发现
  [安全/严重] SEC009 第 2 行：DOCTYPE 声明了 ENTITY（XML 解析器中的 XXE / 实体膨胀风险）
  [安全/严重] SEC003 第 3 行：<svg> 带事件处理属性 onload=（内联脚本）
  [安全/严重] SEC001 第 10 行：<script> 脚本元素：SVG 作为文档打开时会执行脚本
  [安全/严重] SEC003 第 11 行：<rect> 带事件处理属性 onclick=（内联脚本）
  [安全/严重] SEC004 第 12 行：<a> xlink:href 使用脚本 URI："javascript:alert(2)"
  [安全/严重] SEC002 第 16 行：<foreignObject> 在 SVG 内嵌入任意 HTML
  [安全/严重] SEC010 第 18 行：<iframe> 嵌入外部文档
  [安全/严重] SEC007 第 21 行：<set> 对 href 做 SMIL 动画（加载后可偷换链接目标，例如换成脚本 URI）
  [安全/高] SEC008 第 6 行：<style>元素 使用 @import（加载外部样式表）
  ...（外部 image/use 引用、CSS url() 外部链接等「高」若干）
svgvet: 1 个文件，16 项安全发现，1 项质量发现，fail-on=any -> 未通过
$ echo $?
1
```

读法：先看 critical——XXE 实体、onload、script、javascript: 链接、
foreignObject+iframe、SMIL 偷换 href，条条都是“打开即执行/加载”的路子。
这种文件**不要入库、不要内联进页面**。svgvet 只报不改；要清洗请用
DOMPurify 或 svg-hush，洗完再跑一遍 svgvet 复核，并人工确认结果。

## 3. 粘坏的：回喂模型改

```console
$ svgvet check examples/broken.svg --fail-on quality --lang zh
examples/broken.svg: 1 项安全、17 项质量发现
  [质量/高] QUA011 第 1 行：第一个标签前有散文；文件不是以 XML/SVG 开头
  [质量/高] QUA011 第 2 行：文件里混入 markdown 代码围栏（```）；这是聊天输出，不是干净的 .svg
  [质量/高] QUA002 第 3 行：viewBox "0 0 NaN -5" 格式错误（需要四个有限数字，宽/高 > 0）
  [质量/高] QUA003 第 3 行：<svg> viewBox 包含 NaN：非有限坐标，渲染器会丢弃或错放该图形
  [质量/高] QUA005 第 4 行：<path> 的 d 属性为空或缺失：什么都不画
  [质量/高] QUA009 第 7 行：裸 & 不是合法 XML；请转义为 &amp;
  [质量/高] QUA010 第 9 行：<g> 在 </svg> 之前未闭合
  ...（缺 xmlns、活 text、内嵌 base64 位图、断裂的 #id 引用等「警告」若干）
svgvet: 1 个文件，1 项安全发现，17 项质量发现，fail-on=quality -> 未通过
$ echo $?
1
```

这是典型的“模型把散文、代码围栏和 SVG 一起粘进文件”。处理方式不是
手工修，而是把 `--json` 报告回喂给生成模型逐条改，改完复跑，
直到退出码 `0`。

## 4. 给 agent / CI 用

```console
$ svgvet check examples/evil.svg --json | head -c 400
{"tool":"svgvet","version":"0.1.3","fail_on":"any","ok":false,"summary":{"files":1,"security":16,"quality":1,"critical":8,"errors":0},"files":[{"file":"examples/evil.svg",...

# 安全轴硬门禁（质量警告先放行，逐步清）：
svgvet check assets/*.svg --fail-on security

# stdin：
cat candidate.svg | svgvet check - --json

# MCP（工具 check_svg，接受 svg 文本或 path/paths）：
svgvet mcp
```

退出码约定：`0` 通过 · `1` 所选轴有发现（warn 也算）· `2` 用法/I/O 错误。
CI 里把 `svgvet check` 放在提交前一步，退出非 0 就拦下。
