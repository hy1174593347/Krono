// Auto-moved from krono-desktop/src/ui/settings/help.rs (stray #[test])
use super::*;

#[test]
fn cheatsheet_closes_on_escape() {
    let ctx = egui::Context::default();
    crate::ui::theme::setup_fonts(&ctx);
    let cfg = AppConfig::default();
    let p = ThemePalette::for_preset(cfg.theme, cfg.accent);
    let mut open = true;
    for escape in [false, true] {
        let mut raw = egui::RawInput::default();
        if escape {
            raw.events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let mut output = ctx.run_ui(raw, |ui| {
            render_markdown_cheatsheet_modal(ui.ctx(), &p, &cfg, &mut open, &mut Vec::new())
        });
        output.textures_delta.clear();
        assert_eq!(open, !escape);
        assert!(!output.shapes.is_empty());
    }
}
