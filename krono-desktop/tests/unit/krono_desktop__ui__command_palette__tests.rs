// krono_desktop 的 ui__command_palette 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/command_palette.rs (mod tests)

use super::*;

fn palette_frame(
    ctx: &egui::Context,
    mut open: bool,
    key: Option<egui::Key>,
) -> PaletteRenderResult {
    let mut raw = egui::RawInput::default();
    if let Some(key) = key {
        let modifiers = egui::Modifiers {
            shift: key == egui::Key::Enter,
            ..Default::default()
        };
        raw.events.push(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }
    ctx.begin_pass(raw);
    ctx.input_mut(|i| i.modifiers.shift = key == Some(egui::Key::Enter));
    let cfg = crate::config::AppConfig::default();
    let data = PaletteData {
        hits: &[],
        all_tags: &[],
        notes: &[],
        current_note_title: "",
        current_note_body: "",
        current_headings: &[],
        vault_dir: Path::new("."),
    };
    let result = render_command_palette(
        ctx,
        &ThemePalette::for_preset(cfg.theme, cfg.accent),
        Lang::En,
        &mut open,
        &mut "Fresh".to_owned(),
        &mut 0,
        &data,
        &mut HashMap::new(),
    );
    ctx.end_pass().textures_delta.clear();
    assert_eq!(open, result.outcome == PaletteOutcome::StillOpen);
    result
}

#[test]
fn palette_outcome_closed_when_not_open() {
    let ctx = egui::Context::default();
    assert_eq!(
        palette_frame(&ctx, false, None).outcome,
        PaletteOutcome::Closed
    );
}

#[test]
fn palette_outcome_cancelled_on_escape() {
    let ctx = egui::Context::default();
    let result = palette_frame(&ctx, true, Some(egui::Key::Escape));
    assert_eq!(result.outcome, PaletteOutcome::Cancelled);
    assert!(result.actions.is_empty());
    assert!(ctx
        .data(|d| d.get_temp::<bool>(egui::Id::unique("krono_palette_cancelled")))
        .is_none());
    assert_eq!(
        palette_frame(&ctx, false, None).outcome,
        PaletteOutcome::Closed
    );
}

#[test]
fn palette_outcome_executed_on_shift_enter_create() {
    let result = palette_frame(&egui::Context::default(), true, Some(egui::Key::Enter));
    assert_eq!(result.outcome, PaletteOutcome::Executed);
    assert!(
        matches!(result.actions.as_slice(), [UiAction::Note(NoteAction::OpenOrCreateWikilink(title))] if title == "Fresh")
    );
}

#[test]
fn parse_palette_mode_recognizes_commands_headings_quick_task_and_default() {
    assert_eq!(
        parse_palette_mode("> split"),
        PaletteMode::Commands("split")
    );
    assert_eq!(
        parse_palette_mode(" :theme"),
        PaletteMode::Commands("theme")
    );
    assert_eq!(parse_palette_mode("@Итоги"), PaletteMode::Headings("Итоги"));
    assert_eq!(
        parse_palette_mode("+ Купить молоко"),
        PaletteMode::QuickTask("Купить молоко")
    );
    assert_eq!(parse_palette_mode("+"), PaletteMode::QuickTask(""));
    assert_eq!(parse_palette_mode("#rust tag:work"), PaletteMode::All);
}

#[test]
fn filter_headings_matches_cyrillic_and_ascii_case_insensitively() {
    let headings = vec![
        Heading {
            level: 1,
            text: "Архитектура Krono".into(),
            line: 0,
        },
        Heading {
            level: 2,
            text: "План релиза".into(),
            line: 5,
        },
    ];
    assert_eq!(filter_headings(&headings, "").len(), 2);
    let ru = filter_headings(&headings, "релиз");
    assert_eq!(ru.len(), 1);
    assert_eq!(ru[0].line, 5);
    let en = filter_headings(&headings, "krono");
    assert_eq!(en.len(), 1);
    assert_eq!(en[0].line, 0);
}

#[test]
fn char_offset_of_line_handles_utf8_and_bounds_safely() {
    let body = "Привет\nМир\nТретья";
    assert_eq!(char_offset_of_line(body, 0), 0);
    assert_eq!(char_offset_of_line(body, 1), 7);
    assert_eq!(char_offset_of_line(body, 2), 11);
    assert_eq!(char_offset_of_line(body, 99), body.chars().count());
}
