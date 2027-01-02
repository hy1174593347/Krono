// krono_desktop 的 ui__image_cache 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/image_cache.rs (mod tests)

use super::*;

#[test]
fn lru_eviction_enforces_vram_budget_and_preserves_pinned_entries() {
    let mut cache = ImageTextureCache::default();
    cache.insert_entry(
        ("pinned.png".into(), ImageProfile::Full),
        CachedImage {
            modified: 1,
            size: 10,
            demo_pinned: true,
            texture: None,
            size_px: [100, 100],
            vram_bytes: 500,
            last_used_tick: 1,
            last_checked: Instant::now(),
            checked_epoch: 0,
        },
    );
    cache.insert_entry(
        ("old.png".into(), ImageProfile::Thumb),
        CachedImage {
            modified: 1,
            size: 10,
            demo_pinned: false,
            texture: None,
            size_px: [100, 100],
            vram_bytes: 600,
            last_used_tick: 2,
            last_checked: Instant::now(),
            checked_epoch: 0,
        },
    );
    cache.insert_entry(
        ("fresh.png".into(), ImageProfile::Thumb),
        CachedImage {
            modified: 1,
            size: 10,
            demo_pinned: false,
            texture: None,
            size_px: [100, 100],
            vram_bytes: 400,
            last_used_tick: 10,
            last_checked: Instant::now(),
            checked_epoch: 0,
        },
    );

    cache.evict_lru_to_budget(1000);
    assert!(cache.total_vram_bytes <= 1000);
    assert!(cache
        .entries
        .contains_key(&("pinned.png".into(), ImageProfile::Full)));
    assert!(!cache
        .entries
        .contains_key(&("old.png".into(), ImageProfile::Thumb)));
    assert!(cache
        .entries
        .contains_key(&("fresh.png".into(), ImageProfile::Thumb)));
}

#[test]
fn invalidate_stat_checks_bumps_epoch() {
    let mut cache = ImageTextureCache::default();
    assert_eq!(cache.stat_epoch, 0);
    cache.invalidate_stat_checks();
    assert_eq!(cache.stat_epoch, 1);
}

#[test]
fn evict_lru_bounds_zero_byte_failed_entries() {
    let mut cache = ImageTextureCache::default();
    for i in 0..=MAX_IMAGE_ENTRIES {
        cache.insert_entry(
            (format!("broken_{i}.png"), ImageProfile::Full),
            CachedImage {
                modified: 1,
                size: 10,
                demo_pinned: false,
                texture: None,
                size_px: [0, 0],
                vram_bytes: 0,
                last_used_tick: i as u64,
                last_checked: Instant::now(),
                checked_epoch: 0,
            },
        );
    }
    cache.evict_lru_to_budget(MAX_IMAGE_VRAM_BYTES);
    assert_eq!(cache.entries.len(), MAX_IMAGE_ENTRIES);
    assert!(!cache
        .entries
        .contains_key(&("broken_0.png".into(), ImageProfile::Full)));
}

#[test]
fn missing_result_caches_negative_entry_until_epoch_changes() {
    let ctx = egui::Context::default();
    let mut cache = ImageTextureCache::default();
    let key = ("assets/missing.png".to_string(), ImageProfile::Thumb);
    cache.in_flight.insert(key.clone());
    cache
        .pending_decoded
        .push_back(DecodeResult::Missing { key: key.clone() });
    cache.drain_decoded(&ctx);

    let entry = cache
        .entries
        .get(&key)
        .expect("missing asset should be negatively cached");
    assert!(entry.texture.is_none());
    assert_eq!(entry.checked_epoch, cache.stat_epoch);

    let dir = std::env::temp_dir();
    assert!(cache
        .get_or_load_with_profile(&ctx, &dir, "assets/missing.png", ImageProfile::Thumb)
        .is_none());
    assert!(
        !cache.in_flight.contains(&key),
        "cached Missing entry must not re-enqueue stat/decode before epoch change"
    );
}
