// Auto-moved from krono-desktop/src/ui/icons.rs (stray #[test])
use super::*;

#[test]
fn window_icon_has_separated_ivory_strokes() {
    let icon = build_window_icon();
    assert_eq!((icon.width, icon.height, icon.rgba.len()), (32, 32, 4096));
    let pixel = |x: usize, y: usize| &icon.rgba[4 * (y * 32 + x)..4 * (y * 32 + x + 1)];
    for (x, y) in [(9, 14), (18, 10), (19, 21)] {
        assert_eq!(pixel(x, y), [239, 236, 226, 255]);
    }
    for (x, y) in [(4, 14), (12, 14), (16, 16)] {
        assert_eq!(pixel(x, y), [18, 20, 23, 255]);
    }
    assert_eq!(pixel(0, 0)[3], 0);
}
