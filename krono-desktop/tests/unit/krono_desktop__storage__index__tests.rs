// krono_desktop 的 storage__index 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/storage/index.rs (mod tests)

use super::*;

#[test]
fn sync_commit_metadata_is_atomic() {
    let mut index = VaultIndex::open_in_memory();
    let old = HashMap::from([("old.md".into(), "old-base".into())]);
    let new = HashMap::from([("new.md".into(), "new-base".into())]);
    let seq = index.mutation_seq();
    index
        .save_sync_commit_metadata_for_target(
            " https://github.com/owner/old.git ",
            " main ",
            &old,
            Some(42),
            Some("old-head"),
        )
        .unwrap();
    assert_eq!(index.mutation_seq(), seq + 1);
    index
        .exec_test_sql(
            "CREATE TRIGGER reject_sync_commit BEFORE INSERT ON meta
                 WHEN NEW.key = 'last_sync_commit'
                 BEGIN SELECT RAISE(ABORT, 'rejected sync commit'); END;",
        )
        .unwrap();
    let err = index
        .save_sync_commit_metadata_for_target(
            "owner/new",
            "other",
            &new,
            Some(99),
            Some("new-head"),
        )
        .unwrap_err();
    assert!(err.contains("rejected sync commit"));
    assert_eq!(index.mutation_seq(), seq + 1);
    assert_eq!(index.load_sync_state().unwrap(), old);
    for (key, expected) in [
        ("sync_target_repo", "owner/old"),
        ("sync_target_branch", "main"),
        ("last_sync_time", "42"),
        ("last_sync_commit", "old-head"),
    ] {
        assert_eq!(index.get_meta(key).unwrap().as_deref(), Some(expected));
    }
}

#[test]
fn target_scoped_sync_state_distinguishes_empty_state_from_read_errors() {
    let mut index = VaultIndex::open_in_memory();
    assert!(index
        .load_sync_state_for_target("owner/repo", "main")
        .unwrap()
        .is_empty());
    let base = HashMap::from([("note.md".into(), "base".into())]);
    index
        .save_sync_state_for_target("owner/repo", "main", &base)
        .unwrap();
    assert!(index
        .load_sync_state_for_target("other/repo", "main")
        .unwrap()
        .is_empty());
    assert!(index
        .load_sync_state_for_target("owner/repo", "other")
        .unwrap()
        .is_empty());
    index
        .exec_test_sql("UPDATE sync_state SET base_sha = X'FF'")
        .unwrap();
    assert!(index
        .load_sync_state_for_target("owner/repo", "main")
        .is_err());
    index.exec_test_sql("DROP TABLE sync_state").unwrap();
    assert!(index
        .load_sync_state_for_target("owner/repo", "main")
        .is_err());
    index.exec_test_sql("DROP TABLE meta").unwrap();
    assert!(index
        .load_sync_state_for_target("other/repo", "main")
        .unwrap_err()
        .contains("meta"));
}
use krono_core::note::Frontmatter;

