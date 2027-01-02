// mm_desktop 的 image_loader 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/image_loader.rs (mod tests)

use super::*;

#[test]
fn side_buckets_round_up_to_powers_of_two_within_limits() {
    assert_eq!(side_for(10.0), MIN_SIDE);
    assert_eq!(side_for(129.0), 256);
    assert_eq!(side_for(256.0), 256);
    assert_eq!(side_for(100_000.0), MAX_SIDE);
}

#[test]
fn pictures_decode_in_the_background_and_reuse_the_nearest_side() {
    let mut png = Vec::new();
    let source = image::RgbaImage::from_pixel(1200, 900, image::Rgba([200, 20, 30, 255]));
    image::DynamicImage::ImageRgba8(source)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let ctx = egui::Context::default();
    let mut loader = ImageLoader::default();
    let read = |entry: &str| (entry == "resources/a.png").then(|| png.clone());
    let wait_for = |loader: &mut ImageLoader, side: u32| {
        let start = std::time::Instant::now();
        loop {
            loader.receive(&ctx);
            loader.want("resources/a.png", side);
            loader.want("resources/missing.png", side);
            loader.dispatch(&ctx, read);
            if loader.slots["resources/a.png"].sides.contains_key(&side) {
                return;
            }
            assert!(start.elapsed().as_secs() < 10, "后台解码没有完成");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    };
    // egui 0.37 的 TextureHandle 不暴露分辨率，改断言命中/复用的档位。
    let nearest_side = |loader: &ImageLoader, side: u32| -> Option<u32> {
        let slot = &loader.slots["resources/a.png"];
        slot.sides
            .range(side..)
            .next()
            .or_else(|| slot.sides.range(..side).next_back())
            .map(|(k, _)| *k)
    };
    wait_for(&mut loader, 256);
    assert_eq!(nearest_side(&loader, 256), Some(256));
    // 放大后要更清楚的一档，没到之前先用手上的 256 档。
    assert_eq!(nearest_side(&loader, 1024), Some(256));
    wait_for(&mut loader, 1024);
    assert_eq!(nearest_side(&loader, 1024), Some(1024));
    assert!(loader.slots["resources/missing.png"].failed);
    assert!(loader.best("resources/missing.png", 256).is_none());
    // 换文件后旧缓存作废。
    loader.reset();
    assert!(loader.best("resources/a.png", 256).is_none());
    assert_eq!(loader.texture_bytes(), 0);
}

#[test]
fn decoding_shrinks_large_pictures_to_the_requested_side() {
    let mut png = Vec::new();
    let source = image::RgbaImage::from_pixel(1600, 1200, image::Rgba([10, 20, 30, 255]));
    image::DynamicImage::ImageRgba8(source)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let small = decode(&png, 256).unwrap();
    assert_eq!(small.size, [256, 192]);
    let full = decode(&png, 2048).unwrap();
    assert_eq!(full.size, [1600, 1200]);
    assert!(decode(b"not an image", 256).is_none());
}
