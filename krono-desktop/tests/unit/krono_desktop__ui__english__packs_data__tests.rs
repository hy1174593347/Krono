// krono_desktop 的 ui__english__packs_data 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/english/packs_data.rs (mod tests)

use super::*;
use std::collections::HashSet;

#[test]
fn built_in_packs_contain_1000_unique_complete_entries() {
    let packs = built_in_packs();
    assert_eq!(packs.len(), 5);
    let expected_counts = [100usize, 200, 200, 300, 200];
    let mut seen = HashSet::new();
    let mut total = 0usize;

    for (pack, &exp_len) in packs.iter().zip(&expected_counts) {
        assert_eq!(
            pack.words.len(),
            exp_len,
            "pack '{}' count mismatch",
            pack.id
        );
        for w in &pack.words {
            let en = w.en.trim();
            let ru = w.ru.trim();
            let zh = w.zh.trim();
            let ex_en = w.example_en.trim();
            let ex_ru = w.example_ru.trim();
            let ex_zh = w.example_zh.trim();
            let tag = w.tag.trim();
            assert!(!en.is_empty(), "empty en in {}", pack.id);
            assert!(!ru.is_empty(), "empty ru for '{en}'");
            assert!(!zh.is_empty(), "empty zh for '{en}'");
            assert!(!ex_en.is_empty(), "empty example_en for '{en}'");
            assert!(!ex_ru.is_empty(), "empty example_ru for '{en}'");
            assert!(!ex_zh.is_empty(), "empty example_zh for '{en}'");
            assert!(!tag.is_empty(), "empty tag for '{en}'");
            assert!(seen.insert(en.to_lowercase()), "duplicate '{en}'");
            total += 1;
        }
    }
    assert_eq!(total, 1000);
}
