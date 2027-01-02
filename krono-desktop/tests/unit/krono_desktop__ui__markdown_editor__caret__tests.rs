// krono_desktop 的 ui__markdown_editor__caret 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/markdown_editor/caret.rs (mod tests)

use super::*;

#[test]
fn caret_alpha_transitions_across_idle_phases() {
    assert_eq!(caret_breath_alpha(0.0), 1.0);
    assert_eq!(caret_breath_alpha(0.44), 1.0);
    let breath = caret_breath_alpha(1.0);
    assert!((0.22..=1.0).contains(&breath));
    // Blink phase [8s..30s): toggles between 1.0 and 0.18 every 530ms.
    assert_eq!(caret_breath_alpha(8.1), 1.0);
    assert!((caret_breath_alpha(8.6) - 0.18).abs() < f32::EPSILON);
    // Deep idle (>=30s): static solid caret.
    assert_eq!(caret_breath_alpha(30.0), 1.0);
    assert_eq!(caret_breath_alpha(120.0), 1.0);
}

#[test]
fn caret_repaint_delay_throttles_to_zero_in_deep_idle() {
    assert_eq!(caret_repaint_delay(true, 100.0), Some(Duration::ZERO));
    assert_eq!(
        caret_repaint_delay(false, 2.0),
        Some(Duration::from_millis(33))
    );
    assert_eq!(
        caret_repaint_delay(false, 10.0),
        Some(Duration::from_millis(530))
    );
    assert_eq!(caret_repaint_delay(false, 30.0), None);
}
