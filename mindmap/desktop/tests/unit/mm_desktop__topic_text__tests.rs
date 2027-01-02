// mm_desktop 的 topic_text 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/desktop/src/topic_text.rs (mod tests)

use super::*;

#[test]
fn steps_only_shrink_and_stay_close() {
    for i in 1..4000 {
        let size = i as f32 * 0.1;
        let step = step_up(size);
        assert!(step >= size && step <= size * 1.4143, "{size} → {step}");
    }
}
