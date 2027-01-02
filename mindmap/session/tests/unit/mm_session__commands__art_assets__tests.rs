// mm_session 的 commands 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/commands/art_assets.rs (mod tests)

use super::*;

#[test]
fn sticker_catalog_has_13_categories_and_468_items() {
    assert_eq!(STICKER_CATEGORIES.len(), 13);
    assert_eq!(stickers().len(), 468);
    let mut ids = std::collections::HashSet::new();
    for a in stickers() {
        assert!(ids.insert(a.id.clone()), "贴纸 ID 必须唯一: {}", a.id);
    }
}

#[test]
fn illustration_catalog_has_12_categories() {
    assert_eq!(ILLUSTRATION_CATEGORIES.len(), 12);
    assert_eq!(illustrations().len(), 240);
}

#[test]
fn generation_is_deterministic_and_vector() {
    let (a, _) = sticker_svg_bytes("animals-cat-00").unwrap();
    let (b, _) = sticker_svg_bytes("animals-cat-00").unwrap();
    assert_eq!(a, b, "同一 ID 必须生成同一字节");
    let text = String::from_utf8_lossy(&a);
    assert!(text.starts_with("<svg"));
    assert!(text.contains("viewBox"));
    // 不同 ID 生成不同字节
    let (c, _) = sticker_svg_bytes("animals-dog-01").unwrap();
    assert_ne!(a, c);
}

#[test]
fn search_matches_chinese_and_english_keywords() {
    let hits = search(stickers(), "cat", None);
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|a| a.category == "animals"));
    let zh = search(stickers(), "动物", None);
    assert!(zh.len() >= 30, "中文类别关键词应命中整类");
    let multi = search(stickers(), "动物 cat", None);
    assert!(!multi.is_empty());
    assert!(multi.len() < zh.len(), "多词应收窄结果");
    let none = search(stickers(), "不存在的关键词xyz", None);
    assert!(none.is_empty());
}
