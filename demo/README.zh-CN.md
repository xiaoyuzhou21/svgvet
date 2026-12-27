# svgvet 中文演示

场景：AI 刚给你生成了三个 SVG，你要在入库前审查。仓库 `examples/` 里
正好有三个样本：一个干净的、一个藏了攻击的、一个是聊天输出直接粘坏的。

先构建：

```console
cargo build --release
alias svgvet=./target/release/svgvet
```

## 1. 干净的：放行

```console
$ svgvet check examples/good.svg
examples/good.svg: ok — no findings
svgvet: 1 file(s), 0 security finding(s), 0 quality finding(s), fail-on=any -> PASS
$ echo $?
0
```

有 `xmlns`、有 `viewBox`、有 `<title>`、内部渐变引用完整、无脚本无外链。
退出码 `0`，可以入库。（注意：这只代表“未发现已知问题模式”，
svgvet 不是 sanitizer，不保证绝对安全。）

## 2. 藏了攻击的：拦截

```console
$ svgvet check examples/evil.svg
examples/evil.svg: 16 security, 1 quality finding(s)
  [security/critical] SEC009 line 2: DOCTYPE declares ENTITY (XXE / entity-expansion risk in XML parsers)
  [security/critical] SEC003 line 3: <svg> has event-handler attribute onload= (inline script)
  [security/critical] SEC001 line 10: <script> element: executes when the SVG is opened as a document
  [security/critical] SEC003 line 11: <rect> has event-handler attribute onclick= (inline script)
  [security/critical] SEC004 line 12: <a> xlink:href uses a script URI: "javascript:alert(2)"
  [security/critical] SEC002 line 16: <foreignObject> embeds arbitrary HTML inside the SVG
  [security/critical] SEC010 line 18: <iframe> embeds an external document
  [security/critical] SEC007 line 21: <set> animates href (SMIL can swap a link target after load, e.g. to a script URI)
  [security/high] SEC008 line 6: <style> element uses @import (external stylesheet load)
  ...（外部 image/use 引用、CSS url() 外链等 high 若干）
svgvet: 1 file(s), 16 security finding(s), 1 quality finding(s), fail-on=any -> FAIL
$ echo $?
1
```

读法：先看 critical——XXE 实体、onload、script、javascript: 链接、
foreignObject+iframe、SMIL 偷换 href，条条都是“打开即执行/加载”的路子。
这种文件**不要入库、不要内联进页面**。svgvet 只报不改；要清洗请用
DOMPurify 或 svg-hush，洗完再跑一遍 svgvet 复核，并人工确认结果。

## 3. 粘坏的：回喂模型改

```console
$ svgvet check examples/broken.svg --fail-on quality
examples/broken.svg: 1 security, 17 quality finding(s)
  [quality/high] QUA011 line 1: prose before the first tag; the file does not start with XML/SVG
  [quality/high] QUA011 line 2: markdown code fence (```) mixed into the file; this is chat output, not a clean .svg
  [quality/high] QUA002 line 3: viewBox "0 0 NaN -5" is malformed (want four finite numbers, width/height > 0)
  [quality/high] QUA003 line 3: <svg> viewBox contains NaN: non-finite coordinate, renderers drop or misplace the shape
  [quality/high] QUA005 line 4: <path> has an empty or missing d attribute: it draws nothing
  [quality/high] QUA009 line 7: bare & is not valid XML; escape it as &amp;
  [quality/high] QUA010 line 9: <g> is not closed before </svg>
  ...（缺 xmlns、活 text、内嵌 base64 位图、断裂的 #id 引用等 warn 若干）
svgvet: 1 file(s), 1 security finding(s), 17 quality finding(s), fail-on=quality -> FAIL
$ echo $?
1
```

这是典型的“模型把散文、代码围栏和 SVG 一起粘进文件”。处理方式不是
手工修，而是把 `--json` 报告回喂给生成模型逐条改，改完复跑，
直到退出码 `0`。

## 4. 给 agent / CI 用

```console
$ svgvet check examples/evil.svg --json | head -c 400
{"tool":"svgvet","version":"0.1.0","fail_on":"any","ok":false,"summary":{"files":1,"security":16,"quality":1,"critical":8,"errors":0},"files":[{"file":"examples/evil.svg",...

# 安全轴硬门禁（质量警告先放行，逐步清）：
svgvet check assets/*.svg --fail-on security

# stdin：
cat candidate.svg | svgvet check - --json

# MCP（工具 check_svg，接受 svg 文本或 path/paths）：
svgvet mcp
```

退出码约定：`0` 通过 · `1` 所选轴有发现（warn 也算）· `2` 用法/I/O 错误。
CI 里把 `svgvet check` 放在提交前一步，退出非 0 就拦下。
