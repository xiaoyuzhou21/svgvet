//! Interface language: `--lang zh|en` explicitly, otherwise the locale
//! (`LC_ALL` > `LC_MESSAGES` > `LANG`; a value containing `zh` means
//! Chinese, anything else English). JSON field names and JSON `message`
//! values stay English for stable machine consumption; the human report,
//! help and errors follow the selected language.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    /// Parse an explicit `--lang` value: `zh`, `zh-CN`, `zh_CN.UTF-8`, `en`, …
    pub fn parse(value: &str) -> Option<Lang> {
        let v = value.trim().to_ascii_lowercase();
        if v == "zh" || v.starts_with("zh-") || v.starts_with("zh_") {
            Some(Lang::Zh)
        } else if v == "en" || v.starts_with("en-") || v.starts_with("en_") {
            Some(Lang::En)
        } else {
            None
        }
    }

    /// Locale detection from the environment, POSIX precedence:
    /// the first non-empty of LC_ALL, LC_MESSAGES, LANG decides.
    pub fn from_env() -> Lang {
        let get = |k: &str| std::env::var(k).ok();
        Self::detect(
            get("LC_ALL").as_deref(),
            get("LC_MESSAGES").as_deref(),
            get("LANG").as_deref(),
        )
    }

    pub fn detect(lc_all: Option<&str>, lc_messages: Option<&str>, lang: Option<&str>) -> Lang {
        for v in [lc_all, lc_messages, lang].into_iter().flatten() {
            let v = v.trim();
            if !v.is_empty() {
                return if v.to_ascii_lowercase().contains("zh") {
                    Lang::Zh
                } else {
                    Lang::En
                };
            }
        }
        Lang::En
    }

    pub fn is_zh(self) -> bool {
        self == Lang::Zh
    }
}

fn tag_of(msg: &str) -> &str {
    match (msg.find('<'), msg.find('>')) {
        (Some(a), Some(b)) if b > a => &msg[a + 1..b],
        _ => "",
    }
}

fn before<'a>(msg: &'a str, pat: &str) -> &'a str {
    msg.split(pat).next().unwrap_or(msg)
}

fn after<'a>(msg: &'a str, pat: &str) -> &'a str {
    msg.split_once(pat).map(|(_, r)| r).unwrap_or("")
}

/// `<style> element` / `<rect> style attribute` → Chinese where-phrase.
fn where_zh(where_: &str) -> String {
    where_
        .replace(" element", "元素")
        .replace(" style attribute", " 的 style 属性")
}

