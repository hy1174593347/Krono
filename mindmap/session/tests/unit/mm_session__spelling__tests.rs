// mm_session 的 spelling 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/spelling.rs (mod tests)

use super::words;

#[test]
fn only_real_words_are_checked() {
    let found = |t| words(t).into_iter().map(|(_, w)| w).collect::<Vec<_>>();
    let text = "使用teh文件 don't stop, API v2 a@b.com https://example.com/teh readme.md camelCase naïve 'quote' #tag";
    assert_eq!(found(text), ["teh", "don't", "stop", "naïve", "quote"]);
    for (range, word) in words(text) {
        assert_eq!(&text[range], word);
    }
    assert_eq!(found("end."), ["end"], "句号不算文件名");
    assert_eq!(found("привет 你好 ok"), [""; 0]);
}
