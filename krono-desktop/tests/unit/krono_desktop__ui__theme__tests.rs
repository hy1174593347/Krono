// krono_desktop 的 ui__theme 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/theme.rs (mod tests)

use super::*;

#[test]
fn bundled_fonts_and_all_themes_load_cleanly() {
    let ctx = egui::Context::default();
    setup_fonts(&ctx);
    for preset in ThemePreset::ALL {
        for accent in AccentPreset::ALL {
            apply_theme(&ctx, preset, accent);
            let p = ThemePalette::for_preset(preset, accent);
            assert_eq!(p.is_dark, preset.is_dark());
        }
    }
}

#[test]
fn interpolates_palettes_cleanly() {
    let a = ThemePalette::for_preset(ThemePreset::Graphite, AccentPreset::SteelBlue);
    let b = ThemePalette::for_preset(ThemePreset::Paper, AccentPreset::Sage);
    let p0 = ThemePalette::lerp(&a, &b, 0.0);
    let p5 = ThemePalette::lerp(&a, &b, 0.5);
    let p1 = ThemePalette::lerp(&a, &b, 1.0);
    assert!(p0.is_dark);
    assert_eq!(p0.bg_canvas, a.bg_canvas);
    assert!(!p5.is_dark);
    assert_ne!(p5.bg_canvas, a.bg_canvas);
    assert_ne!(p5.bg_canvas, b.bg_canvas);
    assert_eq!(p1.bg_canvas, b.bg_canvas);
}

fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn palette_disables_scroll_fade() {
    let ctx = egui::Context::default();
    let p = ThemePalette::for_preset(ThemePreset::Graphite, AccentPreset::SteelBlue);
    apply_palette(&ctx, &p);
    assert_eq!(ctx.global_style().spacing.scroll.fade.strength, 0.0);
}

#[test]
fn all_themes_meet_wcag_aa_contrast() {
    for preset in ThemePreset::ALL {
        for surface in SurfaceStyle::ALL {
            for accent in AccentPreset::ALL {
                let p = ThemePalette::for_preset_styled(preset, accent, surface);
                for bg in [p.bg_canvas, p.bg_card] {
                    assert!(
                        contrast_ratio(p.text_secondary, bg) >= 6.0,
                        "{preset:?} {surface:?} secondary on {bg:?}"
                    );
                    assert!(
                        contrast_ratio(p.text_muted, bg) >= 4.5,
                        "{preset:?} {surface:?} muted on {bg:?}"
                    );
                    assert!(
                        contrast_ratio(p.text_primary, bg) > contrast_ratio(p.text_secondary, bg)
                    );
                    assert!(
                        contrast_ratio(p.text_secondary, bg) > contrast_ratio(p.text_muted, bg)
                    );
                }
                let cr_canvas = contrast_ratio(p.text_primary, p.bg_canvas);
                let cr_elevated = contrast_ratio(p.text_primary, p.bg_elevated);
                assert!(
                    cr_canvas >= 4.5,
                    "{preset:?} bg_canvas contrast {cr_canvas:.2} < 4.5"
                );
                assert!(
                    cr_elevated >= 4.5,
                    "{preset:?} {surface:?} {accent:?} bg_elevated contrast {cr_elevated:.2} < 4.5"
                );
            }
        }
    }
}
