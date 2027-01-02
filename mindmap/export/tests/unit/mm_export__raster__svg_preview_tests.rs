// mm_export 的 raster 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/export/src/raster.rs (mod svg_preview_tests)

use super::*;

#[test]
fn unsupported_and_oversized_svg_resources_are_rejected() {
    for body in [
        r#"<image href="outside.png"/>"#,
        r#"<image href="data:image/png;base64,AAAA"/>"#,
        r#"<use href="file:///external.svg"/>"#,
        "<filter/>",
        "<script/>",
    ] {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">{body}</svg>"#
        );
        assert!(svg_preview_png(svg.as_bytes()).is_err());
    }
    assert!(
        svg_preview_png(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="999999" height="999999"/>"#
        )
        .is_err()
    );
    assert!(svg_preview_png(&vec![0; 2 * 1024 * 1024 + 1]).is_err());
}

#[test]
fn picture_kind_and_size_come_from_the_content() {
    let svg = br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="64px" height="48px"/>"#;
    assert_eq!(image_natural_size(svg), Some((64.0, 48.0)));
    let boxed = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"/>"#;
    assert_eq!(image_natural_size(boxed), Some((30.0, 20.0)));
    let png = svg_preview_png(svg).unwrap();
    assert_eq!(image_natural_size(&png), Some((256.0, 192.0)));
    assert_eq!(image_natural_size(b"not an image"), None);
    assert!(looks_like_svg(svg) && !looks_like_svg(&png));
}
