// krono_desktop 的 notifications 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/notifications.rs (mod tests)

use super::*;

fn row(path: &str, idx: usize, text: &str, due: Option<SimpleDate>, done: bool) -> VaultTaskRow {
    VaultTaskRow {
        path: path.to_string(),
        note_title: path.to_string(),
        line_idx: idx,
        task_idx: idx,
        raw_text: text.to_string(),
        clean_text: text.to_string(),
        done,
        due_date: due,
        completed_at: None,
        priority: None,
        recurrence: None,
        tags: Vec::new(),
    }
}

#[test]
fn deduplicates_notifications_within_same_day() {
    let today = SimpleDate::from_ymd(2026, 11, 21).unwrap();
    let tasks = vec![
        row("a.md", 0, "Due today", Some(today), false),
        row("b.md", 0, "Future", Some(today.next_day()), false),
        row("c.md", 0, "Already done", Some(today), true),
    ];
    let mut tracker = TaskNotificationTracker::default();
    let first = tracker.next_due_batch(&tasks, today, Lang::Ru);
    assert!(first.is_some());
    // Simulate 60s elapsed without changing day -> no duplicate notification
    tracker.last_check = None;
    assert!(tracker.next_due_batch(&tasks, today, Lang::Ru).is_none());
}
