// krono_core 的 smart_text 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/smart_text.rs (mod tests)

use super::*;

#[test]
fn cleanup_joins_broken_paragraphs_and_preserves_structures() {
    let src = "Первая строка\nвторая строка   с  пробелами.\n\n• Пункт один\n  * Вложенный пункт\n1) Нумерованный\n\n> Цитата\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n```rust\nlet x =  1;\nlet s = \"raw\";\n```";
    let out = smart_markdown_cleanup(src, CleanupLang::Ru);
    assert!(out.contains("Первая строка вторая строка с пробелами."));
    assert!(out.contains("- Пункт один\n  - Вложенный пункт\n1. Нумерованный"));
    assert!(out.contains("> Цитата"));
    assert!(out.contains("| A | B |"));
    assert!(out.contains("let x =  1;\nlet s = \"raw\";"));
}

#[test]
fn cleanup_applies_ru_and_en_typography_safely() {
    let src = "Он сказал \"привет\" - и открыл `let a = \"x\";` по https://example.com/a-b";
    let ru = smart_markdown_cleanup(src, CleanupLang::Ru);
    assert_eq!(
        ru,
        "Он сказал «привет» — и открыл `let a = \"x\";` по https://example.com/a-b"
    );
    let en = smart_markdown_cleanup("She said \"hello\" - then left.", CleanupLang::En);
    assert_eq!(en, "She said “hello” — then left.");
}

#[test]
fn html_to_clean_markdown_handles_cf_html_and_lists() {
    let raw = "Version:0.9\r\n<!--StartFragment--><h2>Заголовок</h2><p>Текст со <a href=\"https://krono.dev\">ссылкой</a> и <strong>жирным</strong>.</p><ul><li>Раз</li><li>Два</li></ul><!--EndFragment-->";
    let md = html_to_clean_markdown(raw, CleanupLang::Ru);
    assert!(md.contains("## Заголовок"));
    assert!(md.contains("Текст со [ссылкой](https://krono.dev) и **жирным**."));
    assert!(md.contains("- Раз\n- Два"));
}

#[test]
fn classify_smart_paste_wraps_url_and_suggests_wikilink() {
    let titles = vec!["Архитектура Krono".to_string()];
    assert_eq!(
        classify_smart_paste("документация", "https://example.com", &titles),
        SmartPasteOutcome::WrapLink("[документация](https://example.com)".to_string())
    );
    assert_eq!(
        classify_smart_paste("", "архитектура krono", &titles),
        SmartPasteOutcome::SuggestWikilink {
            note_title: "Архитектура Krono".to_string()
        }
    );
    assert_eq!(
        classify_smart_paste("", "обычный текст", &titles),
        SmartPasteOutcome::Plain
    );
}

#[test]
fn plan_extract_selection_strips_heading_and_rejects_empty() {
    assert!(plan_extract_selection("   \n ", "Note").is_none());
    let plan = plan_extract_selection("## Новый раздел\n\nТекст абзаца", "Fallback").unwrap();
    assert_eq!(plan.title, "Новый раздел");
    assert_eq!(plan.body, "Текст абзаца");
    assert_eq!(plan.replacement_link, "[[Новый раздел]]");
}

#[test]
fn unicode_word_deletion_handles_cyrillic_latin_punctuation_and_lines() {
    let mut s = "Привет, мир_123  тест".to_string();
    let c = s.chars().count();
    let c = delete_word_backward(&mut s, c, c).unwrap();
    assert_eq!(s, "Привет, мир_123  ");
    let c = delete_word_backward(&mut s, c, c).unwrap();
    assert_eq!(s, "Привет, ");
    let c = delete_word_backward(&mut s, c, c).unwrap();
    assert_eq!(s, "Привет");
    let c = delete_word_backward(&mut s, c, c).unwrap();
    assert_eq!(s, "");
    assert_eq!(c, 0);
    assert_eq!(delete_word_backward(&mut s, 0, 0), None);

    let mut line = "строка 1\nстрока 2".to_string();
    let pos = "строка 1\n".chars().count();
    let c2 = delete_word_backward(&mut line, pos, pos).unwrap();
    assert_eq!(line, "строка 1строка 2");
    assert_eq!(c2, "строка 1".chars().count());

    let mut fwd = "hello мир, тест".to_string();
    assert_eq!(delete_word_forward(&mut fwd, 0, 0), Some(0));
    assert_eq!(fwd, " мир, тест");
    assert_eq!(delete_word_forward(&mut fwd, 0, 0), Some(0));
    assert_eq!(fwd, ", тест");
    assert_eq!(delete_word_forward(&mut fwd, 1, 4), Some(1));
    assert_eq!(fwd, ",ст");
}

#[test]
fn html_to_clean_markdown_does_not_hang_on_unclosed_lt_or_comment() {
    for input in ["<p>ok</p> <unclosed", "<p>a</p><!--unclosed"] {
        let owned = input.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = html_to_clean_markdown(&owned, CleanupLang::En);
            let _ = tx.send(res);
        });
        let out = rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap_or_else(|_| panic!("timed out on input: {input}"));
        if input.contains("<unclosed") {
            assert!(out.contains("<unclosed"), "got: {out}");
        }
    }
}
