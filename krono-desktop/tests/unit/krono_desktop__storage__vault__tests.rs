// krono_desktop 的 storage__vault 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/storage/vault.rs (mod tests)

use super::*;

#[test]
fn strict_walk_rejects_invalid_roots_and_lists_remaining_files() {
    let dir = std::env::temp_dir().join(format!("krono_strict_walk_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    assert!(list_vault_files_strict(&dir).is_err());
    fs::create_dir_all(&dir).unwrap();
    let leaf = dir.join("file.md");
    fs::write(&leaf, "text").unwrap();
    fs::write(dir.join("remaining.md"), "text").unwrap();
    assert!(list_vault_files_strict(&leaf).is_err());
    assert_eq!(list_vault_files_strict(&dir).unwrap().len(), 2);

    fs::remove_file(&leaf).unwrap();
    assert_eq!(
        file_mtime_and_size_strict(&leaf).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    let files = list_vault_files_strict(&dir).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].rel_path, "remaining.md");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn gitignore_file_stays_visible_to_walker() {
    let dir = std::env::temp_dir().join(format!("krono_gitignore_walk_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".gitignore"), b".krono/\n").unwrap();
    fs::write(dir.join(".hidden_dotfile"), b"x").unwrap();
    fs::write(dir.join("note.md"), b"# hi").unwrap();
    let rel: Vec<String> = list_vault_files_strict(&dir)
        .unwrap()
        .into_iter()
        .map(|info| info.rel_path)
        .collect();
    assert!(rel.iter().any(|r| r.ends_with(".gitignore")), "{rel:?}");
    assert!(rel.iter().any(|r| r.ends_with("note.md")), "{rel:?}");
    assert!(
        !rel.iter().any(|r| r.ends_with(".hidden_dotfile")),
        "{rel:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn disk_file_state_distinguishes_missing_from_read_errors() {
    let dir = std::env::temp_dir().join(format!("krono_disk_state_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("directory.md")).unwrap();
    assert_eq!(
        read_disk_file_state(&dir, "missing.md").unwrap(),
        DiskFileState::Missing
    );
    assert!(read_disk_file_state(&dir, "directory.md").is_err());
    assert!(read_disk_file_state(&dir, "../escape.md").is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rewrites_vault_wikilinks_on_rename() {
    let dir = std::env::temp_dir().join(format!("krono_vault_rw_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let _ = write_note_bytes_atomic(
            &dir,
            "ref.md",
            b"---\ntitle: Ref\nstatus: Todo\ntags:\n---\n\nSee [[Old Name]] and [[Old Name|Alias]].\n```\n[[Old Name]]\n```\n",
        )
        .unwrap();

    let (updated, count) =
        rewrite_vault_wikilinks(&dir, "other.md", &["Old Name", "old_name"], "New Name").unwrap();
    assert_eq!(count, 2);
    assert_eq!(updated.len(), 1);
    assert!(updated[0]
        .1
        .body
        .contains("See [[New Name]] and [[New Name|Alias]]."));
    assert!(updated[0].1.body.contains("```\n[[Old Name]]\n```"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn soft_deletes_into_hidden_trash_and_prunes_empty_dirs() {
    let dir = std::env::temp_dir().join(format!("krono_vault_trash_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let _ = write_note_bytes_atomic(&dir, "sub/temp.md", b"hello").unwrap();
    assert!(dir.join("sub/temp.md").exists());

    delete_note(&dir, "sub/temp.md").unwrap();
    assert!(!dir.join("sub/temp.md").exists());
    assert!(dir.join("sub").exists());
    delete_vault_folder(&dir, "sub").unwrap();
    assert!(!dir.join("sub").exists());
    let trash_entries: Vec<_> = fs::read_dir(dir.join(".trash"))
        .unwrap()
        .filter_map(Result::ok)
        .collect();
    assert_eq!(trash_entries.len(), 1);
    // Hidden .trash must never appear in active vault scans
    assert!(list_vault_files(&dir).is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn soft_delete_fails_without_removing_original_when_trash_blocked() {
    let dir =
        std::env::temp_dir().join(format!("krono_vault_trash_blocked_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    fs::write(dir.join(".trash"), b"blocker").unwrap();
    let _ = write_note_bytes_atomic(&dir, "important.md", b"precious").unwrap();

    assert!(delete_note(&dir, "important.md").is_err());
    assert_eq!(fs::read(dir.join("important.md")).unwrap(), b"precious");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn creates_renames_duplicates_and_trashes_collections() {
    let dir = std::env::temp_dir().join(format!("krono_vault_col_crud_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let existing = HashSet::new();
    let (path, kind, mut doc, _, _) = create_collection(
        &dir,
        "youtube/Контент план",
        CollectionViewKind::Board,
        true,
        &existing,
    )
    .unwrap();
    assert_eq!(kind, VaultFileKind::Board);
    assert_eq!(path, "youtube/контент-план.board.json");

    let rec_id = doc.add_record("Видео 1", Some(("stage", "opt_idea")), 10);
    doc.records[0].description = "Детали в [[Old Note]].".into();
    let _ = save_collection(&dir, &path, &doc).unwrap();
    let _ = rec_id;

    let (updated, count) = rewrite_vault_collection_links(&dir, &["Old Note"], "New Note").unwrap();
    assert_eq!(count, 1);
    assert_eq!(updated.len(), 1);
    assert!(updated[0].2.records[0].description.contains("[[New Note]]"));

    let (new_path, _, _, _, rkind) =
        rename_collection(&dir, &path, "План 2026", &existing).unwrap();
    assert_eq!(rkind, VaultFileKind::Board);
    assert_eq!(new_path, "youtube/план-2026.board.json");

    let (dup_path, dup_doc, _, _, dkind) =
        duplicate_collection(&dir, &new_path, &existing).unwrap();
    assert_eq!(dkind, VaultFileKind::Board);
    assert!(dup_doc.title.contains("(Copy)"));
    assert!(dir.join(&dup_path).exists());

    delete_note(&dir, &new_path).unwrap();
    assert!(!dir.join(&new_path).exists());
    assert_eq!(list_collection_files(&dir).len(), 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn creates_renames_duplicates_and_trashes_canvases() {
    let dir = std::env::temp_dir().join(format!("krono_vault_canvas_crud_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let existing = HashSet::new();
    let (path, mut doc, _, _) = create_canvas_preset(
        &dir,
        "youtube/Сценарий ролика",
        "storyboard",
        true,
        false,
        &existing,
    )
    .unwrap();
    assert_eq!(path, "youtube/сценарий-ролика.canvas");

    doc.add_file_node(120.0, 40.0, "old.md", None);
    let _ = save_canvas(&dir, &path, &doc).unwrap();

    let (updated, count) =
        rewrite_vault_canvas_links(&dir, "old.md", "new.md", &["Old"], "New").unwrap();
    assert_eq!(count, 1);
    assert_eq!(updated.len(), 1);

    let (new_path, _, _, _) = rename_canvas(&dir, &path, "Финальный холст", &existing).unwrap();
    assert_eq!(new_path, "youtube/финальный-холст.canvas");

    let (dup_path, dup_doc, _, _) = duplicate_canvas(&dir, &new_path, &existing).unwrap();
    assert!(dup_doc.title.contains("(Copy)"));
    assert!(dir.join(&dup_path).exists());

    delete_note(&dir, &new_path).unwrap();
    assert_eq!(list_canvas_files(&dir).len(), 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn creates_nested_daily_notes_with_year_and_month_hubs() {
    let dir = std::env::temp_dir().join(format!("krono_vault_daily_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let d1 = SimpleDate::from_ymd(2026, 11, 19).unwrap();
    let d2 = SimpleDate::from_ymd(2026, 11, 20).unwrap();
    let res1 = create_daily_note(&dir, d1, Lang::Ru).unwrap();
    assert_eq!(res1.day_path, "daily/2026/11/2026-11-19.md");
    assert!(res1.day_doc.body.contains("[[Ноябрь 2026]]"));
    assert_eq!(res1.hubs.len(), 2);

    let res2 = create_daily_note(&dir, d2, Lang::Ru).unwrap();
    assert_eq!(res2.day_path, "daily/2026/11/2026-11-20.md");
    let (month_doc, _, _) = read_note(&dir, "daily/2026/11/2026-11.md").unwrap();
    assert!(month_doc.body.contains("[[Дневник 2026]]"));
    assert!(month_doc.body.contains("[[19 ноября 2026]]"));
    assert!(month_doc.body.contains("[[20 ноября 2026]]"));
    let (year_doc, _, _) = read_note(&dir, "daily/2026/2026.md").unwrap();
    assert!(year_doc.body.contains("[[Ноябрь 2026]]"));
    assert_eq!(year_doc.body.matches("[[Ноябрь 2026]]").count(), 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn saves_and_deduplicates_image_assets() {
    let dir = std::env::temp_dir().join(format!("krono_vault_assets_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let mut existing = HashSet::new();
    let (p1, _, sz1) = save_image_bytes_to_assets(
        &dir,
        "Скрин экрана",
        "PNG",
        b"\x89PNG\r\n\x1a\n123",
        &existing,
    )
    .unwrap();
    assert_eq!(p1, "assets/скрин-экрана.png");
    assert_eq!(sz1, 11);
    existing.insert(p1.clone());

    let (p2, _, _) = save_image_bytes_to_assets(
        &dir,
        "Скрин экрана",
        ".png",
        b"\x89PNG\r\n\x1a\n456",
        &existing,
    )
    .unwrap();
    assert_eq!(p2, "assets/скрин-экрана-2.png");
    assert!(dir.join(&p1).exists());
    assert!(dir.join(&p2).exists());
    assert_eq!(list_vault_files(&dir).len(), 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn migrates_legacy_daily_notes_and_diary_boards() {
    let dir = std::env::temp_dir().join(format!("krono_vault_mig_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let _ = write_note_bytes_atomic(
            &dir,
            "daily/2026-11-20.md",
            b"---\ntitle: 20 \xd0\xbd\xd0\xbe\xd1\x8f\xd0\xb1\xd1\x80\xd1\x8f 2026\nstatus: Todo\ntags:\n  - daily\n---\n\n# 20 \xd0\xbd\xd0\xbe\xd1\x8f\xd0\xb1\xd1\x80\xd1\x8f 2026\n\n## \xd0\x97\xd0\xb0\xd0\xb4\xd0\xb0\xd1\x87\xd0\xb8\n![[daily/tasks.board.json]]\n",
        )
        .unwrap();

    let mut board = CollectionDoc::new_board_preset("Задачи", "kanban", true);
    let nl_id = board
        .columns
        .iter()
        .find(|c| c.col_type == krono_core::collection::ColumnType::NoteLink)
        .unwrap()
        .id
        .clone();
    let rec_id = board.add_record("Первая задача", None, 100);
    board
        .records
        .iter_mut()
        .find(|r| r.id == rec_id)
        .unwrap()
        .values
        .insert(
            nl_id.clone(),
            krono_core::collection::FieldValue::Text("daily/2026-11-20.md".into()),
        );
    save_collection(&dir, "daily/tasks.board.json", &board).unwrap();

    let count = migrate_diary_hierarchy(&dir, Lang::Ru).unwrap();
    assert_eq!(count, 2);

    assert!(!dir.join("daily/2026-11-20.md").exists());
    assert!(dir.join("daily/2026/11/2026-11-20.md").exists());
    assert!(dir.join("daily/2026/2026.md").exists());
    assert!(dir.join("daily/2026/11/2026-11.md").exists());
    assert!(!dir.join("daily/tasks.board.json").exists());
    assert!(dir.join("daily/boards/2026/11/tasks.board.json").exists());

    let (day_doc, _, _) = read_note(&dir, "daily/2026/11/2026-11-20.md").unwrap();
    assert!(day_doc.body.contains("[[Ноябрь 2026]]"));
    assert!(day_doc
        .body
        .contains("![[daily/boards/2026/11/tasks.board.json]]"));

    let (migrated_board, _, _, _) =
        read_collection(&dir, "daily/boards/2026/11/tasks.board.json").unwrap();
    assert_eq!(
        migrated_board.records[0]
            .values
            .get(&nl_id)
            .unwrap()
            .as_text(),
        "daily/2026/11/2026-11-20.md"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn audits_used_and_unused_vault_assets() {
    let dir = std::env::temp_dir().join(format!("krono_vault_audit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let existing = HashSet::new();
    let (used_p, _, _) =
        save_image_bytes_to_assets(&dir, "used", "png", b"\x89PNG\r\n\x1a\n111", &existing)
            .unwrap();
    let (unused_p, _, _) =
        save_image_bytes_to_assets(&dir, "orphan", "png", b"\x89PNG\r\n\x1a\n222333", &existing)
            .unwrap();
    write_note_bytes_atomic(
        &dir,
        "note.md",
        format!("---\ntitle: Note\n---\n\n![Demo]({used_p})\n").as_bytes(),
    )
    .unwrap();

    let audit = audit_vault_assets(&dir);
    assert_eq!(audit.len(), 2);
    // Unused orphans come first
    assert_eq!(audit[0].rel_path, unused_p);
    assert_eq!(audit[0].ref_count, 0);
    assert_eq!(audit[1].rel_path, used_p);
    assert_eq!(audit[1].ref_count, 1);
    assert_eq!(audit[1].referenced_by, vec!["note.md".to_string()]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn creates_and_lists_vault_folders() {
    let dir = std::env::temp_dir().join(format!("krono_vault_folders_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let f1 = create_vault_folder(&dir, "", "Проекты").unwrap();
    assert_eq!(f1, "проекты");
    let f2 = create_vault_folder(&dir, &f1, "Идеи 2026").unwrap();
    assert_eq!(f2, "проекты/идеи-2026");

    let listed = list_vault_folders(&dir);
    assert!(listed.contains(&"проекты".to_string()));
    assert!(listed.contains(&"проекты/идеи-2026".to_string()));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn vault_map_layout_roundtrip() {
    let dir = std::env::temp_dir().join(format!("krono_vmap_layout_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let mut offsets = HashMap::new();
    offsets.insert("notes".to_string(), [120.5, -44.0]);
    save_vault_map_layout(&dir, &offsets).unwrap();

    let loaded = load_vault_map_layout(&dir);
    assert_eq!(loaded.get("notes"), Some(&[120.5, -44.0]));

    let _ = fs::remove_dir_all(&dir);
}
