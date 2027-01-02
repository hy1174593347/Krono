// krono_core 的 english 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/english.rs (mod tests)

use super::*;
use crate::collection::{CollectionDoc, FieldValue, RecordItem};
use std::collections::BTreeMap;

fn sample_entry(en: &str) -> VocabEntry {
    VocabEntry {
        id: "v_1".into(),
        en: en.into(),
        ru: "тест".into(),
        zh: String::new(),
        example_en: "This is a test.".into(),
        example_ru: "Это тест.".into(),
        example_zh: String::new(),
        tag: "core".into(),
        status: WordStatus::New,
        interval_days: 0,
        ease: 2.5,
        reps: 0,
        next_review_epoch_day: 100,
    }
}

#[test]
fn srs_good_follows_leitner_ladder() {
    let mut e = sample_entry("focus");
    apply_review(&mut e, ReviewRating::Good, 100);
    assert_eq!(e.interval_days, 1);
    assert_eq!(e.next_review_epoch_day, 101);
    assert_eq!(e.status, WordStatus::Learning);

    apply_review(&mut e, ReviewRating::Good, 101);
    assert_eq!(e.interval_days, 3);
    assert_eq!(e.next_review_epoch_day, 104);

    apply_review(&mut e, ReviewRating::Good, 104);
    assert_eq!(e.interval_days, 7);

    apply_review(&mut e, ReviewRating::Good, 111);
    assert_eq!(e.interval_days, 14);
    assert_eq!(e.status, WordStatus::Known);

    apply_review(&mut e, ReviewRating::Good, 125);
    assert_eq!(e.interval_days, 30);
}

#[test]
fn srs_again_hard_easy_adjust_intervals_and_status() {
    let mut e = sample_entry("habit");
    apply_review(&mut e, ReviewRating::Easy, 200);
    assert_eq!(e.interval_days, 4);
    assert_eq!(e.status, WordStatus::Known);

    apply_review(&mut e, ReviewRating::Again, 204);
    assert_eq!(e.reps, 0);
    assert_eq!(e.interval_days, 0);
    assert_eq!(e.status, WordStatus::Learning);
    assert_eq!(e.next_review_epoch_day, 204);
    assert!(is_entry_due(&e, 204));

    apply_review(&mut e, ReviewRating::Hard, 204);
    assert_eq!(e.interval_days, 1);
    assert_eq!(e.next_review_epoch_day, 205);
}

#[test]
fn preview_review_interval_matches_apply_review() {
    let e = sample_entry("focus");
    assert_eq!(preview_review_interval_days(&e, ReviewRating::Again), 0);
    assert_eq!(preview_review_interval_days(&e, ReviewRating::Hard), 1);
    assert_eq!(preview_review_interval_days(&e, ReviewRating::Good), 1);
    assert_eq!(preview_review_interval_days(&e, ReviewRating::Easy), 4);
}

#[test]
fn streak_increments_and_resets() {
    let mut doc = EnglishVocabDoc::default();
    record_review_streak(&mut doc, 50);
    assert_eq!(doc.streak_days, 1);
    record_review_streak(&mut doc, 50);
    assert_eq!(doc.streak_days, 1);
    record_review_streak(&mut doc, 51);
    assert_eq!(doc.streak_days, 2);
    record_review_streak(&mut doc, 55);
    assert_eq!(doc.streak_days, 1);
}

#[test]
fn due_entries_orders_learning_before_new() {
    let mut new_e = sample_entry("apple");
    new_e.id = "v_1".into();
    let mut learn_e = sample_entry("book");
    learn_e.id = "v_2".into();
    learn_e.status = WordStatus::Learning;
    learn_e.next_review_epoch_day = 99;
    let mut future_e = sample_entry("cat");
    future_e.id = "v_3".into();
    future_e.status = WordStatus::Known;
    future_e.next_review_epoch_day = 120;

    let doc = EnglishVocabDoc {
        entries: vec![new_e, learn_e, future_e],
        ..Default::default()
    };
    assert_eq!(due_entries(&doc, 100), vec![1, 0]);
}

