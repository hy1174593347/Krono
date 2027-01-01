// Auto-moved from mindmap/layout/src/numbering.rs (mod tests)

use super::format;

/// 编号文本格式（从导出层迁来：导出层不再自己生成编号，规则只在这里）。
/// `format` 的序号从 0 起，文本显示序号 + 1。
#[test]
fn format_patterns() {
    assert_eq!(format("numeral-arabic", 0), "1.");
    assert_eq!(format("numeral-arabic", 11), "12.");
    assert_eq!(format("numeral-roman", 0), "I.");
    assert_eq!(format("numeral-roman", 8), "IX.");
    assert_eq!(format("numeral-roman", 2023), "MMXXIV.");
    assert_eq!(format("alphabet-uppercase", 0), "A.");
    assert_eq!(format("alphabet-uppercase", 26), "AA.");
    assert_eq!(format("alphabet-lowercase", 27), "ab.");
}

/// 罗马数字上限 3999，第 4000 个按阿拉伯数字回退（模块头注释的既定规则）。
/// 旧导出层 number_text(4000) 返回 None 直接丢弃编号，与布局层不一致；
/// 统一以布局层为准。原版超出时的表现未查（未经原版确认）。
#[test]
fn roman_beyond_3999_falls_back_to_arabic() {
    assert_eq!(format("numeral-roman", 3998), "MMMCMXCIX.");
    assert_eq!(format("numeral-roman", 3999), "4000.");
}
