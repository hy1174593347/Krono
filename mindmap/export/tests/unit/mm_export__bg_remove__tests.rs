// Auto-moved from mindmap/export/src/bg_remove.rs (mod tests)

use super::*;

#[test]
fn removes_solid_background_while_preserving_foreground_pixels() {
    // 白底 20x20 图，中心 8x8 为纯红方块
    let mut src = image::RgbaImage::from_pixel(20, 20, image::Rgba([255, 255, 255, 255]));
    for y in 6..14 {
        for x in 6..14 {
            src.put_pixel(x, y, image::Rgba([220, 30, 30, 255]));
        }
    }
    let mut png = Vec::new();
    assert!(
        image::DynamicImage::ImageRgba8(src)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .is_ok()
    );
    let res = remove_image_background(&png, 32);
    assert!(res.is_ok());
    if let Ok((out_png, w, h, transparent)) = res {
        assert_eq!((w, h), (20, 20));
        // 外围 400 - 64 = 336 像素应变为透明
        assert!(transparent >= 300, "透明像素数过少：{transparent}");
        let decoded = image::load_from_memory(&out_png).ok().map(|i| i.to_rgba8());
        assert!(decoded.is_some());
        if let Some(dec) = decoded {
            assert_eq!(dec.get_pixel(0, 0)[3], 0);
            assert_eq!(dec.get_pixel(10, 10)[3], 255);
            assert_eq!(dec.get_pixel(10, 10)[0], 220);
        }
    }
}
