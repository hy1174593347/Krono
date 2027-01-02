// krono_core 的 daily 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/daily.rs (mod tests)

use super::*;

#[test]
fn handles_leap_years_and_weekdays() {
    assert!(is_leap_year(2024));
    assert!(is_leap_year(2000));
    assert!(!is_leap_year(1900));
    assert!(!is_leap_year(2026));
    assert_eq!(days_in_month(2024, 2), 29);
    assert_eq!(days_in_month(2026, 2), 28);

    assert_eq!(
        SimpleDate::from_ymd(2026, 11, 19).unwrap().weekday_mon0(),
        3
    ); // Thu
    assert_eq!(SimpleDate::from_ymd(2024, 2, 29).unwrap().weekday_mon0(), 3); // Thu
    assert_eq!(SimpleDate::from_ymd(2000, 1, 1).unwrap().weekday_mon0(), 5); // Sat
    assert_eq!(
        SimpleDate::from_ymd(2026, 12, 31).unwrap().next_day(),
        SimpleDate::from_ymd(2027, 1, 1).unwrap()
    );
    assert_eq!(
        SimpleDate::from_ymd(2026, 1, 1).unwrap().prev_day(),
        SimpleDate::from_ymd(2025, 12, 31).unwrap()
    );
}

#[test]
fn builds_month_grids_and_parses_paths() {
    // 2026-11-01 is Sunday (mon0 = 6)
    let grid_mon = month_grid(2026, 11, true);
    assert_eq!(grid_mon.len(), 42);
    assert!(grid_mon[..6].iter().all(Option::is_none));
    assert_eq!(grid_mon[6], SimpleDate::from_ymd(2026, 11, 1));

    let grid_sun = month_grid(2026, 11, false);
    assert_eq!(grid_sun.len(), 35);
    assert_eq!(grid_sun[0], SimpleDate::from_ymd(2026, 11, 1));

    let d = SimpleDate::from_ymd(2026, 11, 19).unwrap();
    let rel = daily_note_rel_path(d);
    assert_eq!(rel, "daily/2026/11/2026-11-19.md");
    assert_eq!(parse_daily_note_path(&rel), Some(d));
    assert_eq!(parse_daily_note_path(&daily_legacy_rel_path(d)), Some(d));
    let yh = daily_year_hub_rel_path(2026);
    let mh = daily_month_hub_rel_path(2026, 11);
    assert_eq!(yh, "daily/2026/2026.md");
    assert_eq!(mh, "daily/2026/11/2026-11.md");
    assert!(is_daily_hub_path(&yh));
    assert!(is_daily_hub_path(&mh));
    assert_eq!(parse_daily_note_path(&yh), None);
    assert_eq!(parse_daily_note_path(&mh), None);
    assert_eq!(parse_daily_note_path("welcome.md"), None);
}

#[test]
fn computes_daily_streaks() {
    let d19 = SimpleDate::from_ymd(2026, 11, 19).unwrap();
    let d18 = d19.prev_day();
    let d17 = d18.prev_day();
    let d15 = SimpleDate::from_ymd(2026, 11, 15).unwrap();

    let mut set = HashSet::from([d18, d17, d15]);
    // Today missing yet, yesterday present -> active streak of 2
    assert_eq!(compute_daily_streak(&set, d19), 2);
    set.insert(d19);
    assert_eq!(compute_daily_streak(&set, d19), 3);
    assert_eq!(count_entries_in_month(&set, 2026, 11), 4);

    let d21 = SimpleDate::from_ymd(2026, 11, 21).unwrap();
    assert_eq!(compute_daily_streak(&set, d21), 0);
}

#[test]
fn adds_days_and_months_with_clamping() {
    let d = SimpleDate::from_ymd(2026, 12, 30).unwrap();
    assert_eq!(d.add_days(3), SimpleDate::from_ymd(2027, 1, 2).unwrap());
    assert_eq!(d.add_days(-30), SimpleDate::from_ymd(2026, 11, 30).unwrap());

    let jan31 = SimpleDate::from_ymd(2026, 1, 31).unwrap();
    assert_eq!(
        jan31.add_months(1),
        SimpleDate::from_ymd(2026, 2, 28).unwrap()
    );
    let leap_jan31 = SimpleDate::from_ymd(2024, 1, 31).unwrap();
    assert_eq!(
        leap_jan31.add_months(1),
        SimpleDate::from_ymd(2024, 2, 29).unwrap()
    );
    assert_eq!(
        SimpleDate::from_ymd(2026, 1, 15).unwrap().add_months(-2),
        SimpleDate::from_ymd(2025, 11, 15).unwrap()
    );
}
