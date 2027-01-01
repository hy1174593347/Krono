// Auto-moved from mindmap/import/src/inline.rs (mod tests)

use super::*;

/// 写成「文字{样式}」，没有样式的只写文字。
fn show(text: &str) -> String {
    let one = |s: &Span| {
        let flags = [
            (s.bold, "粗"),
            (s.italic, "斜"),
            (s.strike, "删"),
            (s.code, "码"),
            (s.mark, "亮"),
        ];
        let mut style: String = flags.iter().filter(|f| f.0).map(|f| f.1).collect();
        if let Some(url) = &s.link {
            style.push_str(url);
        }
        match style.as_str() {
            "" => s.text.clone(),
            style => format!("{}{{{style}}}", s.text),
        }
    };
    parse(text).iter().map(one).collect()
}

#[test]
fn inline_marks_become_styles_and_unpaired_ones_stay_text() {
    for (text, want) in [
        ("普通", "普通"),
        ("**粗**和*斜*", "粗{粗}和斜{斜}"),
        ("***都有***", "都有{粗斜}"),
        ("**外 *内* 外**", "外 {粗}内{粗斜} 外{粗}"),
        ("__粗__ _斜_ file_name_x", "粗{粗} 斜{斜} file_name_x"),
        ("~~删~~ ==亮== a==b c~d", "删{删} 亮{亮} a==b c~d"),
        ("`a*b*` 与 ``x`y``", "a*b*{码} 与 x`y{码}"),
        ("3 * 4 * 5 和 **没关", "3 * 4 * 5 和 **没关"),
        (r"\*不是\* \# C:\Users", r"*不是* # C:\Users"),
        (
            "[看**这里**](https://e.com/a_(b) \"说明\")!",
            "看{https://e.com/a_(b)}这里{粗https://e.com/a_(b)}!",
        ),
        (
            "![图](a.png) <https://e.com> <b>",
            "图{a.png} https://e.com{https://e.com} <b>",
        ),
        ("[没有网址] [x](没关", "[没有网址] [x](没关"),
        ("", ""),
    ] {
        assert_eq!(show(text), want, "{text}");
    }
}

/// 恶意长行不能让解析变慢：时间只随长度线性增长。
#[test]
fn hostile_lines_finish_quickly() {
    let started = std::time::Instant::now();
    for unit in ["*a ", "[", "`a``", "[](", "**", "_a", "<", "![["] {
        let line = unit.repeat(200_000 / unit.len());
        let spans = parse(&line);
        assert!(!spans.is_empty());
    }
    let took = started.elapsed();
    assert!(took.as_secs() < 60, "{took:?}");
}
