// krono_desktop 的 storage__vault 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/storage/vault.rs (mod move_tests)

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static MOVE_TEST_ID: AtomicU64 = AtomicU64::new(0);

#[test]
fn moves_notes_boards_and_encrypted_files_between_folders() {
    let id = MOVE_TEST_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("krono_move_test_{}_{}", std::process::id(), id));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("work")).unwrap();
    fs::write(dir.join("note.md"), "# Note\n").unwrap();
    fs::write(dir.join("board.board.json"), "{}").unwrap();
    fs::write(dir.join("secret.md.enc"), "ENC").unwrap();
    fs::write(dir.join("work/note.md"), "# Existing\n").unwrap();

    let existing: HashSet<String> = [
        "note.md".to_string(),
        "board.board.json".to_string(),
        "secret.md.enc".to_string(),
        "work/note.md".to_string(),
    ]
    .into_iter()
    .collect();

    let (moved_note, kind_n, _, _) =
        move_vault_file_to_folder(&dir, "note.md", "work", &existing).unwrap();
    assert_eq!(kind_n, VaultFileKind::Markdown);
    assert_eq!(moved_note, "work/note-2.md");
    assert!(!dir.join("note.md").exists());
    assert!(dir.join("work/note-2.md").exists());

    let (moved_board, kind_b, _, _) =
        move_vault_file_to_folder(&dir, "board.board.json", "work", &existing).unwrap();
    assert_eq!(kind_b, VaultFileKind::Board);
    assert_eq!(moved_board, "work/board.board.json");

    let (moved_enc, kind_e, _, _) =
        move_vault_file_to_folder(&dir, "secret.md.enc", "work", &existing).unwrap();
    assert_eq!(kind_e, VaultFileKind::EncryptedMarkdown);
    assert_eq!(moved_enc, "work/secret.md.enc");

    let mut existing_after = existing.clone();
    existing_after.remove("board.board.json");
    existing_after.insert("work/board.board.json".to_string());
    let (back_root, _, _, _) =
        move_vault_file_to_folder(&dir, "work/board.board.json", "", &existing_after).unwrap();
    assert_eq!(back_root, "board.board.json");
    assert!(dir.join("board.board.json").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn purge_vault_file_removes_plaintext_without_leaving_trash_copy() {
    let id = MOVE_TEST_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("krono_purge_test_{}_{}", std::process::id(), id));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("notes/nested")).unwrap();
    fs::write(dir.join("notes/nested/secret.md"), "top secret plaintext\n").unwrap();

    purge_vault_file(&dir, "notes/nested/secret.md").unwrap();

    assert!(!dir.join("notes/nested/secret.md").exists());
    assert!(!dir.join("notes/nested").exists());
    assert!(!dir.join("notes").exists());
    assert!(!dir.join(".trash").exists());
    assert!(purge_vault_file(&dir, "../escape.md").is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn delete_vault_folder_preserves_non_vault_files_in_trash() {
    let id = MOVE_TEST_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "krono_del_folder_test_{}_{}",
        std::process::id(),
        id
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs")).unwrap();
    fs::write(dir.join("docs/note.md"), "# Note\n").unwrap();
    fs::write(dir.join("docs/report.pdf"), b"%PDF-1.4").unwrap();

    let removed = delete_vault_folder(&dir, "docs").unwrap();
    assert!(!dir.join("docs").exists());
    assert!(removed
        .iter()
        .any(|(p, k)| p == "docs/note.md" && *k == VaultFileKind::Markdown));

    let found_pdf = walkdir::WalkDir::new(dir.join(".trash"))
        .into_iter()
        .filter_map(Result::ok)
        .any(|e| e.file_name().to_str() == Some("report.pdf"));
    let _ = fs::remove_dir_all(&dir);
    assert!(found_pdf, "non-vault report.pdf must be moved to .trash");
}

#[test]
fn audit_vault_assets_streams_docs_and_sorts_orphans_first() {
    let id = MOVE_TEST_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "krono_asset_audit_test_{}_{}",
        std::process::id(),
        id
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets")).unwrap();
    fs::write(dir.join("assets/used pic.png"), b"1234567890").unwrap();
    fs::write(dir.join("assets/orphan.png"), b"1234").unwrap();
    fs::write(
        dir.join("note.md"),
        "---\ntitle: Note\n---\n\n![img](assets/used%20pic.png)\n",
    )
    .unwrap();

    let entries = audit_vault_assets(&dir);
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].rel_path, "assets/orphan.png");
    assert_eq!(entries[0].ref_count, 0);
    assert_eq!(entries[1].rel_path, "assets/used pic.png");
    assert_eq!(entries[1].ref_count, 1);
    assert_eq!(entries[1].referenced_by, vec!["note.md".to_string()]);
}
