// krono_desktop 的 ui__markdown_assist 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/markdown_assist.rs (mod tests)

use super::*;

#[test]
fn detects_slash_and_wikilink_triggers_safely() {
    assert_eq!(
        detect_assist_trigger("Hello /заг", 10, '/', true, true),
        Some(AssistTrigger::Slash {
            start_char: 6,
            query: "заг".into(),
        })
    );
    // URL slashes must never trigger
    assert_eq!(
        detect_assist_trigger("See https://github.com/org", 22, '/', true, true),
        None
    );
    // Wikilink detection with auto-closed ]]
    let body = "Open [[Арх]] next";
    assert_eq!(
        detect_assist_trigger(body, 10, '/', true, true),
        Some(AssistTrigger::WikiLink {
            start_char: 5,
            query: "Арх".into(),
            has_closing_brackets: true,
        })
    );
    // Already closed [[Done]] after cursor shouldn't trigger
    assert_eq!(
        detect_assist_trigger("[[Done]] hi", 11, '/', true, true),
        None
    );
}

#[test]
fn local_time_commands_match_both_languages_and_replace_prose() {
    for lang in [Lang::Ru, Lang::En] {
        for (query, id) in [
            ("time", "time"),
            ("время", "time"),
            ("now", "now"),
            ("сейчас", "now"),
        ] {
            let cmd = filter_slash_commands(lang, '/', &[], query)
                .into_iter()
                .find(|cmd| cmd.id == id)
                .unwrap();
            assert_eq!(cmd.cursor_offset_chars, cmd.insert_text.len());
            if id == "time" {
                assert_eq!(cmd.insert_text.len(), 5);
                assert_eq!(cmd.insert_text.as_bytes()[2], b':');
                chrono::NaiveTime::parse_from_str(&cmd.insert_text, "%H:%M").unwrap();
                let mut body = "В /time здесь".to_string();
                let caret = apply_slash_replacement(
                    &mut body,
                    2,
                    7,
                    &cmd.insert_text,
                    cmd.cursor_offset_chars,
                );
                assert_eq!(body, format!("В {} здесь", cmd.insert_text));
                assert_eq!(caret, 7);
            } else {
                assert_eq!(cmd.insert_text.len(), 16);
                chrono::NaiveDateTime::parse_from_str(&cmd.insert_text, "%Y-%m-%d %H:%M").unwrap();
            }
        }
    }
}

#[test]
fn filters_and_applies_slash_and_wikilink_replacements() {
    let ru_hits = filter_slash_commands(Lang::Ru, '/', &[], "чек");
    assert!(ru_hits.iter().any(|c| c.id == "todo"));

    let custom = vec![CustomSlashSnippet {
        trigger: "видео".into(),
        label: "Сценарий".into(),
        content: "## Хук\n".into(),
    }];
    let custom_hits = filter_slash_commands(Lang::Ru, '/', &custom, "вид");
    assert_eq!(custom_hits.len(), 1);
    assert!(custom_hits[0].is_custom);

    let mut text = "Hi /todo".to_string();
    let caret = apply_slash_replacement(&mut text, 3, 8, "- [ ] ", 6);
    assert_eq!(text, "Hi - [ ] ");
    assert_eq!(caret, 9);

    let mut wtext = "Link [[Арх]]!".to_string();
    let wcaret = apply_wikilink_replacement(&mut wtext, 5, 10, true, "Архитектура");
    assert_eq!(wtext, "Link [[Архитектура]]!");
    assert_eq!(wcaret, 20);
}

#[test]
fn wraps_selection_and_continues_lists_and_pairs() {
    let mut s = "Привет мир".to_string();
    let (sa, sb) = apply_wrap_or_insert(&mut s, 7, 10, "**", "**", false);
    assert_eq!(s, "Привет **мир**");
    assert_eq!((sa, sb), (9, 12));

    // Task list continuation & empty exit
    let prev = "- [x] Первый пункт";
    let mut entered = format!("{prev}\n");
    let entered_len = entered.chars().count();
    let next_pos = handle_auto_list_on_enter(prev, &mut entered, entered_len).unwrap();
    assert_eq!(entered, "- [x] Первый пункт\n- [ ] ");
    assert_eq!(next_pos, entered.chars().count());

    let prev_empty = "- [ ] ";
    let mut exited = format!("{prev_empty}\n");
    let exited_len = exited.chars().count();
    let exit_pos = handle_auto_list_on_enter(prev_empty, &mut exited, exited_len).unwrap();
    assert_eq!(exited, "");
    assert_eq!(exit_pos, 0);

    // Numbered list increments
    let prev_num = "2. Step two";
    let mut num_ed = format!("{prev_num}\n");
    let num_len = num_ed.chars().count();
    let _ = handle_auto_list_on_enter(prev_num, &mut num_ed, num_len).unwrap();
    assert_eq!(num_ed, "2. Step two\n3. ");

    // Auto-pair: [ -> [], then second [ -> [[]], backtick, code fence ignored
    let mut p1 = "See [".to_string();
    assert_eq!(handle_auto_pair("See ", &mut p1, 5), Some(5));
    assert_eq!(p1, "See []");
    let mut p2 = "See [[]".to_string();
    assert_eq!(handle_auto_pair("See []", &mut p2, 6), Some(6));
    assert_eq!(p2, "See [[]]");
}
