// krono_desktop 的 ui__settings__widgets 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/settings/widgets.rs (mod tests)

use super::*;
use crate::i18n::{strings, Lang};

#[test]
fn settings_controls_are_ltr_and_fit() {
    use crate::config::AccentPreset;
    use crate::ui::components::{primary_button, secondary_button};
    use crate::ui::icons::Icon;
    for lang in [Lang::Ru, Lang::En] {
        let s = strings(lang);
        let ctx = egui::Context::default();
        crate::ui::theme::setup_fonts(&ctx);
        let cfg = crate::config::AppConfig::default();
        let p = ThemePalette::for_preset(cfg.theme, cfg.accent);
        for width in [760.0, 360.0] {
            for clear in [false, true, true] {
                let mut rows = Vec::new();
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    rows.clear();
                    ui.set_width(width);
                    let right = ui.max_rect().right();
                    for (title, labels, reserve) in [
                        (
                            s.settings_ui_zoom,
                            vec!["−", "100%", "+", s.settings_ui_zoom_reset],
                            210.0,
                        ),
                        ("FPS", vec!["VSync", "144 Hz", "240 Hz", "Uncapped"], 300.0),
                        (
                            s.settings_bg_art_blur_radius,
                            vec!["slider", "7.0 px"],
                            210.0,
                        ),
                        (s.bg_custom_blur, vec!["slider", "5.0 px"], 210.0),
                        (s.settings_bg_art_opacity, vec!["slider", "50%"], 210.0),
                        (
                            s.settings_zen_goal,
                            vec!["drag", "300", "500", "1000"],
                            210.0,
                        ),
                        (s.settings_accent_heading, vec!["swatch"; 9], 280.0),
                        (
                            s.bg_custom_title,
                            if clear {
                                vec![s.bg_custom_replace, s.bg_custom_clear]
                            } else {
                                vec![s.bg_custom_choose]
                            },
                            210.0,
                        ),
                    ] {
                        let mut rects = Vec::new();
                        setting_row(ui, &p, title, s.settings_accent_desc, reserve, |ui| {
                            ui.spacing_mut().item_spacing.x =
                                if title == "FPS" { 4.0 } else { 6.0 };
                            ui.spacing_mut().slider_width = 140.0;
                            let mut value = 500;
                            for label in labels {
                                let resp = match label {
                                    "slider" => ui.add(
                                        egui::Slider::new(&mut value, 0..=1000).show_value(false),
                                    ),
                                    "drag" => ui.add(egui::DragValue::new(&mut value)),
                                    "swatch" => super::super::appearance::accent_swatch_button(
                                        ui,
                                        &p,
                                        lang,
                                        AccentPreset::ALL[rects.len()],
                                        rects.is_empty(),
                                    ),
                                    "100%" | "50%" | "7.0 px" | "5.0 px" => ui.label(label),
                                    "300" | "500" | "1000" => ui.small_button(label),
                                    "VSync" => primary_button(ui, &p, None, label, false),
                                    _ if title == s.bg_custom_title => secondary_button(
                                        ui,
                                        &p,
                                        Some(if label == s.bg_custom_clear {
                                            Icon::Close
                                        } else {
                                            Icon::Image
                                        }),
                                        label,
                                    ),
                                    _ => secondary_button(ui, &p, None, label),
                                };
                                rects.push(resp.rect);
                            }
                        });
                        rows.push((title, rects, right, reserve));
                    }
                });
                output.textures_delta.clear();
                for (title, rects, right, reserve) in rows {
                    assert!(
                        rects.iter().all(|r| r.right() <= right + 1.0),
                        "{title}: {rects:?}"
                    );
                    for pair in rects.windows(2) {
                        let (a, b) = (pair[0], pair[1]);
                        if b.top() >= a.bottom() {
                            assert!(width == 360.0 && b.top() > a.top(), "{title}: {rects:?}");
                        } else {
                            assert!(
                                b.left() > a.left() && b.left() >= a.right(),
                                "{title}: {rects:?}"
                            );
                        }
                    }
                    let end = rects.last().unwrap().right();
                    assert!(end <= right + 1.0, "{title}: {end} > {right}");
                    if width > 500.0 {
                        assert!(end >= right - 2.0, "{title}: {end} < {right}");
                        assert!(rects[0].left() >= right - reserve - 1.0);
                    }
                }
            }
        }
    }
}

#[test]
fn settings_search_finds_ru_and_en_entries() {
    for lang in [Lang::Ru, Lang::En] {
        let catalog = settings_search_catalog(strings(lang));
        for query in [
            "liquid glass",
            "стиль",
            "всплывающая",
            "пространства",
            "switcher",
        ] {
            assert!(!filter_settings_catalog(&catalog, query).is_empty());
        }
    }
    let ru = strings(Lang::Ru);
    let cat_ru = settings_search_catalog(ru);
    let hits_ru = filter_settings_catalog(&cat_ru, "шифр");
    assert!(!hits_ru.is_empty());
    assert_eq!(cat_ru[hits_ru[0]].tab, SettingsTab::Storage);

    let en = strings(Lang::En);
    let cat_en = settings_search_catalog(en);
    let hits_en = filter_settings_catalog(&cat_en, "update");
    assert!(!hits_en.is_empty());
    assert_eq!(cat_en[hits_en[0]].tab, SettingsTab::About);
}
