// mm_style 的 inline_math 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/style/src/inline_math.rs (mod tests)

use super::render;

#[test]
fn simple_formulas_become_text_and_prices_stay() {
    let shown = |s: &str| render(s).unwrap_or_else(|| format!("原样：{s}"));
    assert_eq!(shown("$x_1^2 + y^{2}$ 等于"), "x₁²+y² 等于");
    assert_eq!(shown(r"能量 $E=mc^2$"), "能量 E=mc²");
    assert_eq!(shown(r"$\frac{a+b}{2}$"), "(a+b)/2");
    assert_eq!(shown(r"$\frac12$"), "1/2");
    assert_eq!(shown(r"$\sqrt{x}\le\pi$"), "√x≤π");
    assert_eq!(shown(r"$e^{-\alpha t}$"), "e^(−αt)");
    assert_eq!(shown(r"$90^\circ$"), "90°");
    assert_eq!(shown(r"$\text{速度 v}=1$"), "速度 v=1");
    for same in [
        "涨到 $5 又跌回 $3 了",
        "$",
        r"$\unknown{x}$",
        "$a}{b$",
        "$$",
        "没有",
    ] {
        assert_eq!(render(same), None, "{same}");
    }
}
