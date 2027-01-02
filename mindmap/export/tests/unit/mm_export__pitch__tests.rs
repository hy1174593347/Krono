// mm_export 的 pitch 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/export/src/pitch.rs (mod tests)

use super::fit_svg;

#[test]
fn the_map_fills_its_card_whatever_its_size() {
    let fit = |w: u32, h: u32| {
        let map = format!("<svg width=\"1\" viewBox=\"0 0 {w} {h}\" font-family=\"a\"><g/></svg>");
        fit_svg(&map, (720.0, 130.0), (500.0, 480.0)).unwrap()
    };
    assert_eq!(
        fit(5000, 1000),
        "<svg x=\"720.0\" y=\"320.0\" width=\"500.0\" height=\"100.0\" \
             viewBox=\"0 0 5000 1000\" font-family=\"a\"><g/></svg>"
    );
    assert!(fit(100, 80).starts_with("<svg x=\"920.0\" y=\"330.0\" width=\"100.0\""));
    assert!(fit_svg("不是图", (0.0, 0.0), (1.0, 1.0)).is_none());
}
