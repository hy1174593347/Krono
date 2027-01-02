// krono_core 的 tasks 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/tasks.rs (mod tests)

use super::*;

#[test]
fn extracts_tasks_with_metadata_and_skips_fences() {
    let today = SimpleDate::from_ymd(2026, 11, 21).unwrap();
    let md = "# Day\n```md\n- [ ] Not a task @today\n```\n- [ ] Pay rent @2026-11-25 !high @every month #finance\n  * [X] Done item @today !low\n";
    let tasks = extract_tasks(md, today);
    assert_eq!(tasks.len(), 2);

    assert_eq!(tasks[0].task_idx, 0);
    assert!(!tasks[0].done);
    assert_eq!(tasks[0].due_date, SimpleDate::from_ymd(2026, 11, 25));
    assert_eq!(tasks[0].priority, Some(TaskPriority::High));
    assert_eq!(tasks[0].recurrence, Some(TaskRecurrence::Monthly));
    assert_eq!(tasks[0].tags, vec!["finance".to_string()]);
    assert_eq!(tasks[0].clean_text, "Pay rent #finance");

    assert_eq!(tasks[1].task_idx, 1);
    assert!(tasks[1].done);
    assert_eq!(tasks[1].due_date, Some(today));
    assert_eq!(tasks[1].priority, Some(TaskPriority::Low));
}

#[test]
fn toggles_task_atomically_and_inserts_recurrence_below() {
    let today = SimpleDate::from_ymd(2026, 11, 21).unwrap();
    let md = "Intro\r\n  - [ ] Standup @2026-11-21 @every week !med #team\r\nOutro\r\n";
    let toggled = toggle_task_in_markdown(md, 0, today).unwrap();
    assert_eq!(
            toggled,
            "Intro\r\n  - [x] Standup @2026-11-21 @every week !med #team ✅ 2026-11-21\r\n  - [ ] Standup @2026-11-28 @every week !med #team\r\nOutro\r\n"
        );

    // Toggle back to open does not create duplicate recurrence and removes completion marker
    let untoggled = toggle_task_in_markdown(&toggled, 0, today).unwrap();
    assert_eq!(
            untoggled,
            "Intro\r\n  - [ ] Standup @2026-11-21 @every week !med #team\r\n  - [ ] Standup @2026-11-28 @every week !med #team\r\nOutro\r\n"
        );
}

#[test]
fn toggle_task_records_and_clears_completed_at_date() {
    let today = SimpleDate::from_ymd(2026, 11, 22).unwrap();
    let md = "- [ ] Подготовить релиз #krono\n";
    let done_md = toggle_task_in_markdown(md, 0, today).unwrap();
    assert_eq!(done_md, "- [x] Подготовить релиз #krono ✅ 2026-11-22\n");

    let parsed = extract_tasks(&done_md, today);
    assert_eq!(parsed.len(), 1);
    assert!(parsed[0].done);
    assert_eq!(parsed[0].completed_at, Some(today));
    assert_eq!(parsed[0].clean_text, "Подготовить релиз #krono");

    let reopened_md = toggle_task_in_markdown(&done_md, 0, today).unwrap();
    assert_eq!(reopened_md, "- [ ] Подготовить релиз #krono\n");
    let parsed_open = extract_tasks(&reopened_md, today);
    assert!(!parsed_open[0].done);
    assert_eq!(parsed_open[0].completed_at, None);
}

#[test]
fn carries_over_open_tasks_without_duplicates() {
    let prev = SimpleDate::from_ymd(2026, 11, 20).unwrap();
    let prev_body = "- [x] Done\n- [ ] Call client !high\n- [ ] Write docs\n";
    let open = extract_open_tasks_for_carryover(prev_body);
    assert_eq!(open.len(), 2);

    let today_body = "# Today\n\n- [ ] Write docs\n";
    let (merged, added) = append_carried_tasks(today_body, &open, prev);
    assert_eq!(added, 1);
    assert!(merged.contains("- [ ] Call client !high"));
    assert_eq!(merged.matches("Write docs").count(), 1);
}

#[test]
fn appends_wikilink_to_task_line() {
    let body = "- [ ] Design API !high\n- [ ] Next\n";
    let updated = append_wikilink_to_task(body, 0, "Design API").unwrap();
    assert_eq!(
        updated,
        "- [ ] Design API !high [[Design API]]\n- [ ] Next\n"
    );
}

#[test]
fn toggle_task_handles_kelvin_sign_without_utf8_panic() {
    let today = SimpleDate::from_ymd(2026, 1, 1).unwrap();
    let updated = toggle_task_in_markdown("- [ ] \u{212A} @every day", 0, today).unwrap();
    assert!(updated.contains("@2026-01-02"), "got: {updated}");
}
