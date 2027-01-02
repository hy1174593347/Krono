// krono_core 的 path 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/path.rs (mod tests)

use super::*;

#[test]
fn validates_paths_strictly() {
    assert_eq!(
        validate_rel_path("notes\\test.md").unwrap(),
        "notes/test.md"
    );
    assert!(validate_rel_path("../secret.md").is_err());
    assert!(validate_rel_path("/abs.md").is_err());
    assert!(validate_rel_path(".krono/index.md").is_err());
    assert!(validate_rel_path("notes/image.png").is_err());
    assert!(validate_rel_path("C:/bad.md").is_err());
}

#[test]
fn deduplicates_note_paths_with_cyrillic_slugs() {
    let mut existing = HashSet::new();
    let p1 = unique_note_path(Some("projects"), "Идеи 2026", &existing);
    assert_eq!(p1, "projects/идеи-2026.md");
    existing.insert(p1);

    let p2 = unique_note_path(Some("projects"), "Идеи 2026", &existing);
    assert_eq!(p2, "projects/идеи-2026-2.md");
}

#[test]
fn encodes_url_segments_safely() {
    assert_eq!(
        encode_url_path("заметки/hello world?.md"),
        "%D0%B7%D0%B0%D0%BC%D0%B5%D1%82%D0%BA%D0%B8/hello%20world%3F.md"
    );
}

#[test]
fn formats_conflict_path() {
    assert_eq!(
        conflict_path("docs/plan.md", "20261119-1800"),
        "docs/plan.conflict-20261119-1800.md"
    );
    assert_eq!(
        conflict_path("boards/yt.board.json", "20261119-1800"),
        "boards/yt.conflict-20261119-1800.board.json"
    );
    assert_eq!(
        conflict_path("scripts/hook.canvas", "20261119-1800"),
        "scripts/hook.conflict-20261119-1800.canvas"
    );
    assert_eq!(
        conflict_path("scripts/ep1.storyboard.json", "20261206-1200"),
        "scripts/ep1.conflict-20261206-1200.storyboard.json"
    );
}

#[test]
fn storyboard_double_extension_is_handled_consistently() {
    assert_eq!(
        VaultFileKind::from_path("scripts/ep1.storyboard.json"),
        Some(VaultFileKind::Storyboard)
    );
    assert_eq!(vault_file_stem("scripts/ep1.storyboard.json"), "ep1");
    assert_eq!(
        validate_vault_path("scripts\\ep1.storyboard.json").unwrap(),
        (
            "scripts/ep1.storyboard.json".into(),
            VaultFileKind::Storyboard
        )
    );
    assert!(is_syncable("scripts/ep1.storyboard.json"));
}

#[test]
fn english_vocab_double_extension_is_handled_consistently() {
    assert_eq!(
        VaultFileKind::from_path("английский/vocab.english.json"),
        Some(VaultFileKind::EnglishVocab)
    );
    assert_eq!(vault_file_stem("английский/vocab.english.json"), "vocab");
    assert_eq!(
        validate_vault_path("английский\\vocab.english.json").unwrap(),
        (
            "английский/vocab.english.json".into(),
            VaultFileKind::EnglishVocab
        )
    );
    assert_eq!(
        conflict_path("английский/vocab.english.json", "20261206-1200"),
        "английский/vocab.conflict-20261206-1200.english.json"
    );
    assert!(is_syncable("английский/vocab.english.json"));
}

#[test]
fn validates_vault_file_kinds_and_case_collisions() {
    assert_eq!(
        validate_vault_path("boards\\yt.board.json").unwrap(),
        ("boards/yt.board.json".into(), VaultFileKind::Board)
    );
    assert_eq!(
        validate_vault_path("tables/tasks.table.json").unwrap(),
        ("tables/tasks.table.json".into(), VaultFileKind::Table)
    );
    assert_eq!(
        validate_vault_path("scripts/ep1.canvas").unwrap(),
        ("scripts/ep1.canvas".into(), VaultFileKind::Canvas)
    );
    for (img_path, expected_norm) in [
        ("assets\\shot.png", "assets/shot.png"),
        ("assets/photo.jpg", "assets/photo.jpg"),
        ("assets/frame.jpeg", "assets/frame.jpeg"),
        ("assets/pic.webp", "assets/pic.webp"),
        ("assets/anim.gif", "assets/anim.gif"),
    ] {
        let (norm, kind) = validate_vault_path(img_path).unwrap();
        assert_eq!(norm, expected_norm);
        assert_eq!(kind, VaultFileKind::Asset);
        assert!(kind.is_binary());
    }
    assert!(validate_vault_path("../evil.png").is_err());
    assert!(validate_vault_path(".hidden/a.png").is_err());
    assert!(is_vault_file("a.md"));
    assert!(is_vault_file("img.png"));
    assert!(!is_vault_file("archive.zip"));

    let cols = detect_case_collisions(["Note.md", "note.md", "other.md"]);
    assert_eq!(cols.len(), 1);
    assert_eq!(cols[0].0, "note.md");
    assert_eq!(cols[0].1, vec!["Note.md", "note.md"]);
}

