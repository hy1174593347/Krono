// mm_layout 的 wrap 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/layout/src/wrap.rs (mod tests)

use super::*;
use crate::EstimateMeasurer;

fn go(text: &str, max_w: f32) -> Vec<String> {
    wrap_plain(text, Face::plain(10.), max_w, &EstimateMeasurer)
        .split('\n')
        .map(str::to_owned)
        .collect()
}

#[test]
fn latin_words_stay_whole_and_long_ones_are_cut() {
    assert_eq!(go("hello brave world", 62.), ["hello brave", "world"]);
    assert_eq!(go("abcdefghijkl", 34.), ["abcdef", "ghijkl"]);
}

#[test]
fn chinese_punctuation_never_starts_a_line() {
    // 五个字宽：「，」本该落到第二行行首，改为连同前一个字一起下移。
    assert_eq!(go("一二三四五，六", 50.), ["一二三四", "五，六"]);
    assert_eq!(go("一二三四（五六）", 50.), ["一二三四", "（五六）"]);
    assert_eq!(go("用 Bookie 节点", 60.), ["用 Bookie", "节点"]);
}

#[test]
fn hard_breaks_and_empty_lines_survive() {
    assert_eq!(go("a\n\nb", 100.), ["a", "", "b"]);
    assert_eq!(go("一二\n三", 100.), ["一二", "三"]);
}
