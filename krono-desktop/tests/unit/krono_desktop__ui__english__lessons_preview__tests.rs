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
