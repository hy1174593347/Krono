// krono_desktop 的 ui__viewport_2d 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/viewport_2d.rs (mod tests)

use super::*;

#[test]
fn world_screen_roundtrip_and_zoom_at_cursor_invariance() {
    let mut vp = Viewport2D::default();
    let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 600.0));
    let cursor = pos2(380.0, 240.0);
    let world_before = vp.screen_to_world(rect, cursor);
    vp.zoom_at(rect, cursor, 1.5, true);
    let world_after = vp.screen_to_world(rect, cursor);

    assert!((world_before.x - world_after.x).abs() < 0.01);
    assert!((world_before.y - world_after.y).abs() < 0.01);

    let back = vp.world_to_screen(rect, world_after);
    assert!((back.x - cursor.x).abs() < 0.01);
    assert!((back.y - cursor.y).abs() < 0.01);
}

#[test]
fn fit_bounds_centers_and_clamps_zoom() {
    let mut vp = Viewport2D::default();
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0));
    let bounds = Rect::from_min_max(pos2(-200.0, -100.0), pos2(600.0, 300.0));
    vp.fit_bounds(rect, bounds, 50.0, true);
    assert!((vp.pan.x - 200.0).abs() < 0.01);
    assert!((vp.pan.y - 100.0).abs() < 0.01);
    assert!(vp.zoom >= MIN_ZOOM && vp.zoom <= 1.35);
}
