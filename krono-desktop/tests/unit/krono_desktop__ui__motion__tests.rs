// krono_desktop 的 ui__motion 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/motion.rs (mod tests)

use super::*;

#[test]
fn easing_and_color_interpolation_work_cleanly() {
    assert!((ease_in_out_cubic(0.0) - 0.0).abs() < 1e-6);
    assert!((ease_in_out_cubic(0.5) - 0.5).abs() < 1e-6);
    assert!((ease_in_out_cubic(1.0) - 1.0).abs() < 1e-6);

    assert!((ease_out_back(0.0) - 0.0).abs() < 1e-6);
    assert!(ease_out_back(0.65) > 1.0);
    assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);

    let opaque_a = Color32::from_rgb(10, 20, 30);
    let opaque_b = Color32::from_rgb(110, 120, 130);
    assert_eq!(lerp_color(opaque_a, opaque_b, 0.0), opaque_a);
    assert_eq!(lerp_color(opaque_a, opaque_b, 1.0), opaque_b);
    assert_eq!(
        lerp_color(opaque_a, opaque_b, 0.5),
        Color32::from_rgb(60, 70, 80)
    );

    let semi_a = Color32::from_rgba_unmultiplied(200, 100, 50, 40);
    let semi_b = Color32::from_rgba_unmultiplied(200, 100, 50, 240);
    assert_eq!(lerp_color(semi_a, semi_b, 0.5).a(), 140);

    let faded = with_alpha(opaque_b, 0.5);
    assert_eq!(faded.a(), 128);
}
