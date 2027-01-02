// mm_format_xmind 的 json_tail 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/format-xmind/src/json_tail.rs (mod tests)

use super::*;

#[test]
fn json_cut_anywhere_is_closed_at_the_last_complete_value() {
    let text = r#"[{"id":"a","t":"引号\" 和 }]","n":[1,2,{"k":true}],"z":{}},{"id":"b"}]"#;
    let mut last = 0;
    for (cut, _) in text.char_indices().skip(1) {
        let done = complete_json(&text[..cut]).unwrap();
        serde_json::from_str::<serde_json::Value>(&done)
            .unwrap_or_else(|e| panic!("截到 {cut} 收尾后仍不对：{done}（{e}）"));
        let (kept, _) = last_complete_value(&text[..cut]).unwrap();
        assert!(kept >= last, "截得越靠后，找回的不该变少");
        last = kept;
    }
    let done = complete_json(r#"[{"a":1},{"b":[1,2}]"#).unwrap();
    serde_json::from_str::<serde_json::Value>(&done).unwrap();
    assert!(complete_json("不是 JSON").is_none());
}

#[test]
fn damaged_json_is_read_up_to_the_damage_even_when_deep_or_full_of_junk() {
    let good = br#"[{"a":1,"b":[true,"x"]}]"#;
    assert_eq!(read_damaged_json(good).unwrap().1, good.len());
    // 坏字节在中间、括号都配得上的，也要能退到坏处之前。
    let (value, upto) = read_damaged_json(b"[{\"a\":1,\"b\":tr\xffe},{\"c\":2}]").unwrap();
    assert_eq!(value.to_string(), r#"[{"a":1}]"#);
    assert!(upto < 10);
    let deep = r#"{"c":["#.repeat(400) + "7";
    assert!(read_damaged_json(deep.as_bytes()).is_some());
    assert!(read_damaged_json(b"\x00\x01").is_none());
}
