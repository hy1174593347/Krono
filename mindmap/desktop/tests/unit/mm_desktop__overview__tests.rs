// mm_desktop 的 overview 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/overview.rs (mod tests)

use super::*;
#[test]
fn overview_drag_distance() {
    let mut view = View {
        zoom: 2.0,
        pan: egui::vec2(100.0, 50.0),
        ..Default::default()
    };
    let initial_pan = view.pan;
    let initial_zoom = view.zoom;

    let delta = egui::vec2(10.0, 5.0);
    let scale = 0.25_f32;

    // 第一帧拖拽
    Overview::drag_pan(&mut view, delta, scale);
    let pan_after_first = view.pan;
    let expected_first = egui::vec2(20.0, 10.0);
    assert!((pan_after_first - expected_first).length() < 1e-4);
    assert!((view.zoom - initial_zoom).abs() < 1e-6);

    // 第二帧拖拽
    Overview::drag_pan(&mut view, delta, scale);
    let pan_after_second = view.pan;
    let expected_second = egui::vec2(-60.0, -30.0);
    assert!((pan_after_second - expected_second).length() < 1e-4);
    assert!((view.zoom - initial_zoom).abs() < 1e-6);

    // 多帧量化距离：总位移等于单帧位移的倍数
    let total_delta = pan_after_second - initial_pan;
    let single_delta = pan_after_first - initial_pan;
    assert!((total_delta - single_delta * 2.0).length() < 1e-4);
}

#[test]
fn overview_projects_viewport_and_inverts_points() -> Result<(), &'static str> {
    let area = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let bounds = LayoutRect {
        x: -1000.0,
        y: -600.0,
        w: 2000.0,
        h: 1200.0,
    };
    let view = View {
        pan: Vec2::new(100.0, 50.0),
        zoom: 2.0,
        fit_requested: false,
    };
    let ov = Overview::new(area, bounds, view).ok_or("没有小地图")?;
    // 188 / 2000 为缩略比例，视口在世界坐标中宽400、高300。
    assert!((ov.viewport.size() - egui::vec2(37.6, 28.2)).length() < 0.001);
    assert!((ov.viewport.center() - ov.frame.center() + egui::vec2(4.7, 2.35)).length() < 0.001);
    assert!(ov.frame.contains_rect(ov.viewport));
    let world = egui::pos2(250.0, 300.0);
    let mapped = ov.world_to_overview(world);
    let back = ov.overview_to_world(mapped);
    assert!((back - world).length() < 0.01);
    let far = View {
        pan: Vec2::splat(5000.0),
        ..view
    };
    let ov = Overview::new(area, bounds, far).ok_or("远离布局")?;
    assert!(ov.frame.contains_rect(ov.viewport));
    assert!(ov.frame.contains_rect(ov.world_to_overview_rect(bounds)));
    Ok(())
}
