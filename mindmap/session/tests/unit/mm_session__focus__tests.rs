// Auto-moved from mindmap/session/src/focus.rs (mod tests)

use super::*;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

/// 跨日场景：elapsed 已有大量累计，started 在昨天，
/// now 在第二天中午，应取运行时间与本日已过时长的较小者。
#[test]
fn test_total_cross_midnight() {
    // 昨天 23:00 UTC
    let yesterday = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(23);
    let start = Instant::now();
    let tick = start + Duration::from_secs(7200);
    let clock = FocusClock {
        day: Some(yesterday.date()),
        elapsed: Duration::from_secs(3600),
        started: Some(start),
    };

    // now 是今天 12:00 UTC（第二天中午）
    let now = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(36); // 今天 12:00

    let result = clock.total(now, tick);

    // 本日已过时长 = 12h，运行时间 = 2h，取较小者 = 2h
    assert_eq!(result, Duration::from_secs(7200));
    let one_am = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(25);
    assert_eq!(clock.total(one_am, tick), Duration::from_secs(3600));
}

/// 同日累计场景：elapsed 已有 30 分钟，started 在 tick 前 15 分钟，
/// now 与 day 同日，应返回 elapsed + 运行时间 = 45 分钟。
#[test]
fn test_total_same_day_accumulate() {
    // 今天 08:00 UTC
    let today = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(8);
    let start = Instant::now();
    let tick = start + Duration::from_secs(900);
    let clock = FocusClock {
        day: Some(today.date()),
        elapsed: Duration::from_secs(1800),
        started: Some(start),
    };

    // now 仍是今天 09:00 UTC
    let now = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(9);

    let result = clock.total(now, tick);

    // 同日：elapsed(30min) + running(15min) = 45min
    assert_eq!(result, Duration::from_secs(2700));
}
