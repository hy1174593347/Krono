// mm_layout 的 grid 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/layout/src/grid.rs (mod tests)

use super::*;

#[test]
fn only_real_numbers_are_right_aligned() {
    for yes in ["12", "-3.5", "¥1,200", "85%", "+7"] {
        assert!(is_number(yes), "{yes}");
    }
    for no in ["", "1月", "2026-12-27", "inf", "-", "v1.2"] {
        assert!(!is_number(no), "{no}");
    }
}
