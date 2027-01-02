// krono_desktop 的 ui__english__lessons_preview 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/english/lessons_preview.rs (mod tests)

use super::*;

#[test]
fn clean_markdown_preview_strips_tables_headings_and_emphasis() {
    let md =
        "# Урок 1\n| Word | Meaning |\n| --- | --- |\n| **focus** | `фокус` |\n- Practice daily";
    let got = clean_markdown_preview(md, 140);
    assert!(!got.contains('#'));
    assert!(!got.contains("---"));
    assert!(!got.contains("**"));
    assert!(got.contains("Урок 1"));
    assert!(got.contains("focus"));
    assert!(got.contains("Practice daily"));
}
