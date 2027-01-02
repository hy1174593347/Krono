// krono_desktop 的 config 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/config.rs (mod tests)

use super::*;

#[test]
fn material_and_editor_preferences_roundtrip() {
    use EditorModeSwitcherStyle::*;
    use EditorToolbarMode::*;
    let mut cfg = AppConfig::default();
    assert!(!cfg.sidebar_show_system_folders);
    assert_eq!(cfg.editor_mode_switcher_style, CompactDropdown);
    cfg.accent = AccentPreset::WarmIvory;
    for surface in SurfaceStyle::ALL {
        cfg.set_surface_style(surface);
        for mode in [FloatingOnSelection, QuietStatic, Hidden] {
            cfg.set_editor_toolbar_mode(mode);
            for switcher in [CompactDropdown, IconOnly, FullLabels] {
                cfg.editor_mode_switcher_style = switcher;
                let copy: AppConfig =
                    serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
                assert_eq!(copy.surface_style, Some(surface));
                assert_eq!(copy.bg_art_settings().surface_style, surface);
                assert_eq!(copy.glass_ui_enabled, surface == SurfaceStyle::LiquidGlass);
                assert_eq!(copy.editor_toolbar_mode, Some(mode));
                assert_eq!(copy.md_show_toolbar, mode != Hidden);
                assert_eq!(copy.editor_mode_switcher_style, switcher);
                assert_eq!(copy.accent, AccentPreset::WarmIvory);
            }
        }
    }
}

