// Auto-moved from mindmap/desktop/src/command_ui.rs (mod tests)

use super::{base64_decode, date_millis, flatten};
use serde_json::json;

#[test]
fn dates_become_utc_midnight_millis() {
    assert_eq!(date_millis("1970-01-01"), Some(0));
    assert_eq!(date_millis("2000-03-01"), Some(951_868_800_000));
    assert_eq!(date_millis("2024-02-29"), Some(1_709_164_800_000));
    assert_eq!(date_millis("2024-13-01"), None);
    assert_eq!(date_millis("明天"), None);
    // 没有这一天的不能悄悄算成下个月。
    assert_eq!(date_millis("2027-02-29"), None);
    assert_eq!(date_millis("2026-04-31"), None);
    assert!(date_millis("2026-12-31").is_some());
}

#[test]
fn flatten_keeps_order_and_nesting() {
    let lines = flatten(&json!({"topics": 2, "slides": [{"title": "A"}], "path": null}));
    let text: Vec<String> = lines.iter().map(|(d, l)| format!("{d}{l}")).collect();
    assert_eq!(
        text,
        ["0主题数：2", "0幻灯片", "11", "2标题：A", "0路径：—"]
    );
}

#[test]
fn base64_round_trips_padding_cases() {
    assert_eq!(base64_decode("TWFu").as_deref(), Some(&b"Man"[..]));
    assert_eq!(base64_decode("TWE=").as_deref(), Some(&b"Ma"[..]));
    assert_eq!(base64_decode("TQ==").as_deref(), Some(&b"M"[..]));
    assert_eq!(base64_decode("T@=="), None);
}
