// krono_desktop 的 ui__history_view 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/history_view.rs (mod tests)

use super::format_commit_date;

#[test]
fn format_commit_date_handles_non_ascii_without_panic() {
    assert_eq!(
        format_commit_date("2026-11-21T14:32:10Z"),
        "2026-11-21 14:32"
    );
    assert_eq!(format_commit_date("Дата: 2026-12-06"), "Дата: 2026-12-06");
}
