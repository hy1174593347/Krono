// krono_core 的 weekly_review 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/weekly_review.rs (mod tests)

use super::*;

fn d(y: i32, m: u32, day: u32) -> SimpleDate {
    SimpleDate::from_ymd(y, m, day).unwrap()
}

#[test]
fn aggregates_seven_days_dedups_open_tasks_and_ranks_tags() {
    let end = d(2026, 11, 21);
    let entries = vec![
        // Outside 7-day window (2026-11-14 < 2026-11-15)
        DailyReviewInput {
            date: d(2026, 11, 14),
            rel_path: "daily/2026/11/2026-11-14.md".into(),
            title: "2026-11-14".into(),
            tags: vec!["old".into()],
            body: "- [x] Old task #old\n".into(),
        },
        DailyReviewInput {
            date: d(2026, 11, 16),
            rel_path: "daily/2026/11/2026-11-16.md".into(),
            title: "16 ноя".into(),
            tags: vec!["daily".into(), "rust".into()],
            body: "- [x] Finish parser #krono\n- [ ] Write docs #rust\n".into(),
        },
        DailyReviewInput {
            date: d(2026, 11, 21),
            rel_path: "daily/2026/11/2026-11-21.md".into(),
            title: "21 ноя".into(),
            tags: vec!["daily".into(), "rust".into()],
            body: "- [ ] Write docs #rust\n- [x] Ship beta\n".into(),
        },
    ];

    let res = generate_weekly_review(end, &entries, true);
    assert_eq!(res.rel_path, "weekly/2026-11-21_weekly-review.md");
    assert_eq!(res.days_covered, 2);
    assert_eq!(res.completed_count, 2);
    assert_eq!(res.open_count, 1);
    assert!(res.body.contains("Finish parser"));
    assert!(!res.body.contains("Old task"));
    assert!(res.body.contains("Write docs #rust _([[21 ноя]])_"));
    assert!(res.body.contains("`#rust` — 2"));
    assert!(!res.body.contains("`#daily`"));
}

#[test]
fn handles_empty_entries_cleanly_in_english() {
    let res = generate_weekly_review(d(2026, 11, 21), &[], false);
    assert_eq!(res.days_covered, 0);
    assert_eq!(res.completed_count, 0);
    assert_eq!(res.open_count, 0);
    assert!(res.body.contains("## Completed Tasks"));
    assert!(res.body.contains("No completed tasks found"));
}

#[test]
fn completed_task_later_in_week_is_removed_from_open_tasks() {
    let end = d(2026, 11, 21);
    let entries = vec![
        DailyReviewInput {
            date: d(2026, 11, 16),
            rel_path: "daily/2026/11/2026-11-16.md".into(),
            title: "16 ноя".into(),
            tags: vec![],
            body: "- [ ] Подготовить релиз\n".into(),
        },
        DailyReviewInput {
            date: d(2026, 11, 18),
            rel_path: "daily/2026/11/2026-11-18.md".into(),
            title: "18 ноя".into(),
            tags: vec![],
            body: "- [x] Подготовить релиз\n".into(),
        },
    ];
    let res = generate_weekly_review(end, &entries, true);
    assert_eq!(res.completed_count, 1);
    assert_eq!(
        res.open_count, 0,
        "completed task leaked into open:\n{}",
        res.body
    );
}
