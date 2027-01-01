// Auto-moved from mindmap/session/src/commands/equation_typeset.rs (mod tests)

use super::*;

/// 健壮提取：扫描所有 <text …>ch</text>，返回该字符第 n 个出现的 (x, y, font_size)。
fn glyph_at(svg: &str, ch: char, nth: usize) -> Option<(f64, f64, f64)> {
    let needle = format!(">{ch}</text>");
    let mut count = 0;
    let mut search = 0usize;
    while let Some(found) = svg[search..].find(&needle) {
        let end_pos = search + found;
        // 从这个文本节点向前找 <text 起点
        let tag_start = svg[..end_pos].rfind("<text ").expect("有 text 标签");
        let tag = &svg[tag_start..end_pos];
        let attr = |name: &str| -> Option<f64> {
            let key = format!("{name}=\"");
            let at = tag.find(&key)?;
            let rest = &tag[at + key.len()..];
            let fin = rest.find('"')?;
            rest[..fin].parse().ok()
        };
        if count == nth {
            return Some((attr("x")?, attr("y")?, attr("font-size")?));
        }
        count += 1;
        search = end_pos + 1;
    }
    None
}

#[test]
fn parses_and_typesets_simple_expression() {
    let (svg, w, h, _) = typeset_latex("x+1", 16.0).unwrap();
    assert!(svg.contains("<text"), "必须有真实字形");
    assert!(svg.contains("x"));
    assert!(svg.contains("+"));
    assert!(svg.contains("italic"), "变量 x 必须为数学斜体");
    assert!(w > 1.0 && h > 0.5);
}

#[test]
fn fraction_has_rule_and_centered_parts() {
    let (svg, _, _, _) = typeset_latex("\\frac{a}{b}", 16.0).unwrap();
    assert!(svg.contains("<rect"), "分数必须有真实横线");
    let (_, ya, _) = glyph_at(&svg, 'a', 0).expect("有字形 a");
    let (_, yb, _) = glyph_at(&svg, 'b', 0).expect("有字形 b");
    assert!(ya < yb, "分子必须在分母上方：ya={ya} yb={yb}");
}

#[test]
fn sqrt_has_overline_and_hook() {
    let (svg, _, _, _) = typeset_latex("\\sqrt{x}", 16.0).unwrap();
    assert!(svg.contains("<polyline"), "根号必须有斜钩");
    assert!(svg.contains("<rect"), "根号必须有横杠");
}

#[test]
fn scripts_are_smaller_and_offset() {
    let (svg, _, _, _) = typeset_latex("x^{2}", 16.0).unwrap();
    let (_, y2, fs2) = glyph_at(&svg, '2', 0).expect("有上标 2");
    assert!(fs2 < 16.0, "上标必须缩小字号，实际 {fs2}");
    let (_, yx, _) = glyph_at(&svg, 'x', 0).expect("有 x");
    assert!(y2 < yx, "上标必须高于基线");
}

#[test]
fn subscript_is_below_baseline() {
    let (svg, _, _, _) = typeset_latex("x_{i}", 16.0).unwrap();
    let (_, yi, _) = glyph_at(&svg, 'i', 0).expect("有下标 i");
    let (_, yx, _) = glyph_at(&svg, 'x', 0).expect("有 x");
    assert!(yi > yx, "下标必须低于基线");
}

#[test]
fn greek_and_functions_render() {
    let (svg, _, _, _) = typeset_latex("\\alpha+\\sin x", 16.0).unwrap();
    assert!(svg.contains("α"), "希腊字母必须输出");
    // 函数名以正体逐字形输出
    assert!(glyph_at(&svg, 's', 0).is_some(), "sin 的 s 必须输出");
    assert!(glyph_at(&svg, 'i', 0).is_some(), "sin 的 i 必须输出");
    assert!(glyph_at(&svg, 'n', 0).is_some(), "sin 的 n 必须输出");
}

#[test]
fn complex_expression_layout_is_sane() {
    // 二次公式：\frac{-\beta \pm \sqrt{\beta^{2}-4\alpha c}}{2\alpha}
    let src = "\\frac{-\\beta\\pm\\sqrt{\\beta^{2}-4\\alpha c}}{2\\alpha}";
    let (svg, w, h, _) = typeset_latex(src, 16.0).unwrap();
    assert!(svg.contains("<rect"), "必须有分数线和根号横杠");
    assert!(svg.contains("<polyline"), "必须有根号斜钩");
    assert!(svg.contains("±"), "必须有 ±");
    assert!(svg.contains("β"), "必须有 β");
    assert!(w > 4.0, "二次公式必须有一定宽度，实际 {w}");
    assert!(h > 1.5, "分数必须堆出高度，实际 {h}");
    // 分子上标 2 的 y 必须小于分母 2 的 y
    let (_, y_sup2, _) = glyph_at(&svg, '2', 0).expect("分子上标 2");
    let (_, y_den2, _) = glyph_at(&svg, '2', 1).expect("分母 2");
    assert!(y_sup2 < y_den2, "分子内容必须在分母之上");
}

#[test]
fn unsupported_command_reports_error() {
    let err = typeset_latex("\\begin{matrix}x\\end{matrix}", 16.0).unwrap_err();
    assert!(err.to_string().contains("不支持的命令"), "如实报错：{err}");
}

#[test]
fn unbalanced_braces_error() {
    assert!(typeset_latex("\\frac{1}{2", 16.0).is_err());
    assert!(typeset_latex("x^{2", 16.0).is_err());
}

#[test]
fn pathological_nesting_is_rejected() {
    // 60 层嵌套 \frac 必须明确报错而不是栈溢出/挂起
    let mut src = String::new();
    for _ in 0..60 {
        src.push_str("\\frac{");
    }
    src.push('x');
    for _ in 0..60 {
        src.push_str("}{1}");
    }
    let err = typeset_latex(&src, 16.0).unwrap_err();
    assert!(
        err.to_string().contains("嵌套"),
        "深度超限须如实报错：{err}"
    );
}

#[test]
fn deterministic_output() {
    let a = typeset_latex("\\frac{\\sqrt{x}}{2}", 16.0).unwrap().0;
    let b = typeset_latex("\\frac{\\sqrt{x}}{2}", 16.0).unwrap().0;
    assert_eq!(a, b, "同一公式必须输出同一 SVG");
}