#[test]
fn classifies_visibility_for_index_sync_and_mcp() {
    for p in [
        "note.md",
        "folder/NOTE.MD",
        "notes/secret.md.enc",
        "boards/x.board.json",
        "tables/x.table.json",
        "canvas/x.canvas",
        "assets/pic.PNG",
    ] {
        assert!(is_indexable(p), "{p}");
    }
    for p in [
        ".krono/index.md",
        ".git/config.md",
        ".trash/old.md",
        "folder/.hidden/a.md",
        ".hidden.md",
        "../escape.md",
        "folder/./note.md",
        "/abs.md",
        "C:/note.md",
        "archive.zip",
        "",
    ] {
        assert!(!is_indexable(p), "{p}");
        assert!(!is_syncable(p), "{p}");
        assert!(!is_mcp_accessible(p), "{p}");
    }

    // `.gitignore` is syncable vault content; other dotfiles are not.
    assert!(is_indexable(".gitignore"), ".gitignore");
    assert!(is_syncable(".gitignore"), ".gitignore");
    assert_eq!(
        validate_vault_path(".gitignore").unwrap(),
        (".gitignore".into(), VaultFileKind::Gitignore)
    );
    assert_eq!(
        VaultFileKind::from_path("folder/.gitignore"),
        Some(VaultFileKind::Gitignore)
    );
    assert!(!is_indexable("folder/.hidden.md"));
    // Conflict copies of `.gitignore` stay in the Gitignore family.
    let conflict = conflict_path(".gitignore", "20270101-120000");
    assert_eq!(conflict, ".gitignore.conflict-20270101-120000");
    assert!(is_syncable(&conflict), "{conflict}");
    assert_eq!(
        VaultFileKind::from_path(&conflict),
        Some(VaultFileKind::Gitignore)
    );
    // A different dotfile whose name merely starts with `.gitignore`.
    assert!(!is_indexable(".gitignoredb.md"));

    assert!(is_mcp_accessible("folder/note.md"));
    assert!(!is_mcp_accessible("notes/secret.md.enc"));
    assert!(!is_mcp_accessible("notes/secret.MD.ENC"));
    assert!(!is_mcp_accessible("boards/x.board.json"));

    assert!(has_hidden_segment(".krono/x.md"));
    assert!(has_hidden_segment("a/.b/c.md"));
    assert!(!has_hidden_segment("a/b.md"));
    for name in SYSTEM_DIR_NAMES {
        assert!(is_hidden_name(name));
        assert!(!is_indexable(&format!("{name}/x.md")));
    }

    assert!(path_in_dir("notes/a.md", "notes"));
    assert!(!path_in_dir("notes-secret/a.md", "notes"));
    assert!(!path_in_dir("notes", "notes"));
}

#[test]
fn slugifies_and_deduplicates_collection_paths() {
    assert_eq!(vault_file_stem("boards/YouTube.board.json"), "YouTube");
    assert_eq!(vault_file_stem("задачи.table.json"), "задачи");
    assert_eq!(slugify_title("Контент план.board.json"), "контент-план");

    let mut existing = HashSet::new();
    let b1 = unique_vault_path(Some("youtube"), "Контент план", ".board.json", &existing);
    assert_eq!(b1, "youtube/контент-план.board.json");
    existing.insert(b1);

    let b2 = unique_vault_path(Some("youtube"), "Контент план", ".board.json", &existing);
    assert_eq!(b2, "youtube/контент-план-2.board.json");

    let t1 = unique_vault_path(None, "Подписки", ".table.json", &existing);
    assert_eq!(t1, "подписки.table.json");
}

#[test]
fn slugify_handles_reserved_names_cyrillic_and_collisions() {
    assert_eq!(slugify_title("CON"), "con-note");
    assert_eq!(slugify_title("lpt1"), "lpt1-note");
    let long_title = "Очень длинный заголовок заметки ".repeat(6);
    assert!(slugify_title(&long_title).chars().count() <= 80);

    let mut existing = HashSet::new();
    existing.insert("папка/План.md".to_string());
    let p2 = unique_note_path(Some("папка"), "план", &existing);
    assert_eq!(p2, "папка/план-2.md");
    existing.insert(p2);
    let p3 = unique_note_path(Some("папка"), "План", &existing);
    assert_eq!(p3, "папка/план-3.md");
}

#[test]
fn handles_encrypted_md_and_windows_separators() {
    let cp = conflict_path("notes/secret.md.enc", "20261206-1200");
    assert_eq!(cp, "notes/secret.conflict-20261206-1200.md.enc");
    assert!(is_indexable(&cp));
    assert_eq!(slugify_title("secret.md.enc"), "secret");
    assert_eq!(vault_file_stem(r"dir\sub\note.md"), "note");
    assert_eq!(vault_file_stem(r"dir\sub\secret.md.enc"), "secret");
}
