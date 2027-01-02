// krono_desktop 的 ui__canvas__geometry 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/canvas/geometry.rs (mod tests)

use super::*;
use eframe::egui::{vec2, Rect};

fn node(x: f32, y: f32, w: f32, h: f32) -> CanvasNode {
    CanvasNode {
        x,
        y,
        width: w,
        height: h,
        ..Default::default()
    }
}

#[test]
fn lod_keeps_multi_line_body_until_min_readable_then_uses_compact_floor() {
    match text_lod(1.0) {
        TextLod::Full { px } => assert!((px - 15.0).abs() < 0.01),
        other => panic!("expected full body at 1.0, got {other:?}"),
    }
    match text_lod(1.35) {
        TextLod::Full { px } => assert!((px - 20.25).abs() < 0.01),
        other => panic!("expected scaled full body at 1.35, got {other:?}"),
    }
    match text_lod(2.0) {
        TextLod::Full { px } => assert!((px - 24.0).abs() < 0.01),
        other => panic!("expected clamped 24px at 2.0, got {other:?}"),
    }
    match text_lod(0.57) {
        TextLod::Full { px } => assert!(px >= 8.5),
        other => panic!("expected full body at 0.57, got {other:?}"),
    }
    match text_lod(0.50) {
        TextLod::Compact { px } => assert!((11.5..=12.5).contains(&px)),
        other => panic!("expected compact LOD when scaled < 8.5px, got {other:?}"),
    }
    match text_lod(0.49) {
        TextLod::Compact { px } => assert!((11.5..=12.5).contains(&px)),
        other => panic!("expected compact LOD at 0.49, got {other:?}"),
    }
    match text_lod(0.1) {
        TextLod::Compact { px } => assert!((11.5..=12.5).contains(&px)),
        other => panic!("expected compact floor at 0.1, got {other:?}"),
    }
}

#[test]
fn plus_target_rect_places_cards_on_each_side_with_gap() {
    let src = Rect::from_min_size(pos2(100.0, 100.0), vec2(240.0, 120.0));
    let size = vec2(240.0, 120.0);
    let gap = 44.0;

    let top = plus_target_rect(src, CanvasSide::Top, gap, size);
    assert!((top.center().x - src.center().x).abs() < 0.01);
    assert!((src.top() - top.bottom() - gap).abs() < 0.01);
    assert!(!top.intersects(src));

    let bottom = plus_target_rect(src, CanvasSide::Bottom, gap, size);
    assert!((bottom.top() - src.bottom() - gap).abs() < 0.01);
    assert!((bottom.center().x - src.center().x).abs() < 0.01);

    let left = plus_target_rect(src, CanvasSide::Left, gap, size);
    assert!((src.left() - left.right() - gap).abs() < 0.01);
    assert!((left.center().y - src.center().y).abs() < 0.01);

    let right = plus_target_rect(src, CanvasSide::Right, gap, size);
    assert!((right.left() - src.right() - gap).abs() < 0.01);
    assert!((right.center().y - src.center().y).abs() < 0.01);
    assert!(!right.intersects(src));
}

#[test]
fn orthogonal_edge_path_is_axis_aligned_and_hits_ports() {
    let from = pos2(240.0, 160.0);
    let to = pos2(600.0, 420.0);
    for (fs, ts) in [
        (CanvasSide::Right, CanvasSide::Left),
        (CanvasSide::Bottom, CanvasSide::Top),
        (CanvasSide::Right, CanvasSide::Top),
        (CanvasSide::Left, CanvasSide::Bottom),
    ] {
        let pts = edge_points_screen(from, fs, to, ts, CanvasEdgeStyle::Orthogonal, 1.0);
        assert!(
            pts.len() >= 4,
            "expected routed polyline for {fs:?}->{ts:?}"
        );
        assert_eq!(pts.first().copied(), Some(from));
        assert_eq!(pts.last().copied(), Some(to));
        for w in pts.windows(2) {
            let d = w[1] - w[0];
            assert!(
                d.x.abs() < 0.01 || d.y.abs() < 0.01,
                "segment {:?}->{:?} is not orthogonal",
                w[0],
                w[1]
            );
        }
    }
}

#[test]
fn orthogonal_stub_shrinks_with_zoom() {
    let from = pos2(0.0, 0.0);
    let to = pos2(400.0, 0.0);
    let far = edge_points_screen(
        from,
        CanvasSide::Right,
        to,
        CanvasSide::Left,
        CanvasEdgeStyle::Orthogonal,
        1.0,
    );
    let near = edge_points_screen(
        from,
        CanvasSide::Right,
        to,
        CanvasSide::Left,
        CanvasEdgeStyle::Orthogonal,
        0.25,
    );
    assert!(near[1].x - from.x < far[1].x - from.x);
    assert!(near[1].x - from.x >= 8.0 - 0.01);
}

#[test]
fn straight_edge_is_a_single_segment() {
    let pts = edge_points_screen(
        pos2(0.0, 0.0),
        CanvasSide::Right,
        pos2(100.0, 50.0),
        CanvasSide::Left,
        CanvasEdgeStyle::Straight,
        1.0,
    );
    assert_eq!(pts, vec![pos2(0.0, 0.0), pos2(100.0, 50.0)]);
}

#[test]
fn best_sides_prefers_dominant_axis() {
    let a = node(0.0, 0.0, 200.0, 100.0);
    let b = node(400.0, 60.0, 200.0, 100.0);
    assert_eq!(
        choose_best_sides(&a, &b),
        (CanvasSide::Right, CanvasSide::Left)
    );
    let c = node(40.0, 400.0, 200.0, 100.0);
    assert_eq!(
        choose_best_sides(&a, &c),
        (CanvasSide::Bottom, CanvasSide::Top)
    );
}

#[test]
fn parse_hex_color_rejects_non_ascii_without_panic() {
    assert_eq!(parse_hex_color("#€€"), None);
    assert_eq!(
        parse_hex_color("#ff8800"),
        Some(Color32::from_rgb(255, 136, 0))
    );
}
