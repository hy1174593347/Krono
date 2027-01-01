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
