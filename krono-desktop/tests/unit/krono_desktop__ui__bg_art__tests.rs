// krono_desktop 的 ui__bg_art 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/bg_art.rs (mod tests)

use super::*;

#[test]
fn active_glass_preserves_visible_engraving() {
    let settings = BgArtSettings {
        preset: BgArtPreset::Chronos,
        opacity: 0.28,
        ..Default::default()
    };
    for (dark, expected) in [(true, 0.1092), (false, 0.048384)] {
        let visible = frosted_alpha(&settings, dark, 1.0) * (1.0 - glass_canvas_scrim(dark, true));
        assert!((visible - expected).abs() < 0.0001);
    }
}

#[test]
fn luminance_to_alpha_maps_floor_and_ceiling() {
    assert_eq!(luminance_to_alpha(0), 0);
    assert_eq!(luminance_to_alpha(16), 0);
    assert!(luminance_to_alpha(17) <= 2);
    assert_eq!(luminance_to_alpha(235), 255);
    assert_eq!(luminance_to_alpha(255), 255);
    assert!(luminance_to_alpha(64) < luminance_to_alpha(128));
}

#[test]
fn all_embedded_presets_decode_cleanly() {
    for preset in BgArtPreset::GALLERY {
        if !preset.is_active() {
            continue;
        }
        let mask = get_mask(preset).expect("embedded preset should decode");
        assert!(mask.full_w >= 400 && mask.full_h >= 200);
        assert!(mask.blur_w.max(mask.blur_h) <= 640);
        assert!(mask.full_alpha.contains(&0));
        assert!(mask.full_alpha.iter().any(|&a| a > 40));
        let img = alpha_to_color_image(2, 1, &[0, 200]);
        assert_eq!(img.pixels[0].a(), 0);
        assert!(img
            .pixels
            .iter()
            .all(|c| c.r() == c.a() && c.g() == c.a() && c.b() == c.a()));
    }
}

#[test]
fn box_blur_3pass_softens_impulse_and_preserves_bounds() {
    let mut src = vec![0u8; 15 * 15];
    src[7 * 15 + 7] = 255;
    let out = box_blur_alpha_3pass(&src, 15, 15, 2);
    assert!(out[7 * 15 + 7] < 255 && out[7 * 15 + 7] > 0 && out[7 * 15 + 8] > 0);
    assert_eq!(out[0], 0);
}

#[test]
fn aspect_fill_uv_handles_wide_and_tall_boxes() {
    let wide = aspect_fill_uv_biased([1600, 900], vec2(1200.0, 400.0), 0.5);
    assert!(wide.min.y > 0.0 && wide.max.y < 1.0);
    let tall = aspect_fill_uv_biased([1600, 900], vec2(400.0, 900.0), 0.5);
    assert!(tall.min.x > 0.0 && tall.max.x < 1.0);
}

#[test]
fn custom_bg_missing_file_returns_err_without_panic() {
    let key = BgJobKey {
        preset: BgArtPreset::Custom,
        blur_tenths: 40,
        custom_path: Some("Z:/no_such_dir_krono_test/missing_bg.png".into()),
        desat: false,
    };
    let mut cache = None;
    assert!(build_bg_color_image(&key, false, &mut cache).is_err());
}

#[test]
fn custom_bg_downscales_oversized_image_to_1920() {
    let img = image::DynamicImage::new_rgba8(2400, 1200);
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    let src = decode_custom_source_bytes(buf.get_ref()).unwrap();
    let decoded = render_custom_source(&src, 0.0, false);
    assert_eq!(decoded.size, [1920, 960]);
}
