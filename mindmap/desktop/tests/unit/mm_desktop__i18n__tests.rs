// mm_desktop 的 i18n 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/i18n.rs (mod tests)

use super::*;
#[test]
fn locale_variants_and_fallback() {
    for (input, expected) in [
        ("zh_HK.UTF-8", "zh-TW"),
        ("zh-Hant-CN", "zh-TW"),
        ("zh-Hans-HK", "zh-CN"),
        ("pt_BR", "pt"),
        ("fr-CA", "fr"),
        ("unknown", "en"),
    ] {
        assert_eq!(LANGUAGES[resolve(input).0].0, expected);
    }
}
#[test]
fn translations_keep_all_arguments() {
    fn fields(s: &str) -> Vec<&str> {
        s.split('{')
            .skip(1)
            .map(|part| part.split_once('}').map_or(part, |(key, _)| key))
            .collect()
    }
    let mut lines = CATALOG.lines();
    assert!(
        lines
            .next()
            .unwrap_or_default()
            .split('\t')
            .eq(LANGUAGES.map(|(code, _)| code))
    );
    assert_eq!(lines.count(), TEXT.len());
    for row in TEXT.values() {
        for cell in row {
            assert!(!cell.trim().is_empty(), "{}", row[0]);
            assert_eq!(fields(cell), fields(row[0]), "{cell}");
        }
    }
    assert_eq!(
        message("文件 {} · {}{}", &[&1, &"{name} 文件", &"*"]),
        "文件 1 · {name} 文件*"
    );
}
/// 占位符按顺序填，译文里的个数和顺序必须和原文一致，否则数值会填错地方。
#[test]
fn engine_catalog_is_complete_and_keeps_argument_order() {
    let fields = |s: &str| -> Vec<String> {
        s.split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}'))
            .map(|(name, _)| name.to_owned())
            .collect()
    };
    assert_eq!(ENGINE_CATALOG.lines().count(), ENGINE_TEXT.len() + 1);
    for (key, row) in ENGINE_TEXT.iter() {
        assert!(!TEXT.contains_key(key), "两张词表重复：{key}");
        for cell in row {
            assert_eq!(fields(cell), fields(key), "{cell}");
        }
        let cjk = |c: char| ('\u{4e00}'..='\u{9fff}').contains(&c);
        assert!(!row[1].chars().any(cjk), "{}", row[1]);
    }
    let _scope = LanguageScope(CURRENT.replace(Language(5)));
    assert_eq!(
        explain("行号 9 越界，当前共有 3 个任务"),
        "Row 9 is out of range. There are 3 tasks"
    );
    assert_eq!(
        explain("#12 不是有效的颜色（#RRGGBB 或 #RRGGBBAA）"),
        "#12 is not a valid color (#RRGGBB or #RRGGBBAA)"
    );
}
#[test]
fn engine_refusals_are_explained_in_every_language() {
    use mm_model::ModelError as M;
    use mm_session::CommandError as C;
    let cjk = |s: &str| s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
    let id = || "3f2a-主题".to_owned();
    let errors = [
        C::Model(M::NoSuchTopic),
        C::Model(M::NotLive),
        C::Model(M::IsRoot),
        C::Model(M::WouldCycle),
        C::Model(M::OrderLocked(id())),
        C::Model(M::Pinned(id())),
        C::Model(M::NotAttached),
        C::Model(M::SummaryLeftEmpty(id())),
        C::Model(M::CalloutExists(id())),
        C::Model(M::NoSuchSheet),
        C::Model(M::LastSheet),
        C::Model(M::TooManyTopics),
        C::ReadOnly("文件包里没有 content.json".into()),
        C::ReadOnly("2 个主题的 ID 重复或缺失".into()),
        C::Io("No space left on device".into()),
        C::Conflict(id()),
        C::NothingToUndo,
        C::NothingToRedo,
        C::VerifyFailed,
        C::Import("文件不是 UTF-8 编码的文本，目前只支持 UTF-8".into()),
        C::BadArgs("请先拷贝主题".into()),
        C::BadArgs(format!("找不到链接目标 {}", id())),
    ];
    for (language, (code, _)) in LANGUAGES.iter().enumerate() {
        let _scope = LanguageScope(CURRENT.replace(Language(language)));
        for error in &errors {
            let original = error.to_string();
            let shown = explain(&original);
            if language == 0 {
                assert_eq!(shown, original);
                continue;
            }
            assert_eq!(shown.contains(&id()), original.contains(&id()), "{shown}");
            if !matches!(*code, "zh-TW" | "ja") {
                assert!(!cjk(&shown.replace(&id(), "")), "{code}: {shown}");
            }
        }
        // 词表里没有的说明原样显示；标题碰巧和词条同名也不翻译。
        assert_eq!(explain("某种没登记的说明"), "某种没登记的说明");
        assert!(language < 2 || explain("找不到链接目标 概要").contains("概要"));
    }
}
