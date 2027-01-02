// krono_desktop 的 app__english 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/english.rs (mod tests)

use super::*;

#[test]
fn finds_existing_vocabulary_across_ru_en_case_and_slugs() {
    let paths = vec![
        "projects/tasks.table.json".to_string(),
        "Английский/Словарь.table.json".to_string(),
    ];
    assert_eq!(
        find_existing_vocabulary_table(&paths, "English", "English"),
        Some("Английский/Словарь.table.json".to_string())
    );

    let slug_paths = vec!["angliiskii/slovar.table.json".to_string()];
    assert_eq!(
        find_existing_vocabulary_table(&slug_paths, "Английский", "English"),
        Some("angliiskii/slovar.table.json".to_string())
    );
}

#[test]
fn repeated_vocabulary_initialization_is_idempotent() {
    struct TempGuard(std::path::PathBuf);
    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    let dir = std::env::temp_dir().join(format!("krono_eng_idem_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let _guard = TempGuard(dir.clone());

    let empty = std::collections::HashSet::new();
    let (rel1, ..) = create_collection_preset(
        &dir,
        "Английский/Словарь",
        CollectionViewKind::Table,
        "vocabulary",
        true,
        &empty,
    )
    .unwrap();

    let disk_paths: Vec<String> = crate::storage::vault::list_collection_files(&dir)
        .into_iter()
        .map(|f| f.rel_path)
        .collect();
    assert_eq!(disk_paths.len(), 1);
    assert_eq!(
        find_existing_vocabulary_table(&disk_paths, "English", "English"),
        Some(rel1)
    );
}

#[test]
fn recognizes_slug_and_legacy_english_canvas_paths() {
    assert!(is_english_canvas_path("английский/карта-обучения.canvas"));
    assert!(is_english_canvas_path("Английский/Карта обучения.canvas"));
    assert!(is_english_canvas_path("english/learning-map.canvas"));
    assert!(!is_english_canvas_path("notes/diagram.canvas"));
}

#[test]
fn resolves_existing_english_folder_without_creating_duplicate() {
    let existing = vec!["английский/карта-обучения.canvas".to_string()];
    assert_eq!(
        resolve_existing_base_dir_from_paths(&existing, "english", "English"),
        "английский"
    );
    let existing_en = vec!["English/learning-map.canvas".to_string()];
    assert_eq!(
        resolve_existing_base_dir_from_paths(&existing_en, "английский", "English"),
        "English"
    );
}
