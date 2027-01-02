// krono_desktop 的 ui__scratchpad 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/scratchpad.rs (mod tests)

use super::*;

#[test]
fn initial_pos_centers_horizontally_in_upper_third() {
    let pos = compute_scratchpad_initial_pos(Some(vec2(1920.0, 1080.0)), SCRATCHPAD_DEFAULT_SIZE)
        .expect("monitor size provided");
    assert!((pos.x - 700.0).abs() < 0.01);
    assert!((pos.y - 246.0).abs() < 0.01);
}

#[test]
fn initial_pos_clamps_on_small_monitor_and_handles_none() {
    let small = compute_scratchpad_initial_pos(Some(vec2(400.0, 240.0)), SCRATCHPAD_DEFAULT_SIZE)
        .expect("monitor size provided");
    assert_eq!(small, pos2(16.0, 32.0));
    assert!(compute_scratchpad_initial_pos(None, SCRATCHPAD_DEFAULT_SIZE).is_none());
}
