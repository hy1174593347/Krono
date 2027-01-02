// mm_style 的 dates 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/style/src/dates.rs (mod tests)

use super::{DAY_MS, day_text, parse_day, shift};

const HOUR: i64 = 3_600_000;

#[test]
fn written_dates_round_trip_and_impossible_ones_are_refused() {
    for text in ["2026-12-27", "2026/12/27", "2026.12.27", "2026年12月27日"] {
        let day = parse_day(text).map(day_text);
        assert_eq!(day.as_deref(), Some("2026-12-27"), "{text}");
    }
    assert_eq!(
        parse_day("2028-2-29").map(day_text).as_deref(),
        Some("2028-02-29")
    );
    for text in ["2027-02-29", "26-12-27", "2026-12", "2026-12-27-1", "1.2.3"] {
        assert_eq!(parse_day(text), None, "{text}");
    }
}

#[test]
fn local_day_edges_read_as_the_local_date_and_everything_else_stays() {
    let day = 20_822 * DAY_MS;
    for offset in [8 * HOUR, -8 * HOUR, 5 * HOUR + HOUR / 2] {
        assert_eq!(shift(day - offset, offset), day, "当地零点");
        let last = day + DAY_MS - 1;
        assert_eq!(shift(last - offset, offset), last, "当地最后一毫秒");
        // 千枝自己存的：UTC 零点、当天最后一毫秒、依赖顺延出来的零点后一毫秒。
        for own in [day, last, day + 1, day + 9 * HOUR] {
            assert_eq!(shift(own, offset), own);
        }
    }
}
