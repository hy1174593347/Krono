// Auto-moved from mindmap/session/src/pinyin.rs (mod tests)

use super::matches;

#[test]
fn finds_text_by_content_or_pinyin_initials() {
    assert!(matches("导出为 PDF", "pdf"));
    assert!(matches("导出为图片", "dc") && matches("导出为图片", "tp"));
    assert!(matches("组织结构图", "zzjg"));
    assert!(!matches("导出", "d"), "单个字母命中太多，不按首字母找");
    assert!(!matches("Undo", "ud") && !matches("导出", "cd"));
}
