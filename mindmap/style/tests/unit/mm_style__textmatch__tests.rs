// mm_style 的 textmatch 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/style/src/textmatch.rs (mod tests)

use super::*;

fn hits<'a>(needle: &str, text: &'a str, options: Options) -> Vec<&'a str> {
    let m = Matcher::new(needle, options);
    m.ranges(text).into_iter().map(|r| &text[r]).collect()
}

#[test]
fn loose_matches_point_back_at_the_original_text() {
    let plain = Options::default();
    let accents = Options {
        accents: true,
        ..plain
    };
    let spaces = Options {
        spaces: true,
        ..plain
    };
    let word = Options {
        word: true,
        ..plain
    };
    assert_eq!(
        hits("CAFE", "Un café, cafe\u{301}!", accents),
        ["café", "cafe\u{301}"]
    );
    assert_eq!(hits("cafe", "café", plain), [""; 0]);
    assert_eq!(hits("Đà nẵng", "da nang", accents), ["da nang"]);
    assert_eq!(
        hits(
            "É",
            "e É",
            Options {
                case: true,
                ..accents
            }
        ),
        ["É"]
    );
    assert_eq!(hits("项目计划", "新 项目 计 划 书", spaces), ["项目 计 划"]);
    assert_eq!(hits("项目 计划", "项目计划", spaces), ["项目计划"]);
    // 英文单词之间的空格还是空格。
    assert_eq!(hits("ab", "a b", spaces), [""; 0]);
    assert_eq!(hits("项目", "项 目", plain), [""; 0]);
    assert_eq!(
        hits("art", "start art, art_1 艺术art展", word),
        ["art", "art"]
    );
    assert_eq!(hits("i", "İi", plain), ["i"]);
    assert_eq!(hits("οδος", "ΟΔΟΣ", plain), ["ΟΔΟΣ"]);
    assert_eq!(hits("aa", "aaaaa", plain), ["aa", "aa"]);
    assert_eq!(
        hits(
            "ab",
            "Ab",
            Options {
                exact: true,
                ..plain
            }
        ),
        ["Ab"]
    );
    assert_eq!(
        hits(
            "ab",
            "abc",
            Options {
                exact: true,
                ..plain
            }
        ),
        [""; 0]
    );
}