#[test]
fn migrate_legacy_surface_and_toolbar() {
    let path = std::env::temp_dir().join(format!("krono_legacy_ui_{}.json", std::process::id()));
    for enabled in [false, true] {
        std::fs::write(
            &path,
            serde_json::json!({"glass_ui_enabled": enabled, "md_show_toolbar": enabled})
                .to_string(),
        )
        .unwrap();
        let (cfg, existed) = AppConfig::load_from_path(&path);
        assert!(existed && !cfg.sidebar_show_system_folders);
        assert_eq!(
            cfg.surface_style,
            Some(if enabled {
                SurfaceStyle::LiquidGlass
            } else {
                SurfaceStyle::MatteEditorial
            })
        );
        assert_eq!(
            cfg.editor_toolbar_mode,
            Some(if enabled {
                EditorToolbarMode::FloatingOnSelection
            } else {
                EditorToolbarMode::Hidden
            })
        );
        assert_eq!(
            cfg.editor_mode_switcher_style,
            EditorModeSwitcherStyle::CompactDropdown
        );
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn normalizes_github_repo_formats() {
    assert_eq!(
        normalize_github_repo("alice/krono-vault"),
        Some(("alice".into(), "krono-vault".into()))
    );
    assert_eq!(
        normalize_github_repo("https://github.com/alice/krono-vault.git/"),
        Some(("alice".into(), "krono-vault".into()))
    );
    assert_eq!(normalize_github_repo("invalid"), None);
    assert_eq!(normalize_github_repo("a/b/c"), None);
}

#[test]
fn migrates_legacy_dark_light_config() {
    let dark_cfg: AppConfig = serde_json::from_str(r#"{"theme":"Dark"}"#).unwrap();
    assert_eq!(dark_cfg.theme, ThemePreset::Graphite);

    let light_cfg: AppConfig = serde_json::from_str(r#"{"theme":"Light"}"#).unwrap();
    assert_eq!(light_cfg.theme, ThemePreset::Paper);
    assert!(light_cfg.md_slash_menu);
    assert!(light_cfg.md_wikilink_autocomplete);
    assert!(light_cfg.md_auto_lists);
    assert!(light_cfg.md_auto_pairs);
    assert!(light_cfg.md_show_toolbar);
    assert_eq!(light_cfg.md_slash_trigger, SlashTrigger::Slash);
    assert!(!light_cfg.calendar_open);
    assert!(light_cfg.custom_slash_snippets.is_empty());
}

#[test]
fn never_serializes_github_token_in_plaintext() {
    let mut cfg: AppConfig =
        serde_json::from_str(r#"{"github_repo":"alice/krono","github_token":"ghp_legacy_secret"}"#)
            .unwrap();
    assert_eq!(cfg.legacy_github_token, "ghp_legacy_secret");
    let serialized = serde_json::to_string(&cfg).unwrap();
    assert!(!serialized.contains("ghp_legacy_secret"));
    assert!(!serialized.contains("github_token"));
    cfg.legacy_github_token.clear();
    assert!(!cfg.is_github_configured(false));
    assert!(cfg.is_github_configured(true));
}

#[test]
fn chronos_theme_and_bg_art_defaults_clamp() {
    assert!(ThemePreset::Chronos.is_dark());
    let mut cfg = AppConfig::default();
    assert!(cfg.bg_art_enabled);
    assert_eq!(cfg.bg_art_scope, BgArtScope::Everywhere);
    assert!(!cfg.bg_art_blur_enabled);
    assert!(cfg.glass_ui_enabled);
    cfg.bg_art_opacity = 5.0;
    cfg.bg_art_blur_radius = 99.0;
    let bg = cfg.bg_art_settings();
    assert!(bg.glass_ui);
    assert!((bg.opacity - 1.00).abs() < 1e-5);
    assert!((bg.blur_radius - 14.0).abs() < 1e-5);

    cfg.bg_art_opacity = 0.0;
    cfg.bg_art_blur_radius = -2.0;
    let bg_min = cfg.bg_art_settings();
    assert!((bg_min.opacity - 0.05).abs() < 1e-5);
    assert!((bg_min.blur_radius - 0.0).abs() < 1e-5);
}

#[test]
fn storyboard_space_disabled_by_default() {
    let cfg = AppConfig::default();
    assert!(!cfg.show_module_storyboard);
    let legacy: AppConfig = serde_json::from_str("{}").unwrap();
    assert!(!legacy.show_module_storyboard);
}

#[test]
fn migrates_legacy_bg_art_enabled_to_chronos_or_none() {
    let enabled_cfg: AppConfig = serde_json::from_str(r#"{"bg_art_enabled": true}"#).unwrap();
    assert_eq!(enabled_cfg.effective_bg_art_preset(), BgArtPreset::Chronos);

    let disabled_cfg: AppConfig = serde_json::from_str(r#"{"bg_art_enabled": false}"#).unwrap();
    assert_eq!(disabled_cfg.effective_bg_art_preset(), BgArtPreset::None);

    let explicit_cfg: AppConfig =
        serde_json::from_str(r#"{"bg_art_enabled": false, "bg_art_preset": "astrolabe"}"#).unwrap();
    assert_eq!(
        explicit_cfg.effective_bg_art_preset(),
        BgArtPreset::Astrolabe
    );
}

#[test]
fn vault_ui_state_roundtrip_and_missing_defaults() {
    let dir = std::env::temp_dir().join(format!("krono_ui_state_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    assert_eq!(VaultUiState::load(&dir), VaultUiState::default());

    let mut st = VaultUiState::default();
    st.sidebar.active_tags = vec!["krono".into(), "работа".into()];
    st.sidebar.tag_mode = crate::ui::TagFilterMode::All;
    st.table.filter_query = "задача".into();
    st.table.status_filter = Some("in_progress".into());
    st.board_sort = crate::ui::BoardSort::TitleAsc;
    st.collections.insert(
        "projects/roadmap.board.json".into(),
        CollectionFilterState {
            active_view: Some(krono_core::collection::CollectionViewKind::Table),
            filter_query: "релиз".into(),
            date_filter: krono_core::collection::DateFilterPreset::Next7Days,
            tag_filter: Some("v0.3".into()),
            select_filter: Some(("status".into(), "doing".into())),
            min_number_filter: Some(("score".into(), 5)),
            genre_filter: None,
            media_category_filter: Some("movie".into()),
            active_saved_view_id: Some("sv-1".into()),
            sort: Some(("title".into(), true)),
        },
    );

    st.save(&dir).unwrap();
    let loaded = VaultUiState::load(&dir);
    assert_eq!(loaded, st);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_file_atomic_creates_replaces_and_cleans_temp() {
    let dir = std::env::temp_dir().join(format!("krono_atomic_write_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let target = dir.join("note.md");
    write_file_atomic(&target, b"v1").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"v1");

    write_file_atomic(&target, b"v2-updated").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"v2-updated");

    let blocker_dir = dir.join("dir_target");
    std::fs::create_dir_all(&blocker_dir).unwrap();
    assert!(write_file_atomic(&blocker_dir, b"fail").is_err());

    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".krono.tmp"))
        .collect();
    assert!(leftovers.is_empty(), "leftover temp files: {leftovers:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_from_path_backs_up_corrupt_config_json() {
    let dir = std::env::temp_dir().join(format!("krono_cfg_bak_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("config.json");
    std::fs::write(&cfg_path, "{ broken").unwrap();

    let (_cfg, existed) = AppConfig::load_from_path(&cfg_path);
    assert!(!existed);
    let bak = std::fs::read_to_string(dir.join("config.json.bak"))
        .expect("corrupt config.json must be backed up to config.json.bak");
    assert_eq!(bak, "{ broken");

    let _ = std::fs::remove_dir_all(&dir);
}
