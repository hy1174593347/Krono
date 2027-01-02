// krono_desktop 的 ui__empty_state 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/empty_state.rs (mod tests)

use super::*;

#[test]
fn empty_only_keeps_wallpaper_out_of_chrome() {
    let mut settings = crate::config::BgArtSettings {
        glass_ui: true,
        enabled: true,
        scope: BgArtScope::EmptyOnly,
        ..Default::default()
    };
    assert_eq!(chrome_scrim(&settings, true), None);
    settings.scope = BgArtScope::Everywhere;
    assert_eq!(chrome_scrim(&settings, true), Some(0.42));
    assert_eq!(chrome_scrim(&settings, false), Some(0.54));
    settings.enabled = false;
    assert_eq!(chrome_scrim(&settings, true), None);
}

#[test]
fn rounded_sheen_mesh_generates_valid_triangles_and_uvs() {
    let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(220.0, 120.0));
    let mesh = build_top_sheen_mesh(rect, CornerRadius::same(12), Color32::WHITE);
    assert!(!mesh.vertices.is_empty());
    assert!(!mesh.indices.is_empty());
    assert_eq!(mesh.indices.len() % 3, 0);
    for &idx in &mesh.indices {
        assert!((idx as usize) < mesh.vertices.len());
    }
    for v in &mesh.vertices {
        assert!(v.uv.x >= 0.0 && v.uv.x <= 1.0);
        assert!(v.uv.y >= 0.0 && v.uv.y <= 1.0);
        assert!(!v.pos.x.is_nan() && !v.pos.y.is_nan());
    }
}

#[test]
fn top_specular_glint_skips_tiny_rects_and_builds_for_normal() {
    let tiny = Rect::from_min_size(pos2(0.0, 0.0), vec2(8.0, 20.0));
    assert!(build_top_specular_glint(tiny, CornerRadius::same(6), Color32::WHITE).is_none());

    let normal = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 60.0));
    let mesh = build_top_specular_glint(normal, CornerRadius::same(10), Color32::WHITE)
        .expect("normal rect should produce specular glint mesh");
    assert_eq!(mesh.vertices.len(), 8);
    assert_eq!(mesh.indices.len(), 18);
}
