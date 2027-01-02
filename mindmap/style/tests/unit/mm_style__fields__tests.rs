// mm_style 的 fields 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/style/src/fields.rs (mod tests)

use super::*;
use serde_json::json;

fn extra(content: Value) -> Extra {
    let ext = json!([{"provider": FIELDS, "content": content}]);
    Extra::from_iter([("extensions".to_owned(), ext)])
}

#[test]
fn empty_fields_take_no_room_unless_asked() {
    let topic = extra(json!({"list": [
        {"name": "单价", "value": 1200.5}, {"name": "备注", "value": " "},
        {"name": "交货", "value": "2026-12-27"}, {"odd": 1}
    ]}));
    let line = |sheet: Value| Display::of(&extra(sheet)).line(&topic);
    assert_eq!(
        line(json!({})).as_deref(),
        Some("单价 1,200.5 · 交货 2026-12-27")
    );
    assert_eq!(line(json!({"show": "none"})), None);
    assert_eq!(line(json!({"show": ["备注"]})), None);
    assert_eq!(
        line(json!({"show": ["备注"], "empty": true})).as_deref(),
        Some("备注 –")
    );
    assert_eq!(worth_of(&topic, "交货"), Some(Worth::Day(20_814.0)));
    assert_eq!(worth_of(&topic, "备注"), None);
}