#[test]
fn hinted_scan_detects_edits_with_identical_disk_metadata() {
    let dir = std::env::temp_dir().join(format!("krono_hint_edit_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("note.md");
    fs::write(&path, b"before\n").unwrap();
    let mtime = fs::metadata(&path).unwrap().modified().unwrap();
    let mut index = VaultIndex::open_in_memory();
    index.sync_from_disk(&dir).unwrap();

    fs::write(&path, b"edited\n").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    assert!(index.sync_from_disk(&dir).unwrap().is_empty());
    let report = index
        .sync_from_disk_with_hints(&dir, &["note.md".into()])
        .unwrap();
    assert_eq!(report.changed_paths, ["note.md"]);
    assert!(report.touches("note.md"));
    assert_eq!(index.search("edited").unwrap().len(), 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn touch_only_updates_metadata_and_keeps_index_rows_if_vault_disappears() {
    use crate::storage::vault::file_mtime_and_size_strict;

    let dir = std::env::temp_dir().join(format!("krono_hint_touch_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("note.md");
    fs::write(&path, b"retained\n").unwrap();
    let mut index = VaultIndex::open_in_memory();
    index.sync_from_disk(&dir).unwrap();
    let mtime = fs::metadata(&path).unwrap().modified().unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(mtime + Duration::from_secs(10))
        .unwrap();
    let report = index
        .sync_from_disk_with_hints(&dir, &["note.md".into()])
        .unwrap();
    assert_eq!(report.metadata_only_paths, ["note.md"]);
    assert!(report.changed_paths.is_empty());
    assert!(!report.is_empty());
    assert!(!report.touches("note.md"));
    assert_eq!(
        index.list_notes().unwrap()[0].modified,
        file_mtime_and_size_strict(&path).unwrap().0
    );
    assert!(index.sync_from_disk(&dir).unwrap().is_empty());

    fs::remove_dir_all(&dir).unwrap();
    assert!(index.sync_from_disk(&dir).is_err());
    assert_eq!(index.list_notes().unwrap().len(), 1);
    assert_eq!(index.search("retained").unwrap().len(), 1);
}

#[test]
fn vault_file_snapshots_match_index_blob_hashes() {
    use crate::storage::vault::{read_disk_file_state, DiskFileState};

    let dir = std::env::temp_dir().join(format!("krono_disk_hash_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let lf = b"line\nsecond\n";
    let crlf = b"line\r\nsecond\r\n";
    let files: [(&str, &[u8], &[u8]); 3] = [
        ("lf.md", lf, lf),
        ("crlf.md", crlf, lf),
        ("encrypted.md.enc", crlf, crlf),
    ];
    for (path, bytes, _) in files {
        fs::write(dir.join(path), bytes).unwrap();
    }
    let mut index = VaultIndex::open_in_memory();
    index.sync_from_disk(&dir).unwrap();
    for (path, bytes, expected_blob) in files {
        let (modified, size, blob_sha): (i64, i64, String) = index
            .conn
            .query_row(
                "SELECT modified, size, blob_sha FROM notes WHERE path = ?1",
                [path],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(size, bytes.len() as i64);
        assert_eq!(blob_sha, git_blob_sha1(expected_blob));
        assert_eq!(
            read_disk_file_state(&dir, path).unwrap(),
            DiskFileState::Present {
                modified,
                size: size as u64,
                blob_sha
            }
        );
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn fts5_search_handles_special_chars_and_cyrillic() {
    let mut idx = VaultIndex::open_in_memory();
    let doc1 = NoteDocument {
        frontmatter: Frontmatter {
            title: "Архитектура проекта".into(),
            status: Some(NoteStatus::InProgress),
            tags: vec!["rust".into(), "дизайн".into()],
            pinned: false,
            board_order: None,
            extra_lines: vec![],
            raw_yaml_extra: vec![],
        },
        body: "Быстрый нативный редактор заметок со ссылкой на [[Дорожная карта]].".into(),
    };
    let doc2 = NoteDocument {
        frontmatter: Frontmatter::new("Дорожная карта"),
        body: "Back to [[Архитектура проекта]].".into(),
    };

    idx.upsert_note("arch.md", &doc1, 100, 10).unwrap();
    idx.upsert_note("road.md", &doc2, 200, 10).unwrap();

    let hits = idx.search("нативн \"архит\" : () -").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "arch.md");

    // Ensure standalone FTS keywords inside quotes never cause a syntax error
    let _ = idx.search("AND OR NOT * ^").unwrap();

    let bl = idx.backlinks_for("road.md", "Дорожная карта").unwrap();
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0].source_path, "arch.md");

    let tags = idx.tag_counts().unwrap();
    assert_eq!(tags.len(), 2);

    // Operator search tests: tag:, status:, path:, and combined with text
    let by_tag = idx.search("tag:rust").unwrap();
    assert_eq!(by_tag.len(), 1);
    assert_eq!(by_tag[0].path, "arch.md");

    let by_status = idx.search("status:doing").unwrap();
    assert_eq!(by_status.len(), 1);
    assert_eq!(by_status[0].path, "arch.md");

    let by_path_and_text = idx.search("path:\"road\" Дорожная").unwrap();
    assert_eq!(by_path_and_text.len(), 1);
    assert_eq!(by_path_and_text[0].path, "road.md");

    let no_match = idx.search("tag:rust status:done").unwrap();
    assert!(no_match.is_empty());
}

#[test]
fn persists_sync_state() {
    let mut idx = VaultIndex::open_in_memory();
    let mut state = HashMap::new();
    state.insert("a.md".into(), "deadbeef".into());
    idx.save_sync_state(&state).unwrap();
    assert_eq!(idx.load_sync_state().unwrap(), state);
}

#[test]
fn counts_links_and_rebuilds_from_disk() {
    let dir = std::env::temp_dir().join(format!("krono_idx_rebuild_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("one.md"),
        "---\ntitle: One\nstatus: todo\ntags: [demo]\n---\nSee [[Two]] and [[Three]].\n",
    )
    .unwrap();

    let mut idx = VaultIndex::open_for_vault(&dir).unwrap();
    idx.sync_from_disk(&dir).unwrap();
    assert_eq!(idx.total_links_count(), 2);

    idx.set_meta("last_sync_commit", "abc1234").unwrap();
    idx.rebuild_from_disk(&dir).unwrap();
    assert_eq!(idx.list_notes().unwrap().len(), 1);
    assert_eq!(idx.total_links_count(), 2);
    assert_eq!(
        idx.get_meta("last_sync_commit").unwrap().as_deref(),
        Some("abc1234")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn migrates_legacy_notes_table_and_sorts_pinned_first() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE notes (
                path TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                status TEXT NOT NULL,
                tags TEXT NOT NULL,
                excerpt TEXT NOT NULL,
                modified INTEGER NOT NULL,
                size INTEGER NOT NULL,
                word_count INTEGER NOT NULL
            );",
    )
    .unwrap();
    let idx = VaultIndex {
        conn,
        mutation_seq: 1,
    };
    idx.init_schema().unwrap();

    let mut idx = idx;
    let mut d1 = NoteDocument::parse("Old note", "Old");
    d1.frontmatter.pinned = true;
    let d2 = NoteDocument::parse("New note", "New");
    idx.upsert_note("old.md", &d1, 100, 10).unwrap();
    idx.upsert_note("new.md", &d2, 999, 10).unwrap();

    let listed = idx.list_notes().unwrap();
    assert_eq!(listed[0].path, "old.md");
    assert!(listed[0].pinned);
    assert!(!listed[1].pinned);
}

#[test]
fn sync_baseline_never_persists_unindexable_types_and_prune_repairs_legacy_rows() {
    let mut idx = VaultIndex::open_in_memory();
    let doc = NoteDocument::parse("Body", "T");
    idx.upsert_note("note.md", &doc, 100, 6).unwrap();
    let sha = git_blob_sha1(&normalize_lf_bytes(doc.serialize().as_bytes()));
    let mut synced = HashMap::new();
    synced.insert(".gitignore".to_string(), "h9".to_string());
    synced.insert("note.md".to_string(), sha);
    // `untouched.md` is indexable but simply not (yet) indexed.
    synced.insert("untouched.md".to_string(), "h3".to_string());
    // The save boundary filters `.gitignore` out; `untouched.md` survives.
    idx.save_sync_state(&synced).unwrap();
    let base = idx.load_sync_state().unwrap();
    assert!(!base.contains_key(".gitignore"));
    assert!(base.contains_key("note.md"));
    assert!(base.contains_key("untouched.md"));
    assert_eq!(idx.count_unsynced_changes(), 1);

    // A legacy baseline row (written before the filter existed) is
    // repaired by the prune pass without touching indexable entries.
    idx.exec_test_sql("INSERT INTO sync_state (path, base_sha) VALUES ('.gitignore', 'h9')")
        .unwrap();
    assert_eq!(idx.count_unsynced_changes(), 2);
    assert_eq!(idx.prune_sync_state_to_indexed().unwrap(), 1);
    let base = idx.load_sync_state().unwrap();
    assert!(!base.contains_key(".gitignore"));
    assert_eq!(base.len(), 2);
    assert_eq!(idx.count_unsynced_changes(), 1);
}

#[test]
fn counts_unsynced_changes_via_sql_and_recovers_corrupt_db() {
    let dir = std::env::temp_dir().join(format!("krono_idx_recover_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".krono")).unwrap();
    fs::write(dir.join(".krono/index.db"), b"NOT_A_VALID_SQLITE_HEADER").unwrap();

    let (mut idx, recovered) = VaultIndex::open_or_recover(&dir).unwrap();
    assert!(recovered);

    let d1 = NoteDocument::parse("Body A", "A");
    idx.upsert_note("a.md", &d1, 100, 6).unwrap();
    assert_eq!(idx.count_unsynced_changes(), 1);

    let sha = git_blob_sha1(&normalize_lf_bytes(d1.serialize().as_bytes()));
    let mut synced = HashMap::new();
    synced.insert("a.md".into(), sha);
    idx.save_sync_state(&synced).unwrap();
    assert_eq!(idx.count_unsynced_changes(), 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn indexes_custom_collections_in_search_backlinks_and_sync_count() {
    let dir = std::env::temp_dir().join(format!("krono_idx_collections_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("boards")).unwrap();

    let note = NoteDocument::parse("Main architecture overview.", "Architecture");
    fs::write(dir.join("architecture.md"), note.serialize()).unwrap();

    let mut board = CollectionDoc::new_board("YouTube План", true);
    board.pinned = true;
    board.add_record("Видео про Krono", Some(("stage", "opt_work")), 10);
    board.records[0].description = "Ссылается на [[Architecture]] для деталей.".into();
    let board_json = board.serialize_pretty().unwrap();
    fs::write(dir.join("boards/youtube.board.json"), &board_json).unwrap();

    let mut idx = VaultIndex::open_for_vault(&dir).unwrap();
    let report = idx.sync_from_disk(&dir).unwrap();
    assert!(!report.is_empty());

    let cols = idx.list_collections().unwrap();
    assert_eq!(cols.len(), 1);
    assert_eq!(cols[0].kind, VaultFileKind::Board);
    assert!(cols[0].pinned);
    assert_eq!(cols[0].item_count, 1);

    let hits = idx.search("Krono").unwrap();
    assert!(hits
        .iter()
        .any(|h| h.path == "boards/youtube.board.json" && h.kind == VaultFileKind::Board));

    let bl = idx
        .backlinks_for("architecture.md", "Architecture")
        .unwrap();
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0].source_path, "boards/youtube.board.json");

    assert_eq!(idx.count_unsynced_changes(), 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn indexes_canvases_and_lists_graph_links() {
    let dir = std::env::temp_dir().join(format!("krono_idx_canvas_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("scenes")).unwrap();

    let note = NoteDocument::parse("Linked scene overview.", "Scene One");
    fs::write(dir.join("scene-one.md"), note.serialize()).unwrap();

    let mut canvas = CanvasDoc::new_storyboard("Видео #1", true, false);
    canvas.pinned = true;
    canvas.add_file_node(320.0, 20.0, "scene-one.md", Some("2"));
    canvas.add_text_node(320.0, 180.0, "Смотри [[Scene One]]", None);
    fs::write(
        dir.join("scenes/video1.canvas"),
        canvas.serialize_pretty().unwrap(),
    )
    .unwrap();

    let mut idx = VaultIndex::open_for_vault(&dir).unwrap();
    let report = idx.sync_from_disk(&dir).unwrap();
    assert!(!report.is_empty());

    let cols = idx.list_collections().unwrap();
    assert_eq!(cols.len(), 1);
    assert_eq!(cols[0].kind, VaultFileKind::Canvas);
    assert!(cols[0].pinned);

    let hits = idx.search("Видео").unwrap();
    assert!(hits
        .iter()
        .any(|h| h.path == "scenes/video1.canvas" && h.kind == VaultFileKind::Canvas));

    let links = idx.list_all_links().unwrap();
    assert_eq!(links.len(), 2);

    let bl = idx.backlinks_for("scene-one.md", "Scene One").unwrap();
    assert_eq!(bl.len(), 1);
    assert_eq!(bl[0].source_path, "scenes/video1.canvas");

    assert_eq!(idx.count_unsynced_changes(), 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn optional_status_sqlite_roundtrip_and_null_compat() {
    let mut idx = VaultIndex::open_in_memory();
    let no_stage = NoteDocument::parse("Plain note without status", "No Stage");
    idx.upsert_note("no-stage.md", &no_stage, 100, 20).unwrap();

    let with_stage = NoteDocument::parse("---\ntitle: Staged\nstatus: Done\n---\nOk", "Staged");
    idx.upsert_note("staged.md", &with_stage, 101, 30).unwrap();

    let listed = idx.list_notes().unwrap();
    let m_none = listed.iter().find(|n| n.path == "no-stage.md").unwrap();
    let m_done = listed.iter().find(|n| n.path == "staged.md").unwrap();
    assert_eq!(m_none.status, None);
    assert_eq!(m_done.status, Some(NoteStatus::Done));

    // Legacy nullable row check via direct query using row_to_note_meta
    let meta = idx
        .conn
        .query_row(
            "SELECT 'legacy.md', 'Legacy', NULL, '', '', 10, 5, 0, 0",
            [],
            row_to_note_meta,
        )
        .unwrap();
    assert_eq!(meta.status, None);
}

#[test]
fn indexes_tasks_and_cleans_up_on_delete() {
    let mut idx = VaultIndex::open_in_memory();
    let doc = NoteDocument::parse(
            "---\ntitle: Sprint\n---\n- [ ] Ship v0.3 @2026-11-25 !high @every week #release\n- [x] Setup CI\n",
            "Sprint",
        );
    idx.upsert_note("sprint.md", &doc, 200, 80).unwrap();

    let tasks = idx.list_tasks().unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].clean_text, "Ship v0.3 #release");
    assert_eq!(tasks[0].due_date, SimpleDate::from_ymd(2026, 11, 25));
    assert_eq!(tasks[0].priority, Some(TaskPriority::High));
    assert_eq!(tasks[0].recurrence, Some(TaskRecurrence::Weekly));
    assert!(!tasks[0].done);
    assert!(tasks[1].done);

    idx.remove_note("sprint.md").unwrap();
    assert!(idx.list_tasks().unwrap().is_empty());
}

#[test]
#[ignore]
fn stress_vault_benchmark() {
    use std::time::Instant;

    struct TempDirGuard(std::path::PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(windows)]
    fn current_ram_mb() -> (f64, f64) {
        #[repr(C)]
        #[allow(non_snake_case)]
        struct ProcessMemoryCountersEx {
            cb: u32,
            PageFaultCount: u32,
            PeakWorkingSetSize: usize,
            WorkingSetSize: usize,
            QuotaPeakPagedPoolUsage: usize,
            QuotaPagedPoolUsage: usize,
            QuotaPeakNonPagedPoolUsage: usize,
            QuotaNonPagedPoolUsage: usize,
            PagefileUsage: usize,
            PeakPagefileUsage: usize,
            PrivateUsage: usize,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn K32GetProcessMemoryInfo(
                process: isize,
                ppsmem_counters: *mut ProcessMemoryCountersEx,
                cb: u32,
            ) -> i32;
        }
        // SAFETY: ProcessMemoryCountersEx is a repr(C) POD struct of integer fields where all-zero is a valid representation.
        let mut pmc: ProcessMemoryCountersEx = unsafe { std::mem::zeroed() };
        pmc.cb = std::mem::size_of::<ProcessMemoryCountersEx>() as u32;
        // SAFETY: GetCurrentProcess() returns a valid pseudo-handle and &mut pmc points to a valid initialized ProcessMemoryCountersEx with pmc.cb set to its byte size.
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
        if ok != 0 {
            let mb = 1024.0 * 1024.0;
            (pmc.WorkingSetSize as f64 / mb, pmc.PrivateUsage as f64 / mb)
        } else {
            (0.0, 0.0)
        }
    }

    #[cfg(not(windows))]
    fn current_ram_mb() -> (f64, f64) {
        (0.0, 0.0)
    }

    fn dir_size_bytes(dir: &Path) -> u64 {
        let mut total = 0u64;
        let Ok(entries) = std::fs::read_dir(dir) else {
            return 0;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                total += dir_size_bytes(&p);
            } else if let Ok(m) = e.metadata() {
                total += m.len();
            }
        }
        total
    }

    fn run_scale(note_count: usize, board_count: usize, canvas_count: usize) {
        let root = std::env::temp_dir().join(format!(
            "krono_stress_{}_{}",
            std::process::id(),
            note_count
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let guard = TempDirGuard(root.clone());

        let folders = ["projects", "notes", "research", "daily/2026/11", "archive"];
        for f in folders {
            std::fs::create_dir_all(root.join(f)).unwrap();
        }

        let filler = "Krono stores every note as plain UTF-8 Markdown with YAML frontmatter, \
                instant SQLite FTS5 indexing, wikilinks, and local-first privacy. \
                Быстрый нативный редактор на Rust без Electron и облачной привязки. \n"
            .repeat(12);

        let t_gen = Instant::now();
        for i in 0..note_count {
            let folder = folders[i % folders.len()];
            let rel = format!("{folder}/note_{i:04}.md");
            let status = match i % 3 {
                0 => "todo",
                1 => "in_progress",
                _ => "done",
            };
            let link_a = (i + 1) % note_count;
            let link_b = (i + 7) % note_count;
            let link_c = (i + 31) % note_count;
            let link_d = (i + 97) % note_count;
            let content = format!(
                    "---\ntitle: Note {i:04} Architecture\nstatus: {status}\ntags: [rust, benchmark, fts5]\npinned: {}\n---\n\n\
                     # Note {i:04}\n\n\
                     Connected to [[note_{link_a:04}]], [[note_{link_b:04}]], [[note_{link_c:04}]], [[note_{link_d:04}]].\n\n\
                     - [ ] Review architecture @2026-11-25 !high\n\
                     - [ ] Verify SQLite FTS5 query @today\n\
                     - [x] Initial benchmark setup\n\
                     - [ ] Check дизайн and Cyrillic search\n\
                     - [ ] Sync with GitHub @every week\n\n\
                     {filler}",
                    i % 25 == 0
                );
            std::fs::write(root.join(&rel), content).unwrap();
        }

        for b in 0..board_count {
            let mut doc = krono_core::collection::CollectionDoc::new_board_preset(
                &format!("Board {b:02}"),
                "kanban",
                false,
            );
            let stage_col = doc
                .effective_group_column_id()
                .unwrap_or("stage")
                .to_string();
            let opt_ids: Vec<String> = doc
                .columns
                .iter()
                .find(|c| c.id == stage_col)
                .map(|c| c.options.iter().map(|o| o.id.clone()).collect())
                .unwrap_or_default();
            if !opt_ids.is_empty() {
                for r in 0..10 {
                    let opt = &opt_ids[r % opt_ids.len()];
                    doc.add_record(
                        &format!("Task {b}-{r}"),
                        Some((&stage_col, opt)),
                        (r * 10) as i64,
                    );
                }
            }
            let json = serde_json::to_string_pretty(&doc).unwrap();
            std::fs::write(root.join(format!("projects/board_{b:02}.board.json")), json).unwrap();
        }

        for c in 0..canvas_count {
            let mut cdoc = krono_core::canvas::CanvasDoc {
                title: format!("Canvas {c:02}"),
                pinned: false,
                nodes: Vec::new(),
                edges: Vec::new(),
            };
            let mut prev: Option<String> = None;
            for n in 0..6 {
                let id = cdoc.add_text_node(
                    (n * 240) as f32,
                    ((n % 2) * 160) as f32,
                    &format!("### Node {n}\nMarkdown card inside canvas {c}"),
                    None,
                );
                if let Some(p) = prev {
                    cdoc.add_edge(&p, None, &id, None, Some("link"));
                }
                prev = Some(id);
            }
            let json = serde_json::to_string_pretty(&cdoc).unwrap();
            std::fs::write(root.join(format!("projects/map_{c:02}.canvas")), json).unwrap();
        }
        let gen_ms = t_gen.elapsed().as_secs_f64() * 1000.0;
        let vault_mb = dir_size_bytes(&root) as f64 / (1024.0 * 1024.0);
        let (ram_ws_before, ram_priv_before) = current_ram_mb();

        let t_open = Instant::now();
        let mut idx = VaultIndex::open_for_vault(&root).unwrap();
        let cold = idx.sync_from_disk(&root).unwrap();
        let cold_ms = t_open.elapsed().as_secs_f64() * 1000.0;
        let db_mb = std::fs::metadata(root.join(".krono/index.db"))
            .map(|m| m.len() as f64 / (1024.0 * 1024.0))
            .unwrap_or(0.0);

        let t_warm = Instant::now();
        let _warm = idx.sync_from_disk(&root).unwrap();
        let warm_ms = t_warm.elapsed().as_secs_f64() * 1000.0;

        for i in 0..10.min(note_count) {
            let folder = folders[i % folders.len()];
            let p = root.join(format!("{folder}/note_{i:04}.md"));
            let mut txt = std::fs::read_to_string(&p).unwrap();
            txt.push_str("\nUpdated line for incremental sync benchmark.\n");
            std::fs::write(&p, txt).unwrap();
        }
        let t_inc = Instant::now();
        let inc = idx.sync_from_disk(&root).unwrap();
        let inc_ms = t_inc.elapsed().as_secs_f64() * 1000.0;

        let queries = [
            "architecture",
            "rust",
            "дизайн",
            "tag:rust",
            "status:in_progress",
            "path:projects",
            "tag:rust architecture",
            "sqlite fts5",
            "benchmark",
            "nonexistent_xyz",
        ];
        let mut search_total_ms = 0.0f64;
        let mut search_max_ms = 0.0f64;
        let mut total_hits = 0usize;
        for _round in 0..5 {
            for q in queries {
                let ts = Instant::now();
                let hits = idx.search(q).unwrap();
                let ms = ts.elapsed().as_secs_f64() * 1000.0;
                search_total_ms += ms;
                if ms > search_max_ms {
                    search_max_ms = ms;
                }
                total_hits += hits.len();
            }
        }
        let search_avg_ms = search_total_ms / 50.0;

        let t_notes = Instant::now();
        let notes = idx.list_notes().unwrap();
        let notes_ms = t_notes.elapsed().as_secs_f64() * 1000.0;

        let t_tasks = Instant::now();
        let tasks = idx.list_tasks().unwrap();
        let tasks_ms = t_tasks.elapsed().as_secs_f64() * 1000.0;

        let t_cols = Instant::now();
        let collections = idx.list_collections().unwrap();
        let cols_ms = t_cols.elapsed().as_secs_f64() * 1000.0;

        let t_links = Instant::now();
        let links = idx.list_all_links().unwrap();
        let links_ms = t_links.elapsed().as_secs_f64() * 1000.0;

        let t_graph = Instant::now();
        let mut graph = crate::ui::graph_view::GraphState::default();
        graph.rebuild(&notes, &collections, &links);
        let graph_ms = t_graph.elapsed().as_secs_f64() * 1000.0;

        let (ram_ws_after, ram_priv_after) = current_ram_mb();

        println!(
                "\n=== STRESS SCALE: {note_count} notes, {board_count} boards, {canvas_count} canvases ==="
            );
        println!("Vault on disk:      {vault_mb:.2} MB (generated in {gen_ms:.1} ms)");
        println!(
            "Cold sync+open:     {cold_ms:.1} ms (added {}, index.db: {db_mb:.2} MB)",
            cold.changed_paths.len()
        );
        println!("Warm sync (0 chg):  {warm_ms:.1} ms");
        println!(
            "Incr sync (10 chg): {inc_ms:.1} ms (updated {})",
            inc.changed_paths.len()
        );
        println!(
                "FTS5 search (50x):  avg {search_avg_ms:.2} ms | max {search_max_ms:.2} ms (total hits: {total_hits})"
            );
        println!(
                "Load lists:         notes={} ({notes_ms:.2} ms), tasks={} ({tasks_ms:.2} ms), cols={} ({cols_ms:.2} ms), links={} ({links_ms:.2} ms)",
                notes.len(),
                tasks.len(),
                collections.len(),
                links.len()
            );
        println!("Graph rebuild:      {graph_ms:.2} ms");
        println!(
            "RAM WorkingSet:     {ram_ws_before:.1} -> {ram_ws_after:.1} MB (delta +{:.1} MB)",
            (ram_ws_after - ram_ws_before).max(0.0)
        );
        println!(
            "RAM PrivateBytes:   {ram_priv_before:.1} -> {ram_priv_after:.1} MB (delta +{:.1} MB)",
            (ram_priv_after - ram_priv_before).max(0.0)
        );

        drop(graph);
        drop(links);
        drop(collections);
        drop(tasks);
        drop(notes);
        drop(idx);
        drop(guard);
        assert!(
            !root.exists(),
            "temp stress vault must be deleted cleanly: {}",
            root.display()
        );
    }

    // Crypto benchmark on ~10 KB note
    let plain_10k = "Secret benchmark payload line with Cyrillic и ASCII.\n".repeat(180);
    let t_enc = Instant::now();
    let cipher = krono_core::crypto::encrypt_note_str(&plain_10k, "strong-stress-pass").unwrap();
    let enc_ms = t_enc.elapsed().as_secs_f64() * 1000.0;

    let t_dec = Instant::now();
    let decrypted = krono_core::crypto::decrypt_note_str(&cipher, "strong-stress-pass").unwrap();
    let dec_ms = t_dec.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(&*decrypted, &plain_10k);
    println!(
            "\n=== CRYPTO BENCHMARK (~10 KB note, Argon2id + ChaCha20Poly1305) ===\nEncrypt: {enc_ms:.1} ms | Decrypt: {dec_ms:.1} ms"
        );

    run_scale(1_000, 20, 10);
    run_scale(5_000, 50, 20);
}

#[test]
fn migrates_legacy_db_without_fts_map_without_duplicates() {
    let mut idx = VaultIndex::open_in_memory();
    let doc1 = NoteDocument::parse("---\ntitle: Legacy\n---\nOld content", "Legacy");
    idx.upsert_note("legacy.md", &doc1, 100, 32).unwrap();

    // Simulate pre-v0.3.0 DB: notes_fts has the row, fts_map does not
    idx.conn.execute("DELETE FROM fts_map", []).unwrap();
    idx.init_schema().unwrap();

    let doc2 = NoteDocument::parse("---\ntitle: Legacy\n---\nUpdated content", "Legacy");
    idx.upsert_note("legacy.md", &doc2, 200, 36).unwrap();

    let count: i64 = idx
        .conn
        .query_row(
            "SELECT COUNT(*) FROM notes_fts WHERE path = ?1",
            params!["legacy.md"],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn indexes_task_completed_at_from_marker_and_daily_path() {
    let mut idx = VaultIndex::open_in_memory();
    let note = NoteDocument::parse(
        "- [x] Выполнено по маркеру ✅ 2026-11-20\n- [ ] Открытая\n",
        "Tasks Note",
    );
    idx.upsert_note("tasks.md", &note, 1_763_800_000, 50)
        .unwrap();

    let daily = NoteDocument::parse("- [x] Из дневника\n", "2026-11-19");
    idx.upsert_note("daily/2026/11/2026-11-19.md", &daily, 1_763_800_000, 30)
        .unwrap();

    let rows = idx.list_tasks().unwrap();
    let t_marker = rows
        .iter()
        .find(|r| r.path == "tasks.md" && r.done)
        .unwrap();
    assert_eq!(t_marker.completed_at, SimpleDate::from_ymd(2026, 11, 20));
    let t_open = rows
        .iter()
        .find(|r| r.path == "tasks.md" && !r.done)
        .unwrap();
    assert_eq!(t_open.completed_at, None);
    let t_daily = rows
        .iter()
        .find(|r| r.path == "daily/2026/11/2026-11-19.md")
        .unwrap();
    assert_eq!(t_daily.completed_at, SimpleDate::from_ymd(2026, 11, 19));
}

#[test]
fn search_matches_cyrillic_tag_prefix() {
    let mut idx = VaultIndex::open_in_memory();
    let n1 = NoteDocument::parse(
        "---\ntitle: Фильмы\ntags: [кинотека]\n---\nСписок фильмов",
        "Фильмы",
    );
    let n2 = NoteDocument::parse(
        "---\ntitle: Книги\ntags: [литература]\n---\nСписок книг",
        "Книги",
    );
    idx.upsert_note("movies.md", &n1, 100, 40).unwrap();
    idx.upsert_note("books.md", &n2, 101, 40).unwrap();

    let hits = idx.search("tag:кин").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "movies.md");

    let hash_hits = idx.search("#ЛИТ").unwrap();
    assert_eq!(hash_hits.len(), 1);
    assert_eq!(hash_hits[0].path, "books.md");
}

#[test]
fn shared_index_contract_select_and_dir_scope_match_mcp() {
    use krono_core::index_schema::{DirScope, NOTES_FTS_SELECT, NOTES_TABLE};

    let idx = VaultIndex::open_in_memory_checked().unwrap();
    for path in ["notes/plan.md", "notes-secret/private.md"] {
        idx.conn
                .execute(
                    &format!(
                        "INSERT INTO {NOTES_TABLE} (path, title, status, tags, excerpt, modified, size, word_count, pinned, board_order, blob_sha, encrypted)
                         VALUES (?1, ?2, 'todo', '[\"work\"]', 'snippet', 100, 40, 3, 0, 0, '', 0)"
                    ),
                    params![path, "План"],
                )
                .unwrap();
        idx.conn
            .execute(
                "INSERT INTO notes_fts (path, title, tags, body) VALUES (?1, ?2, ?3, ?4)",
                params![path, "План", "work", "Локальный MCP stdio"],
            )
            .unwrap();
    }

    let scope = DirScope::for_dirs(&["notes"]);
    let sql = format!("{NOTES_FTS_SELECT}{}", scope.clause);
    let mut values: Vec<rusqlite::types::Value> =
        vec![rusqlite::types::Value::Text("stdio".to_string())];
    values.extend(
        scope
            .params
            .iter()
            .cloned()
            .map(rusqlite::types::Value::Text),
    );

    let mut stmt = idx.conn.prepare(&sql).unwrap();
    let rows: Vec<(String, String)> = stmt
        .query_map(rusqlite::params_from_iter(values.iter()), |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap()
        .flatten()
        .collect();

    assert_eq!(rows.len(), 1, "sibling prefix must be excluded");
    assert_eq!(rows[0].0, "notes/plan.md");
}

#[test]
fn open_for_vault_returns_err_when_krono_dir_is_blocked() {
    let dir = std::env::temp_dir().join(format!("krono_idx_blocked_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".krono"), "not a directory").unwrap();
    let res = VaultIndex::open_for_vault(&dir);
    let _ = fs::remove_dir_all(&dir);
    assert!(
        res.is_err(),
        "open_for_vault must not fall back to in_memory"
    );
}

#[test]
fn rebuild_from_disk_clears_stale_tasks_and_fts_map() {
    let dir = std::env::temp_dir().join(format!("krono_idx_rebuild_clean_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.md"), "---\ntitle: A\n---\n\n- [ ] Old task\n").unwrap();
    fs::write(
        dir.join("b.md"),
        "---\ntitle: B\n---\n\nUniqueRebuildNeedle\n",
    )
    .unwrap();

    let mut idx = VaultIndex::open_for_vault(&dir).unwrap();
    idx.sync_from_disk(&dir).unwrap();
    assert_eq!(idx.list_tasks().unwrap().len(), 1);

    fs::remove_file(dir.join("a.md")).unwrap();
    idx.rebuild_from_disk(&dir).unwrap();

    let tasks = idx.list_tasks().unwrap();
    assert!(
        tasks.is_empty(),
        "deleted note task must not survive rebuild: {tasks:?}"
    );
    let hits = idx.search("UniqueRebuildNeedle").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "b.md");

    drop(idx);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn backlinks_query_uses_lower_target_index_and_search_returns_snippet() {
    let dir = std::env::temp_dir().join(format!("krono_idx_plan_snip_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("target.md"),
        "---\ntitle: Target Note\n---\n\nBody.\n",
    )
    .unwrap();
    fs::write(
        dir.join("ref.md"),
        "---\ntitle: Ref Note\n---\n\nSee [[TARGET NOTE]] and UniqueSnippetNeedle here.\n",
    )
    .unwrap();

    let mut idx = VaultIndex::open_for_vault(&dir).unwrap();
    idx.sync_from_disk(&dir).unwrap();

    let mut plan_stmt = idx
        .conn
        .prepare(
            "EXPLAIN QUERY PLAN
                 SELECT l.source_path
                 FROM links l
                 WHERE lower(l.target_raw) = lower(?1)",
        )
        .unwrap();
    let details: Vec<String> = plan_stmt
        .query_map(params!["target note"], |row| row.get::<_, String>(3))
        .unwrap()
        .flatten()
        .collect();
    assert!(
        details.iter().any(|d| d.contains("idx_links_target_lower")),
        "expected idx_links_target_lower in query plan: {details:?}"
    );

    let hits = idx.search("UniqueSnippetNeedle").unwrap();
    assert_eq!(hits.len(), 1);
    assert!(
        hits[0].snippet.contains("UniqueSnippetNeedle"),
        "expected inline FTS5 snippet, got: {:?}",
        hits[0].snippet
    );

    drop(plan_stmt);
    drop(idx);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn english_vocab_is_indexed_for_unsynced_count_without_polluting_collections() {
    let dir = std::env::temp_dir().join(format!(
        "krono_english_sync_count_test_{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("english")).unwrap();

    let rel = "english/vocab.english.json";
    let mut doc = krono_core::english::EnglishVocabDoc::default();
    krono_core::english::add_entry_if_new(
        &mut doc,
        "serendipity",
        "счастливая случайность",
        "",
        "",
        "",
        "",
        "",
        1,
    );
    let (modified, size) = crate::storage::vault::save_english_vocab(&dir, rel, &doc).unwrap();

    let mut idx = VaultIndex::open_in_memory();
    idx.sync_from_disk(&dir).unwrap();
    assert!(idx.list_collections().unwrap().is_empty());
    assert_eq!(idx.count_unsynced_changes(), 1);

    let raw = fs::read(dir.join(rel)).unwrap();
    let sha = git_blob_sha1(&normalize_lf_bytes(&raw));
    let mut base = HashMap::new();
    base.insert(rel.to_string(), sha);
    idx.save_sync_state(&base).unwrap();
    assert_eq!(idx.count_unsynced_changes(), 0);

    krono_core::english::add_entry_if_new(
        &mut doc,
        "ephemeral",
        "мимолётный",
        "",
        "",
        "",
        "",
        "",
        2,
    );
    let (m2, s2) = crate::storage::vault::save_english_vocab(&dir, rel, &doc).unwrap();
    assert!(m2 >= modified);
    assert!(s2 > size);
    idx.upsert_english_vocab(rel, &doc, m2, s2).unwrap();
    assert_eq!(idx.count_unsynced_changes(), 1);

    drop(idx);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mutation_seq_catches_local_save_between_prepare_and_apply() {
    let dir = std::env::temp_dir().join(format!(
        "krono_idx_mut_seq_test_{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.md"), "---\ntitle: Old\n---\n\nold body\n").unwrap();

    let mut idx = VaultIndex::open_in_memory();
    idx.sync_from_disk(&dir).unwrap();
    let base_seq = idx.mutation_seq();
    let fps = idx.snapshot_index_fingerprints().unwrap();
    let stale_batch = prepare_disk_sync_batch(&dir, &fps, &["a.md".into()], false).unwrap();

    // Concurrent local save happens while background prepare was running
    let fresh_doc = NoteDocument::parse("---\ntitle: Fresh\n---\n\nfresh body\n", "a");
    let (m2, s2) = crate::storage::vault::save_note(&dir, "a.md", &fresh_doc).unwrap();
    idx.upsert_note("a.md", &fresh_doc, m2, s2).unwrap();

    assert_ne!(
        idx.mutation_seq(),
        base_seq,
        "local upsert must advance mutation_seq so stale prepared batch is rejected"
    );
    drop(stale_batch);
    let notes = idx.list_notes().unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].title, "Fresh");

    let _ = fs::remove_dir_all(&dir);
}