/// Chinese rendering of a finding message. `code` selects the template;
/// dynamic parts (tag names, attribute values, sizes) are carried over
/// from the English message, which remains the JSON-stable original.
pub fn translate_zh(code: &str, msg: &str) -> String {
    let tag = tag_of(msg);
    match code {
        "SEC001" => "<script> 脚本元素：SVG 作为文档打开时会执行脚本".into(),
        "SEC002" => "<foreignObject> 在 SVG 内嵌入任意 HTML".into(),
        "SEC003" => {
            // <{local}> has event-handler attribute {attr}= (inline script)
            let attr = before(after(msg, "event-handler attribute "), "=");
            format!("<{tag}> 带事件处理属性 {attr}=（内联脚本）")
        }
        "SEC004" => {
            if let Some((prefix, shown)) = msg.split_once(" uses a script URI: ") {
                format!("{prefix} 使用脚本 URI：{shown}")
            } else {
                // {where} contains a javascript: URI
                format!(
                    "{} 包含 javascript: URI",
                    where_zh(before(msg, " contains"))
                )
            }
        }
        "SEC005" => {
            if let Some((prefix, rest)) = msg.split_once(" embeds a data:") {
                let media = before(rest, " ");
                if rest.contains("raster") {
                    format!("{prefix} 内嵌 data:{media} 位图（请核实载荷确实是该类型）")
                } else {
                    format!("{prefix} 内嵌 data:{media} 文档")
                }
            } else if let Some((prefix, rest)) = msg.split_once(" uses a data: URI (") {
                format!("{prefix} 使用 data: URI（{}）", before(rest, ")"))
            } else {
                msg.into()
            }
        }
        "SEC006" => {
            if let Some(shown) = msg.strip_prefix("<a> links to an external URL: ") {
                format!("<a> 链接到外部链接：{shown}")
            } else if let Some((prefix, shown)) =
                msg.split_once(" references an external resource: ")
            {
                format!(
                    "{prefix} 引用外部资源：{}（追踪 / 供应链 / 离线失效风险）",
                    before(shown, " (tracking")
                )
            } else if let Some((prefix, shown)) = msg.split_once(" references another file: ") {
                format!(
                    "{prefix} 引用另一个文件：{}（非自包含；在 SVG 实际使用处可能解析不到）",
                    before(shown, " (not self-contained")
                )
            } else {
                msg.into()
            }
        }
        "SEC007" => {
            if msg.contains("animates href") {
                format!("<{tag}> 对 href 做 SMIL 动画（加载后可偷换链接目标，例如换成脚本 URI）")
            } else if msg.contains("animates toward") {
                format!("<{tag}> SMIL 动画目标为脚本/data URI")
            } else {
                format!("<{tag}> SMIL 动画：各渲染器与清洗器行为不一致，请确认是有意为之")
            }
        }
        "SEC008" => {
            if msg.contains("uses @import") {
                format!(
                    "{} 使用 @import（加载外部样式表）",
                    where_zh(before(msg, " uses @import"))
                )
            } else if msg.contains("embeds a data: URI via CSS url()") {
                format!(
                    "{} 通过 CSS url() 内嵌 data: URI",
                    where_zh(before(msg, " embeds"))
                )
            } else if let Some((w, rest)) =
                msg.split_once(" loads an external resource via CSS url(")
            {
                format!(
                    "{} 通过 CSS url({}) 加载外部资源",
                    where_zh(w),
                    before(rest, ")")
                )
            } else {
                msg.into()
            }
        }
        "SEC009" => {
            if msg.contains("declares ENTITY") {
                "DOCTYPE 声明了 ENTITY（XML 解析器中的 XXE / 实体膨胀风险）".into()
            } else if msg.contains("outside a DOCTYPE") {
                "DOCTYPE 之外出现 ENTITY 声明".into()
            } else {
                "存在 DOCTYPE；普通 SVG 不需要它，且部分解析器处理它并不安全".into()
            }
        }
        "SEC010" => {
            if msg.contains("xml-stylesheet") {
                "xml-stylesheet 处理指令会加载外部样式表".into()
            } else if msg.contains("<iframe>") {
                "<iframe> 嵌入外部文档".into()
            } else if msg.contains("embedding/interactive") {
                format!("<{tag}> 是嵌入/交互元素，不应出现在静态 SVG 资源里")
            } else if msg.contains("<link>") {
                "<link> 加载外部资源（例如样式表）".into()
            } else if msg.contains("refresh") {
                "<meta http-equiv=\"refresh\"> 作为文档打开时会跳转".into()
            } else if msg.contains("<meta>") {
                "SVG 内出现 <meta> 元素".into()
            } else if msg.contains("media element") {
                format!("<{tag}> 是 SVG 内的媒体元素；外部媒体不会随资源一起走")
            } else {
                msg.into()
            }
        }
        "SEC011" => "DOCTYPE 引用外部 DTD（SYSTEM/PUBLIC）".into(),
        "SEC012" => format!(
            "{} 使用旧式可脚本化 CSS 构造（expression/behavior/-moz-binding）",
            where_zh(before(msg, " uses a legacy"))
        ),
        "QUA001" => {
            if msg.contains("missing xmlns") {
                "根 <svg> 缺少 xmlns=\"http://www.w3.org/2000/svg\"；独立使用（例如作 <img>）可能不渲染".into()
            } else {
                format!(
                    "根 <svg> 的 xmlns 是 {}，不是 SVG 命名空间",
                    after(msg, "xmlns is ").trim_end_matches(", not the SVG namespace")
                )
            }
        }
        "QUA002" => {
            if msg.contains("has no viewBox") {
                "根 <svg> 没有 viewBox：缩放到其他尺寸时不干净".into()
            } else {
                format!(
                    "viewBox {} 格式错误（需要四个有限数字，宽/高 > 0）",
                    before(after(msg, "viewBox "), " is malformed")
                )
            }
        }
        "QUA003" => {
            // <{local}> {attr} contains {token}: non-finite coordinate, …
            let rest = after(msg, "> ");
            let attr = before(rest, " contains ");
            let token = before(after(rest, " contains "), ":");
            format!("<{tag}> {attr} 包含 {token}：非有限坐标，渲染器会丢弃或错放该图形")
        }
        "QUA004" => "没有绘图元素（path/rect/circle/…/text/image/use）：SVG 渲染为空白".into(),
        "QUA005" => {
            if msg.contains("empty or missing d") {
                "<path> 的 d 属性为空或缺失：什么都不画".into()
            } else {
                "<path> 的 d 只有 moveto 命令：画不出可见内容".into()
            }
        }
        "QUA006" => {
            "所有图形都是 fill:none 且无可见描边（或完全透明/隐藏）：SVG 很可能渲染为空白".into()
        }
        "QUA007" => "活 <text>：渲染取决于使用处可用的字体；外观必须固定时请将其轮廓化".into(),
        "QUA008" => {
            let size = before(after(msg, "base64 raster image ("), " of attribute");
            format!("<{tag}> 内嵌 base64 位图（属性约 {size}）；这份 SVG 是位图的外壳，不是矢量图")
        }
        "QUA009" => "裸 & 不是合法 XML；请转义为 &amp;".into(),
        "QUA010" => {
            if msg.contains("unterminated") {
                "注释、CDATA 段或处理指令未终止".into()
            } else if msg.contains("is not closed before") {
                let closing = after(msg, "before ");
                format!("<{tag}> 在 {closing} 之前未闭合")
            } else if msg.contains("stray closing tag") {
                format!("多余的闭合标签 </{tag}>，没有对应的开标签")
            } else if msg.contains("is never closed") {
                format!("<{tag}> 从未闭合")
            } else {
                msg.into()
            }
        }
        "QUA011" => {
            if msg.contains("code fence") {
                "文件里混入 markdown 代码围栏（```）；这是聊天输出，不是干净的 .svg".into()
            } else if msg.contains("prose before") {
                "第一个标签前有散文；文件不是以 XML/SVG 开头".into()
            } else {
                "</svg> 之后还有内容（散文或第二份文档）".into()
            }
        }
        "QUA012" => {
            if msg.contains("empty") {
                "文件为空".into()
            } else {
                "找不到 <svg> 根元素".into()
            }
        }
        "QUA013" => {
            // duplicate id {value:?} (first defined on line {first}); …
            let id = before(after(msg, "duplicate id "), " (first defined");
            let line = before(after(msg, "first defined on line "), ")");
            format!("id {id} 重复（首次定义在第 {line} 行）；url(#…) 引用会变得不明确")
        }
        "QUA015" => {
            let kb = before(after(msg, "file is "), " KB");
            if msg.contains("usually embeds") {
                format!("文件有 {kb} KB；这么大的 AI 生成 SVG 通常内嵌了位图数据或失控的路径数据")
            } else {
                format!("文件有 {kb} KB；请检查内嵌位图 / 膨胀的路径数据")
            }
        }
        "QUA016" => "没有 <title>：屏幕阅读器和素材库拿不到这份 SVG 的名字".into(),
        "QUA017" => format!("<{tag}> 使用已弃用的 xlink:href；SVG2 形式是普通 href"),
        "QUA019" => {
            let id = before(after(msg, "reference to #"), " has no matching");
            format!("引用 #{id} 在文件里没有对应的 id（渐变/滤镜/use 已断裂）")
        }
        "QUA020" => {
            // root <svg> {dim}={v:?} is zero/negative: …
            let dim_val = before(after(msg, "root <svg> "), " is zero/negative");
            format!("根 <svg> {dim_val} 为零/负数：该资源渲染尺寸为零")
        }
        _ => msg.into(),
    }
}
