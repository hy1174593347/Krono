// krono_desktop 的 ui__sidebar__tree 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/sidebar/tree.rs (mod tests)

use super::*;

#[test]
fn folder_key_ci_merges_case_and_cyrillic_nfd_variants() {
    let mut root = IdxFolderNode::default();
    ensure_idx_folder(&mut root, "английский");
    ensure_idx_folder(&mut root, "Английский");
    ensure_idx_folder(&mut root, "англии\u{0306}ский");
    assert_eq!(root.subfolders.len(), 1);
    assert!(root.subfolders.contains_key("английский"));
}

#[test]
fn drop_zone_and_move_guards_work_accurately() {
    assert_eq!(
        classify_drop_zone(102.0, 100.0, 128.0, true),
        FolderDropZone::Before
    );
    assert_eq!(
        classify_drop_zone(114.0, 100.0, 128.0, true),
        FolderDropZone::After
    );
    assert_eq!(
        classify_drop_zone(126.0, 100.0, 128.0, true),
        FolderDropZone::After
    );
    assert_eq!(
        classify_drop_zone(102.0, 100.0, 128.0, false),
        FolderDropZone::Before
    );

    assert!(!is_folder_move_allowed("a", "a"));
    assert!(!is_folder_move_allowed("a", "a/b"));
    assert!(!is_folder_move_allowed("a/b", "a"));
    assert!(!is_folder_move_allowed("a", ""));
    assert!(is_folder_move_allowed("a/b", ""));
    assert!(is_folder_move_allowed("a", "c"));
    assert!(is_folder_move_allowed("a/b", "c/d"));

    // Daily system folder and its children cannot be moved or targeted
    assert!(!is_folder_move_allowed("daily", "other"));
    assert!(!is_folder_move_allowed("daily/2026", ""));
    assert!(!is_folder_move_allowed("other", "daily"));
    assert!(!is_folder_move_allowed("other", "daily/2026"));

    let geoms = vec![
        FolderRowGeom {
            parent_prefix: String::new(),
            folder_path: "a".into(),
            is_pinned: false,
            is_daily_inner: false,
            is_open: false,
            rect: Rect::from_min_max(egui::pos2(0.0, 100.0), egui::pos2(200.0, 125.0)),
        },
        FolderRowGeom {
            parent_prefix: "a".into(),
            folder_path: "a/sub".into(),
            is_pinned: false,
            is_daily_inner: false,
            is_open: false,
            rect: Rect::from_min_max(egui::pos2(0.0, 130.0), egui::pos2(200.0, 155.0)),
        },
    ];
    // Dragging root folder over a nested folder must not nest it
    assert!(resolve_folder_drop_target(140.0, "b", "", false, &geoms).is_none());
    // Dragging root folder over a pinned/unpinned sibling only reorders Before/After
    let sib_hit = resolve_folder_drop_target(110.0, "b", "", false, &geoms);
    assert!(matches!(
        sib_hit,
        Some((ref p, FolderDropZone::Before, _, _)) if p == "a"
    ));
}

#[test]
fn compute_reordered_siblings_avoids_off_by_one_down_and_up() {
    let sibs = vec!["a".into(), "b".into(), "c".into(), "d".into()];
    assert_eq!(
        compute_reordered_siblings(&sibs, "a", "c", FolderDropZone::After),
        Some(vec!["b".into(), "c".into(), "a".into(), "d".into()])
    );
    assert_eq!(
        compute_reordered_siblings(&sibs, "a", "c", FolderDropZone::Before),
        Some(vec!["b".into(), "a".into(), "c".into(), "d".into()])
    );
    assert_eq!(
        compute_reordered_siblings(&sibs, "d", "b", FolderDropZone::Before),
        Some(vec!["a".into(), "d".into(), "b".into(), "c".into()])
    );

    let geoms = vec![
        FolderRowGeom {
            parent_prefix: String::new(),
            folder_path: "a".into(),
            is_pinned: false,
            is_daily_inner: false,
            is_open: false,
            rect: Rect::from_min_max(egui::pos2(0.0, 100.0), egui::pos2(200.0, 125.0)),
        },
        FolderRowGeom {
            parent_prefix: String::new(),
            folder_path: "b".into(),
            is_pinned: false,
            is_daily_inner: false,
            is_open: false,
            rect: Rect::from_min_max(egui::pos2(0.0, 130.0), egui::pos2(200.0, 155.0)),
        },
    ];
    // Pointer in 5px gap between "a" and "b" snaps cleanly without dropping target
    let gap_hit = resolve_folder_drop_target(127.0, "c", "", false, &geoms);
    assert!(gap_hit.is_some());
}
