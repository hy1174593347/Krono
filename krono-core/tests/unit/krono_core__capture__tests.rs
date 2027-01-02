// krono_core 的 capture 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/capture.rs (mod tests)

use super::*;

#[test]
fn parses_cli_args_variants() {
    assert_eq!(parse_cli_args(Vec::<String>::new()), Ok(CliCommand::None));
    assert_eq!(parse_cli_args(["--help"]), Ok(CliCommand::Help));
    assert_eq!(
        parse_cli_args(["add", "купить молоко"]),
        Ok(CliCommand::Add("купить молоко".to_string()))
    );
    assert_eq!(
        parse_cli_args(["add", "buy", "some", "coffee"]),
        Ok(CliCommand::Add("buy some coffee".to_string()))
    );
    assert!(parse_cli_args(["add"]).is_err());
    assert!(parse_cli_args(["add", "   "]).is_err());
    assert_eq!(parse_cli_args(["--shot"]), Ok(CliCommand::None));
}

#[test]
fn appends_timestamped_entry_into_ru_and_en_notes_section() {
    let ru = "# День\n\n## План на день\n- [ ] Дела\n\n## Заметки\n\n\n## Итоги дня\n- Ок\n";
    let updated = append_timestamped_entry(ru, "14:35", "Позвонить Ивану");
    assert!(updated.contains("## Заметки\n- **14:35** — Позвонить Ивану\n\n## Итоги дня"));

    let en = "# Day\n\n## Notes\n- **09:00** — Morning sync\n\n## Daily Reflection\n";
    let updated_en = append_timestamped_entry(en, "10:15", "Line 1\nLine 2");
    assert!(updated_en.contains(
            "## Notes\n- **09:00** — Morning sync\n- **10:15** — Line 1\n  Line 2\n\n## Daily Reflection"
        ));

    let ru_upper = "# День\n\n## ЗАМЕТКИ\n\n## Итоги\n";
    let updated_upper = append_timestamped_entry(ru_upper, "12:00", "Запись");
    assert!(
        updated_upper.contains("## ЗАМЕТКИ\n- **12:00** — Запись\n\n## Итоги"),
        "{updated_upper}"
    );
}

#[test]
fn appends_timestamped_entry_when_notes_section_missing() {
    let plain = "# Note\n\nHello";
    let updated = append_timestamped_entry(plain, "18:05", "Quick thought");
    assert_eq!(updated, "# Note\n\nHello\n- **18:05** — Quick thought\n");
}

#[test]
fn splits_scratchpad_note_with_heading_and_fallback() {
    let (t1, b1) = split_scratchpad_note("# Идея проекта\n\nДетали 1\nДетали 2\n", "Заметка");
    assert_eq!(t1, "Идея проекта");
    assert_eq!(b1, "# Идея проекта\n\nДетали 1\nДетали 2\n");

    let (t2, b2) = split_scratchpad_note("Только одна строка", "Заметка");
    assert_eq!(t2, "Только одна строка");
    assert_eq!(b2, "# Только одна строка\n");

    let (t3, b3) = split_scratchpad_note("   \n  ", "Быстрая заметка");
    assert_eq!(t3, "Быстрая заметка");
    assert_eq!(b3, "# Быстрая заметка\n");
}
