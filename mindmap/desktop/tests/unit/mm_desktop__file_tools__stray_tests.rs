// Auto-moved from mindmap/desktop/src/file_tools.rs (stray #[test])
use super::*;

#[test]
fn large_map_preview_preserves_copy_size() {
    for (size, expected) in [([70, 42], [10, 6]), ([1, 40], [1, 10]), ([7, 7], [7, 7])] {
        let img = egui::ColorImage::filled(size, egui::Color32::BLUE);
        let preview = shot_preview(&img, 10);
        // egui 0.37 的 ColorImage 用公开字段 size/pixels（0.38 才有 resolution()/pixels()）。
        assert_eq!(preview.size, expected);
        assert_eq!(preview.pixels.len(), expected[0] * expected[1]);
        assert_eq!(img.size, size);
    }
}