#[test]
fn bulk_import_parses_and_deduplicates() {
    let raw = "\n  apple | яблоко | An apple a day. | Яблоко в день.\n\
                   APPLE | дубль\n\
                   run | бежать\n\
                   invalid_line_without_pipe\n\
                   | пусто\n";
    let rows = parse_bulk_import(raw);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].en, "apple");
    assert_eq!(rows[0].ru, "яблоко");
    assert_eq!(rows[0].example_en, "An apple a day.");
    assert_eq!(rows[0].example_ru, "Яблоко в день.");
    assert_eq!(rows[1].en, "run");
    assert_eq!(rows[1].example_en, "");
}

#[test]
fn typing_check_tolerates_punctuation_case_spaces_and_apostrophes() {
    let ok = check_typing_answer("How's it going?", "  how’s   it going ");
    assert!(ok.is_exact);

    let typo = check_typing_answer("hello", "hxllo");
    assert!(!typo.is_exact);
    assert_eq!(typo.diffs[1], ('x', TypingCharStatus::Wrong));
}

#[test]
fn json_round_trip_and_collection_import() {
    let mut doc = EnglishVocabDoc::default();
    assert!(add_entry_if_new(
        &mut doc,
        "time",
        "время",
        "",
        "Time flies.",
        "Время летит.",
        "",
        "core",
        10
    ));
    assert!(!add_entry_if_new(
        &mut doc,
        "TIME",
        "время",
        "",
        "",
        "",
        "",
        "core",
        10
    ));
    let json = serde_json::to_string(&doc).unwrap();
    let parsed: EnglishVocabDoc = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, doc);

    let mut col = CollectionDoc::new_table_preset("Словарь", "vocabulary", true);
    col.records.clear();
    let mut values = BTreeMap::new();
    values.insert("translation".into(), FieldValue::Text("мост".into()));
    values.insert(
        "example".into(),
        FieldValue::Text("Cross the bridge.".into()),
    );
    values.insert("level".into(), FieldValue::Text("lvl_done".into()));
    col.records.push(RecordItem {
        id: "r1".into(),
        title: "bridge".into(),
        values,
        ..Default::default()
    });
    let imported = import_from_collection_doc(&col, 42);
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].en, "bridge");
    assert_eq!(imported[0].ru, "мост");
    assert_eq!(imported[0].status, WordStatus::Known);
}

#[test]
fn daily_goal_and_reviews_today_reset_on_new_day() {
    let mut doc = EnglishVocabDoc::default();
    assert_eq!(doc.daily_goal, 15);
    assert_eq!(reviews_done_today(&doc, 100), 0);
    record_review_streak(&mut doc, 100);
    record_review_streak(&mut doc, 100);
    assert_eq!(reviews_done_today(&doc, 100), 2);
    assert_eq!(reviews_done_today(&doc, 101), 0);
    record_review_streak(&mut doc, 101);
    assert_eq!(reviews_done_today(&doc, 101), 1);
    assert_eq!(doc.streak_days, 2);
}

#[test]
fn extract_vocab_from_markdown_handles_tables_and_lists() {
    let md = "\
# Урок 1
| Слово | Транскрипция | Перевод | Пример |
| --- | --- | --- | --- |
| **focus** | /ˈfəʊkəs/ | фокус | Keep focus. |
| | | | |

| Word | Translation | Example |
| --- | --- | --- |
| habit | привычка | Build a daily habit. |

- `steady` | устойчивый | Steady progress wins.
- focus | дубль | skipped
";
    let rows = extract_vocab_from_markdown(md);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].en, "focus");
    assert_eq!(rows[0].ru, "фокус");
    assert_eq!(rows[0].example_en, "Keep focus.");
    assert_eq!(rows[1].en, "habit");
    assert_eq!(rows[1].ru, "привычка");
    assert_eq!(rows[2].en, "steady");
    assert_eq!(rows[2].ru, "устойчивый");
}

#[test]
fn check_typing_answer_accepts_comma_and_semicolon_synonyms() {
    assert!(check_typing_answer("приходить, приезжать", "приходить").is_exact);
    assert!(check_typing_answer("приходить; приезжать", "Приезжать!").is_exact);
    assert!(!check_typing_answer("приходить, приезжать", "получать").is_exact);
    assert!(check_typing_answer("Yes, please", "yes, please").is_exact);
}
