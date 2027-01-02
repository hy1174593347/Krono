// krono_desktop 的 ui__markdown_preview__parse 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/markdown_preview/parse.rs (mod tests)

use super::*;

#[test]
fn parsed_doc_precomputes_unique_heading_keys_and_plains() {
    let doc = ParsedDoc::from_blocks(parse_blocks("# Intro\n\n## Intro\n\n## Intro\n"));
    assert_eq!(doc.heading_levels, vec![Some(1), Some(2), Some(2)]);
    assert_eq!(
        doc.heading_keys,
        vec![
            Some("1:intro:1".to_string()),
            Some("2:intro:2".to_string()),
            Some("2:intro:3".to_string()),
        ]
    );
    assert_eq!(
        doc.heading_plains,
        vec![
            Some("intro".to_string()),
            Some("intro".to_string()),
            Some("intro".to_string()),
        ]
    );
}
