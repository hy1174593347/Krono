// krono_desktop 的 spellcheck 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/spellcheck.rs (mod tests)

use super::*;

#[test]
fn slash_compounds_preserve_prose_but_skip_paths() {
    let spans = extract_spell_spans(
        r"и/или (and/or), and/orr и/илли src/app/mod.rs /time ./run.sh foo/bar.rs v1/users C:\Users\a",
    );
    assert_eq!(
        spans.iter().map(|s| s.word.as_str()).collect::<Vec<_>>(),
        ["и", "или", "and", "or", "and", "orr", "и", "илли"]
    );
}

#[test]
fn technical_tokens_preserve_prose_and_offsets() {
    let text = r#"Привет. --bg --release -f (-rf) --max-width=80 src/app/mod.rs C:\Users\demo\note.md /time Cargo.toml api.github.com ThemePalette std::fs::read #krono_tag @alice user@example.com my-cool-pkg wrld преветт Visit
# Заголовок по-русски well-known Wrld привет.мир [Hello](https://example.com)"#;
    let spans = extract_spell_spans(text);
    for span in &spans {
        assert_eq!(&text[span.byte_start..span.byte_end], span.word);
        assert_eq!(text[..span.byte_start].chars().count(), span.char_start);
    }
    assert_eq!(
        spans.iter().map(|s| s.word.as_str()).collect::<Vec<_>>(),
        [
            "Привет",
            "wrld",
            "преветт",
            "Visit",
            "Заголовок",
            "по-русски",
            "well-known",
            "Wrld",
            "привет",
            "мир",
            "Hello"
        ]
    );
}

#[test]
fn extract_spell_spans_skips_code_urls_wikilinks_and_acronyms() {
    let md = "Привет wrld! Visit https://example.com/test `badcode` [[Ссылко]] HTTP fooBar.\n```rust\nlet x = wrld;\n```\n";
    let spans = extract_spell_spans(md);
    let words: Vec<&str> = spans.iter().map(|s| s.word.as_str()).collect();
    assert_eq!(words, vec!["Привет", "wrld", "Visit"]);
}

#[test]
fn embedded_en_ru_dicts_load_check_suggest_and_persist_user_words() {
    let en = Dictionary::new(EN_AFF, EN_DIC).expect("en_US dictionary must parse");
    let ru = Dictionary::new(RU_AFF, RU_DIC).expect("ru_RU dictionary must parse");

    let tmp = std::env::temp_dir().join("krono_spellcheck_test_vault");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let mut sc = SpellChecker {
        vault_dir: tmp.clone(),
        user_words_loaded: false,
        en_dict: Some(en),
        ru_dict: Some(ru),
        load_rx: None,
        ru_load_rx: None,
        ru_started: true,
        ready: true,
        loading_started: true,
        check_cache: HashMap::new(),
        user_words: HashSet::new(),
        revision: 0,
    };

    assert!(sc.is_word_correct("hello"));
    assert!(!sc.is_word_correct("helooo"));
    assert!(sc.is_word_correct("привет"));
    assert!(!sc.is_word_correct("преветт"));

    let sug_en = sc.suggest("helo", 3);
    assert!(!sug_en.is_empty());

    sc.add_user_word(&tmp, "Krono").unwrap();
    assert!(sc.is_word_correct("Krono"));
    assert!(sc.is_word_correct("krono"));

    let loaded = load_user_dictionary(&tmp);
    assert!(loaded.contains("krono"));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn new_is_lazy_and_cache_hits_without_dictionaries() {
    let mut sc = SpellChecker::new(Path::new("."));
    assert!(!sc.loading_started);
    assert!(!sc.is_ready());
    assert!(sc.load_rx.is_none());

    sc.ready = true;
    sc.check_cache.insert("CachedTypo".to_string(), false);
    assert!(!sc.is_word_correct("CachedTypo"));
}
