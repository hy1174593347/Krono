// krono_desktop 的 ui__board_dnd 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/board_dnd.rs (mod tests)

use super::*;
use eframe::egui::{pos2, vec2};

#[test]
fn hysteresis_prevents_slot_jitter_around_card_midpoint() {
    let cards = vec![
        ("c1".into(), 100.0, 80.0), // midpoint = 140.0
        ("c2".into(), 190.0, 80.0), // midpoint = 230.0
    ];
    // Without prev_index: below 140 -> slot 0, above 140 -> slot 1
    assert_eq!(compute_target_index(138.0, &cards, None, HYSTERESIS_PX), 0);
    assert_eq!(compute_target_index(142.0, &cards, None, HYSTERESIS_PX), 1);

    // With prev_index = 1: moving slightly above 140 (to 135) stays at 1 until < 132 (140 - 8)
    assert_eq!(
        compute_target_index(135.0, &cards, Some(1), HYSTERESIS_PX),
        1
    );
    assert_eq!(
        compute_target_index(131.0, &cards, Some(1), HYSTERESIS_PX),
        0
    );

    // With prev_index = 0: moving slightly below 140 (to 145) stays at 0 until >= 148 (140 + 8)
    assert_eq!(
        compute_target_index(145.0, &cards, Some(0), HYSTERESIS_PX),
        0
    );
    assert_eq!(
        compute_target_index(149.0, &cards, Some(0), HYSTERESIS_PX),
        1
    );
}

#[test]
fn edge_autoscroll_scales_with_dt_and_proximity() {
    assert_eq!(edge_autoscroll_delta(200.0, 0.0, 400.0, 0.016), None);
    let d_near = edge_autoscroll_delta(10.0, 0.0, 400.0, 0.016).unwrap();
    let d_far = edge_autoscroll_delta(38.0, 0.0, 400.0, 0.016).unwrap();
    assert!(d_near < 0.0 && d_far < 0.0);
    assert!(d_near.abs() > d_far.abs());

    let d_bottom = edge_autoscroll_delta(392.0, 0.0, 400.0, 0.016).unwrap();
    assert!(d_bottom > 0.0);
}

#[test]
fn pending_requires_threshold_and_cancel_returns_no_drop() {
    let ctx = egui::Context::default();
    let mut dnd = BoardDndState::default();
    let rect = Rect::from_min_size(pos2(20.0, 40.0), vec2(240.0, 80.0));
    dnd.try_begin_pending("card_1", "todo", 0, rect, pos2(50.0, 60.0));

    // Move < 6px -> stays Pending
    let ev = dnd.advance_step(
        &ctx,
        false,
        0.016,
        Some(pos2(53.0, 62.0)),
        true,
        false,
        false,
        false,
    );
    assert!(ev.is_none());
    assert!(matches!(dnd.phase, DndPhase::Pending { .. }));

    // Move >= 6px -> transitions to Dragging
    let ev = dnd.advance_step(
        &ctx,
        false,
        0.016,
        Some(pos2(60.0, 65.0)),
        true,
        false,
        false,
        false,
    );
    assert!(ev.is_none());
    assert!(dnd.is_dragging());

    // Escape cancels without returning a drop event and enters Settling
    let ev = dnd.advance_step(
        &ctx,
        false,
        0.016,
        Some(pos2(120.0, 90.0)),
        true,
        false,
        false,
        true,
    );
    assert!(ev.is_none());
    assert!(matches!(dnd.phase, DndPhase::Settling { .. }));
}
