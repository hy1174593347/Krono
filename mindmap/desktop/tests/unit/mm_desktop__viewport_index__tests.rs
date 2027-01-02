// mm_desktop 的 viewport_index 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/desktop/src/viewport_index.rs (mod tests)

use super::*;
#[test]
fn partial_blocks_keep_paint_and_reverse_hit_order() {
    let a = Rect::from_two_pos(pos2(2., 3.), pos2(4., 5.));
    let b = a.translate(eframe::egui::vec2(100., 0.));
    let bounds = [a, b, a];
    let ids: Vec<_> = candidates(&bounds, a, 130).collect();
    assert_eq!(ids.len(), 66);
    assert_eq!(ids[64], 128);
    assert_eq!(candidates(&bounds, a, 130).next_back(), Some(129));
}
#[test]
fn includes_bezier_control_points_outside_endpoint_box() {
    let c = Connector::Curve([(1., 2.), (0., 50.), (-100., 80.), (5., 3.)]);
    assert!(extent(&c).contains(pos2(-40., 55.)));
}
