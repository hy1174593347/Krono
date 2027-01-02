// krono_desktop 的 app__mod 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/mod.rs (mod tests)

use super::*;

#[test]
fn compute_debounce_remaining_uses_exact_clamped_deadline() {
    let delay = Duration::from_millis(1200);
    assert_eq!(compute_debounce_remaining(delay, delay), None);
    assert_eq!(
        compute_debounce_remaining(delay + Duration::from_secs(1), delay),
        None
    );
    assert_eq!(
        compute_debounce_remaining(Duration::from_millis(900), delay),
        Some(Duration::from_millis(300))
    );
    assert_eq!(
        compute_debounce_remaining(Duration::from_millis(1199), delay),
        Some(Duration::from_millis(16))
    );
    assert_ne!(
        compute_debounce_remaining(Duration::from_millis(900), delay),
        Some(Duration::from_millis(350))
    );
}

#[test]
fn min_some_duration_ignores_none_for_non_note_autosave() {
    let a = Duration::from_millis(300);
    let b = Duration::from_millis(120);
    assert_eq!(min_some_duration(None, Some(a)), Some(a));
    assert_eq!(min_some_duration(Some(a), None), Some(a));
    assert_eq!(min_some_duration(Some(a), Some(b)), Some(b));
    assert_eq!(min_some_duration(None, None), None);
}

#[test]
fn compute_frame_pace_sleep_has_no_spin_wait() {
    assert_eq!(
        compute_frame_pace_sleep(crate::config::FrameRateMode::AutoVsync, Duration::ZERO),
        None
    );
    assert_eq!(
        compute_frame_pace_sleep(crate::config::FrameRateMode::Uncapped, Duration::ZERO),
        None
    );
    assert_eq!(
        compute_frame_pace_sleep(
            crate::config::FrameRateMode::Hz144,
            Duration::from_micros(6_944)
        ),
        None
    );
    assert_eq!(
        compute_frame_pace_sleep(
            crate::config::FrameRateMode::Hz240,
            Duration::from_micros(5_000)
        ),
        None
    );
    assert_eq!(
        compute_frame_pace_sleep(
            crate::config::FrameRateMode::Hz144,
            Duration::from_micros(5_944)
        ),
        Some(Duration::from_micros(1_000))
    );
    assert_eq!(
        compute_frame_pace_sleep(
            crate::config::FrameRateMode::Hz240,
            Duration::from_micros(3_667)
        ),
        Some(Duration::from_micros(500))
    );
    assert_eq!(
        compute_frame_pace_sleep(
            crate::config::FrameRateMode::Hz240,
            Duration::from_micros(3_668)
        ),
        None
    );
}

#[test]
fn safe_overwrite_guard_checks_baseline_and_banner_version() {
    let present = |sha: &str| DiskFileState::Present {
        modified: 1,
        size: 1,
        blob_sha: sha.into(),
    };
    assert!(
        check_safe_to_overwrite(Ok(present("a")), BaselineSha::Known("a"), None, false).is_ok()
    );
    assert!(
        matches!(check_safe_to_overwrite(Ok(present("b")), BaselineSha::Known("a"), None, false), Err((FlushFailureReason::Conflict, Some(Some(sha)))) if sha == "b")
    );
    let shown = Some("b".into());
    assert!(check_safe_to_overwrite(
        Ok(present("b")),
        BaselineSha::Known("a"),
        Some(&shown),
        true
    )
    .is_ok());
    assert!(
        matches!(check_safe_to_overwrite(Ok(present("c")), BaselineSha::Known("a"), Some(&shown), true), Err((FlushFailureReason::Conflict, Some(Some(sha)))) if sha == "c")
    );
    assert!(matches!(
        check_safe_to_overwrite(
            Ok(DiskFileState::Missing),
            BaselineSha::Known("a"),
            None,
            false
        ),
        Err((FlushFailureReason::Conflict, Some(None)))
    ));
    assert!(
        matches!(check_safe_to_overwrite(Err("temporary".into()), BaselineSha::Unknown, None, true), Err((FlushFailureReason::DiskReadError(e), None)) if e == "temporary")
    );
}

#[test]
fn sync_backoff_grows_to_ten_minutes_plus_jitter() {
    for salt in 0..20 {
        let delays = (1..=7)
            .map(|failures| super::KronoApp::compute_sync_backoff_secs(failures, salt))
            .collect::<Vec<_>>();
        assert_eq!(
            delays,
            [30, 60, 120, 300, 600, 600, 600].map(|base| base + salt % 10)
        );
    }
    assert_eq!(super::KronoApp::compute_sync_backoff_secs(0, 0), 30);
}

#[test]
fn autolock_decision_expires_before_activity_reset() {
    assert_eq!(
        vault_crypto::evaluate_autolock(true, 1, Duration::from_secs(60)),
        vault_crypto::AutolockDecision::LockNow
    );
    assert_eq!(
        vault_crypto::evaluate_autolock(true, 1, Duration::from_secs(30)),
        vault_crypto::AutolockDecision::Wait(Duration::from_secs(30))
    );
    assert_eq!(
        vault_crypto::evaluate_autolock(true, 0, Duration::from_secs(60)),
        vault_crypto::AutolockDecision::Disabled
    );
    assert_eq!(
        vault_crypto::evaluate_autolock(false, 1, Duration::from_secs(60)),
        vault_crypto::AutolockDecision::Disabled
    );
}

#[test]
fn dirty_caches_masks_exclude_disk_folder_scan_on_content_save() {
    assert!(DirtyCaches::NOTE_CONTENT_SAVE.contains(DirtyCaches::NOTES));
    assert!(DirtyCaches::NOTE_CONTENT_SAVE.contains(DirtyCaches::TASKS));
    assert!(DirtyCaches::NOTE_CONTENT_SAVE.contains(DirtyCaches::LINKS));
    assert!(!DirtyCaches::NOTE_CONTENT_SAVE.contains(DirtyCaches::FOLDERS));
    assert!(!DirtyCaches::NOTE_CONTENT_SAVE.contains(DirtyCaches::COLLECTIONS));
    assert!(!DirtyCaches::COLLECTION_SAVE.contains(DirtyCaches::FOLDERS));
    assert!(DirtyCaches::ALL.contains(DirtyCaches::FOLDERS));
}

fn test_vault_dir(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("krono_app_{tag}_{}_{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

impl super::KronoApp {
    pub(crate) fn new_for_test(vault_dir: std::path::PathBuf) -> Self {
        let mut config = crate::config::AppConfig {
            vault_dir: vault_dir.clone(),
            ..Default::default()
        };
        config.language = crate::i18n::Lang::En;
        let palette = crate::ui::theme::ThemePalette::for_preset_styled(
            config.theme,
            config.accent,
            config.effective_surface_style(),
        );
        let mut index = crate::storage::index::VaultIndex::open_for_vault(&vault_dir).unwrap();
        let _ = index.sync_from_disk(&vault_dir);
        let ctx = eframe::egui::Context::default();
        let watcher = crate::storage::watcher::VaultWatcher::spawn(vault_dir.clone(), ctx.clone());
        let (tmdb_tx, tmdb_rx) = std::sync::mpsc::channel();
        let today = today_local();
        let mut app = Self {
            config,
            palette,
            index,
            watcher,
            sync_worker: SyncWorker::new(),
            git_ui: Default::default(),
            index_refresh_worker: index_refresh::IndexRefreshWorker::new(ctx.clone()),
            startup_probe_rx: None,
            vault: VaultCaches::default(),
            note: ActiveNoteState::default(),
            sidebar: SidebarFilterState {
                calendar_year: today.year,
                calendar_month: today.month,
                ..Default::default()
            },
            modals: ModalDialogsState::default(),
            input: InputTelemetryState::for_palette(palette),
            active_collection: CollectionEditorState::default(),
            active_canvas: CanvasEditorState::default(),
            active_mindmap: Default::default(),
            was_mindmap_view: false,
            active_storyboard: StoryboardEditorState::default(),
            active_english: crate::ui::english::state::EnglishHubState::default(),
            image_cache: ImageTextureCache::default(),
            cover_cache: CoverCache::new(vault_dir.clone()),
            spellchecker: crate::spellcheck::SpellChecker::new(&vault_dir),
            pending_image_pick: None,
            pending_export: None,
            graph_state: GraphState::default(),
            view_mode: ViewMode::Editor,
            previous_view_mode: ViewMode::Editor,
            editor_mode: EditorMode::Edit,
            vault_ui_state: crate::config::VaultUiState::default(),
            table_ui: TableFilterUiState::default(),
            board_ui: BoardQuickAddState::default(),
            tasks_view_state: TasksViewState::default(),
            task_notifier: TaskNotificationTracker::default(),
            cmd_palette: CommandPaletteState::default(),
            settings_ui: SettingsUiState {
                tab: SettingsTab::General,
                recording_shortcut: None,
                vault_draft: vault_dir.to_string_lossy().to_string(),
                has_saved_github_token: false,
                has_saved_tmdb_token: false,
                token_replace_mode: false,
                token_draft: Zeroizing::new(String::new()),
                tmdb_token_replace_mode: false,
                tmdb_token_draft: Zeroizing::new(String::new()),
                test_feedback: None,
                snippet_draft: SnippetDraftState::default(),
            },
            sync_ui: SyncRuntimeState {
                last_sync_ts: None,
                last_sync_commit: None,
                last_auto_sync_check: Instant::now(),
                next_sync_attempt_at: None,
                consecutive_sync_failures: 0,
                last_bg_sync_error: None,
                last_sync_attempt_at: None,
                vault_epoch: 1,
                last_save_at_sync_start: None,
                sync_angle: 0.0,
                pending_sync_changes: 0,
                pending_local_sync_reconcile: false,
                pending_local_sync_commits: HashMap::new(),
                conflict_dialog: None,
                conflict_resolutions: HashMap::new(),
            },
            responsive: ResponsiveDrawerState::default(),
            nav: NavHistoryState::default(),
            vault_map: VaultMapState::default(),
            asset_audit: Vec::new(),
            asset_audit_only_unused: false,
            update_worker: UpdateWorker::new(),
            startup_update_check_at: None,
            available_update: None,
            update_status_msg: None,
            scratchpad: ScratchpadState::default(),
            floating_note: Default::default(),
            tray: crate::tray::SystemTrayHandle::noop(),
            zen_mode: false,
            applied_custom_titlebar: false,
            split: split::SplitViewState::default(),
            history: history::HistoryState::default(),
            vault_crypto: vault_crypto::VaultCryptoState::default(),
            tmdb_tx,
            tmdb_rx,
            #[cfg(debug_assertions)]
            shot_runner: None,
        };
        app.reload_index_caches();
        app
    }
}

#[test]
fn external_conflict_blocks_note_autosave() {
    let dir = test_vault_dir("c07");
    let mut app = super::KronoApp::new_for_test(dir.clone());
    app.note.dirty = true;
    app.note.external_conflict = true;
    assert!(!app.should_auto_save_note());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn autosave_runs_even_when_legacy_config_has_auto_save_disabled() {
    let cfg: crate::config::AppConfig =
        serde_json::from_str(r#"{"auto_save_enabled": false}"#).unwrap();
    assert!(!cfg.auto_save_enabled);

    let dir = test_vault_dir("seamless_legacy_cfg");
    let mut app = super::KronoApp::new_for_test(dir.clone());
    app.config = cfg;
    app.note.dirty = true;
    app.note.external_conflict = false;
    assert!(app.should_auto_save_note());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn focus_loss_flushes_dirty_note_but_respects_external_conflict() {
    let dir = test_vault_dir("seamless_focus_loss");
    std::fs::write(dir.join("n.md"), "---\ntitle: N\n---\n\ninitial\n").unwrap();
    let mut app = super::KronoApp::new_for_test(dir.clone());
    app.open_note("n.md");

    app.note.current_doc.body = "FOCUS_FLUSHED_BODY".to_string();
    app.note.dirty = true;
    app.note.external_conflict = false;

    app.handle_window_lifecycle(&egui::Context::default(), Some(true), false);
    app.handle_window_lifecycle(&egui::Context::default(), Some(false), false);

    let disk = std::fs::read_to_string(dir.join("n.md")).unwrap();
    assert!(disk.contains("FOCUS_FLUSHED_BODY"));
    assert!(!app.note.dirty);

    std::fs::write(
        dir.join("n.md"),
        "---\ntitle: N\n---\n\nEXTERNAL_DISK_VERSION\n",
    )
    .unwrap();
    app.note.current_doc.body = "LOCAL_CONFLICT_EDIT".to_string();
    app.note.dirty = true;
    app.note.external_conflict = true;

    app.handle_window_lifecycle(&egui::Context::default(), Some(true), false);
    app.handle_window_lifecycle(&egui::Context::default(), Some(false), false);

    let disk_after = std::fs::read_to_string(dir.join("n.md")).unwrap();
    assert!(disk_after.contains("EXTERNAL_DISK_VERSION"));
    assert!(!disk_after.contains("LOCAL_CONFLICT_EDIT"));
    assert!(app.note.dirty);
    assert!(app.note.external_conflict);

    let _ = std::fs::remove_dir_all(&dir);
}

fn commit_fixture(name: &str) -> KronoApp {
    use crate::storage::vault::{save_canvas, save_collection, save_storyboard};
    let dir = test_vault_dir(name);
    std::fs::write(dir.join("main.md"), "initial").unwrap();
    std::fs::write(dir.join("right.md"), "- [ ] background\n").unwrap();
    save_collection(&dir, "test.board.json", &Default::default()).unwrap();
    save_canvas(&dir, "test.canvas", &Default::default()).unwrap();
    save_storyboard(&dir, "test.storyboard.json", &Default::default()).unwrap();
    KronoApp::new_for_test(dir)
}

fn assert_disk_baseline(app: &KronoApp, path: &str) {
    let text = std::fs::read_to_string(app.config.vault_dir.join(path)).unwrap();
    assert_eq!(
        app.vault.open_doc_saved_shas[path],
        crate::storage::vault::compute_text_blob_sha(&text),
        "{path}"
    );
}

#[test]
fn opening_documents_records_baseline_without_bumping_local_commit() {
    let mut app = commit_fixture("commit_open");
    app.open_note("main.md");
    app.open_collection("test.board.json");
    app.open_canvas("test.canvas");
    app.open_storyboard("test.storyboard.json");
    for path in [
        "main.md",
        "test.board.json",
        "test.canvas",
        "test.storyboard.json",
    ] {
        assert_disk_baseline(&app, path);
    }
    assert_eq!(app.input.save_revision, 0);
    assert!(app.input.last_local_save_at().is_none());
    let _ = std::fs::remove_dir_all(&app.config.vault_dir);
}

#[test]
fn document_save_matrix_commits_once_per_save_across_all_types() {
    use super::split::SplitContent;
    let mut app = commit_fixture("commit_save");
    fn check(app: &mut KronoApp, path: &str, revision: u64) {
        assert_eq!(app.input.save_revision, revision, "{path}");
        assert!(app.input.last_local_save_at().is_some());
        assert_disk_baseline(app, path);
        app.input.clear_last_local_save();
    }
    app.open_note("main.md");
    app.note.current_doc.body = "edited".into();
    app.note.dirty = true;
    app.save_current_note_guarded(false, false).unwrap();
    assert!(!app.note.dirty && !app.note.external_conflict);
    check(&mut app, "main.md", 1);

    app.open_in_split(NavTarget::Note("right.md".into()));
    let Some(SplitContent::Note(n)) = &mut app.split.right else {
        panic!("missing split note")
    };
    n.doc.body = "edited right".into();
    n.dirty = true;
    app.save_split_pane_guarded(false).unwrap();
    assert!(
        matches!(&app.split.right, Some(SplitContent::Note(n)) if !n.dirty && !n.external_conflict)
    );
    check(&mut app, "right.md", 2);

    app.open_collection("test.board.json");
    app.active_collection.doc.title = "edited board".into();
    app.active_collection.dirty = true;
    app.save_current_collection_guarded(false).unwrap();
    assert!(!app.active_collection.dirty && !app.active_collection.external_conflict);
    check(&mut app, "test.board.json", 3);

    app.open_canvas("test.canvas");
    app.active_canvas.doc.title = "edited canvas".into();
    app.active_canvas.dirty = true;
    app.save_current_canvas_guarded(false).unwrap();
    assert!(!app.active_canvas.dirty && !app.active_canvas.external_conflict);
    check(&mut app, "test.canvas", 4);

    app.open_storyboard("test.storyboard.json");
    app.active_storyboard.doc.title = "edited script".into();
    app.active_storyboard.dirty = true;
    app.save_current_storyboard_guarded(false).unwrap();
    assert!(!app.active_storyboard.dirty && !app.active_storyboard.external_conflict);
    check(&mut app, "test.storyboard.json", 5);

    crate::storage::vault::save_english_vocab(
        &app.config.vault_dir,
        "words.english.json",
        &Default::default(),
    )
    .unwrap();
    app.load_english_vocab_or_migrate("words.english.json", "legacy.table.json");
    app.active_english.vocab_path = Some("words.english.json".into());
    app.active_english.doc.daily_goal = 37;
    app.active_english.dirty = true;
    app.save_current_english_vocab_guarded(false).unwrap();
    assert!(!app.active_english.dirty && !app.active_english.external_conflict);
    check(&mut app, "words.english.json", 6);
    let _ = std::fs::remove_dir_all(&app.config.vault_dir);
}

#[test]
fn save_with_filename_change_commits_final_path_once() {
    let mut app = commit_fixture("commit_rename");
    app.open_note("main.md");
    app.note.current_doc.frontmatter.title = "Renamed".into();
    app.note.dirty = true;
    app.save_current_note_guarded(true, false).unwrap();
    assert_eq!(app.input.save_revision, 1);
    assert_eq!(app.note.selected_path.as_deref(), Some("renamed.md"));
    assert_disk_baseline(&app, "renamed.md");
    let _ = std::fs::remove_dir_all(&app.config.vault_dir);
}

#[test]
fn failed_saves_never_commit_or_clear_dirty_or_bump_revision() {
    let mut app = commit_fixture("commit_failure");
    app.open_note("main.md");
    app.open_collection("test.board.json");
    app.open_canvas("test.canvas");
    let baselines = app.vault.open_doc_saved_shas.clone();
    for path in ["main.md", "test.board.json", "test.canvas"] {
        std::fs::write(app.config.vault_dir.join(path), "external").unwrap();
    }
    app.note.dirty = true;
    assert_eq!(
        app.save_current_note_guarded(false, false),
        Err(FlushFailureReason::Conflict)
    );
    assert!(app.note.dirty && app.note.external_conflict);
    app.note.selected_path = Some("locked.md.enc".into());
    app.note.external_conflict = false;
    assert_eq!(
        app.save_current_note_guarded(false, false),
        Err(FlushFailureReason::LockedVault)
    );
    assert!(app.note.dirty);
    app.active_collection.dirty = true;
    assert_eq!(
        app.save_current_collection_guarded(false),
        Err(FlushFailureReason::Conflict)
    );
    assert!(app.active_collection.dirty && app.active_collection.external_conflict);
    app.active_canvas.dirty = true;
    assert_eq!(
        app.save_current_canvas_guarded(false),
        Err(FlushFailureReason::Conflict)
    );
    assert!(app.active_canvas.dirty && app.active_canvas.external_conflict);
    assert_eq!(app.input.save_revision, 0);
    assert!(app.input.last_local_save_at().is_none());
    assert_eq!(app.vault.open_doc_saved_shas, baselines);
    let _ = std::fs::remove_dir_all(&app.config.vault_dir);
}

#[test]
fn background_task_toggle_and_bulk_replace_commit_via_on_local_commit() {
    let mut app = commit_fixture("commit_background");
    app.open_note("main.md");
    app.toggle_vault_task("right.md", 0);
    assert_eq!(app.input.save_revision, 1);
    assert!(app.input.last_local_save_at().is_some());
    app.input.clear_last_local_save();
    app.modals.global_replace.find = "background".into();
    app.modals.global_replace.replace = "changed".into();
    app.scan_global_replace();
    app.apply_global_replace();
    assert_eq!(app.input.save_revision, 2);
    assert!(app.input.last_local_save_at().is_some());
    let saved = app.input.last_local_save_at();
    app.apply_global_replace();
    assert_eq!(app.input.save_revision, 2);
    assert_eq!(app.input.last_local_save_at(), saved);
    let _ = std::fs::remove_dir_all(&app.config.vault_dir);
}

#[test]
fn autosave_updates_pending_sync_changes() {
    let dir = test_vault_dir("seamless_sync_count");
    std::fs::write(dir.join("sync.md"), "---\ntitle: Sync\n---\n\nv1\n").unwrap();
    let mut app = super::KronoApp::new_for_test(dir.clone());
    app.config.github_repo = "owner/repo".to_string();
    app.settings_ui.has_saved_github_token = true;

    app.open_note("sync.md");
    app.note.current_doc.body = "v2_edited".to_string();
    app.note.dirty = true;
    app.save_current_note();

    assert!(app.sync_ui.pending_sync_changes > 0);
    assert!(app.input.last_local_save_at().is_some());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn encrypted_conflict_copy_stays_encrypted_and_out_of_fts() {
    let dir = test_vault_dir("c08");
    let mut app = super::KronoApp::new_for_test(dir.clone());
    let pw = "secret-pass-123";
    let doc = krono_core::note::NoteDocument::parse("initial body", "Secret");
    app.save_encrypted_note_doc("secret.md.enc", &doc, pw)
        .unwrap();
    app.vault_crypto.master_password = Some(zeroize::Zeroizing::new(pw.to_string()));
    app.note.selected_path = Some("secret.md.enc".to_string());
    app.note.current_doc =
        krono_core::note::NoteDocument::parse("TOP_SECRET_CONFLICT_BODY", "Secret");
    app.note.dirty = true;
    app.note.external_conflict = true;

    app.save_external_conflict_copy();

    let conflict_file = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().to_string())
        .find(|n| n.starts_with("secret.conflict-") && n.ends_with(".md.enc"))
        .expect("conflict copy must use .conflict-<ts>.md.enc extension");
    let raw = std::fs::read_to_string(dir.join(&conflict_file)).unwrap();
    assert!(!raw.contains("TOP_SECRET_CONFLICT_BODY"));
    let _env: krono_core::crypto::EncryptedEnvelope = serde_json::from_str(&raw).unwrap();
    let plain = krono_core::crypto::decrypt_note_str(&raw, pw).unwrap();
    assert!(plain.contains("TOP_SECRET_CONFLICT_BODY"));
    assert!(app
        .index
        .search("TOP_SECRET_CONFLICT_BODY")
        .unwrap()
        .is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn close_tab_flushes_dirty_main_and_split_right() {
    let dir = test_vault_dir("c09a");
    std::fs::write(dir.join("a.md"), "---\ntitle: A\n---\n\nold A\n").unwrap();
    std::fs::write(dir.join("b.md"), "---\ntitle: B\n---\n\nold B\n").unwrap();
    let mut app = super::KronoApp::new_for_test(dir.clone());

    app.open_note("a.md");
    app.note.current_doc.body = "SAVED_MAIN_A".to_string();
    app.note.dirty = true;
    app.close_tab_and_update_view(&NavTarget::Note("a.md".into()));
    assert!(std::fs::read_to_string(dir.join("a.md"))
        .unwrap()
        .contains("SAVED_MAIN_A"));

    app.open_note("a.md");
    app.open_in_split(NavTarget::Note("b.md".into()));
    if let Some(crate::app::split::SplitContent::Note(ref mut sn)) = app.split.right {
        sn.doc.body = "SAVED_SPLIT_B".to_string();
        sn.dirty = true;
    }
    app.close_tab_and_update_view(&NavTarget::Note("b.md".into()));
    assert!(std::fs::read_to_string(dir.join("b.md"))
        .unwrap()
        .contains("SAVED_SPLIT_B"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn send_to_daily_preserves_unsaved_open_daily_buffer() {
    let dir = test_vault_dir("c09b");
    let today = today_local();
    let created = crate::storage::vault::create_daily_note_with_template(
        &dir,
        today,
        crate::i18n::Lang::En,
        None,
    )
    .unwrap();
    let day_path = created.day_path;
    let mut app = super::KronoApp::new_for_test(dir.clone());
    app.open_note(&day_path);
    app.note.current_doc.body.push_str("\nUNSAVED_USER_LINE\n");
    app.note.dirty = true;
    app.scratchpad.text = "SCRATCH_ENTRY".to_string();

    let ctx = eframe::egui::Context::default();
    app.handle_scratchpad_action(&ctx, crate::ui::scratchpad::ScratchpadAction::SendToDaily);

    let disk = std::fs::read_to_string(dir.join(&day_path)).unwrap();
    assert!(disk.contains("UNSAVED_USER_LINE"));
    assert!(disk.contains("SCRATCH_ENTRY"));
    assert!(app.note.current_doc.body.contains("UNSAVED_USER_LINE"));
    assert!(app.note.current_doc.body.contains("SCRATCH_ENTRY"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn crypto_modal_unlock_and_create_flush_dirty_note() {
    let dir = test_vault_dir("c09c");
    std::fs::write(dir.join("plain.md"), "---\ntitle: Plain\n---\n\nold\n").unwrap();
    let mut app = super::KronoApp::new_for_test(dir.clone());
    let pw = "pw-12345";
    let sec = krono_core::note::NoteDocument::parse("secret", "Sec");
    app.save_encrypted_note_doc("sec.md.enc", &sec, pw).unwrap();

    app.open_note("plain.md");
    app.note.current_doc.body = "DIRTY_BEFORE_UNLOCK".to_string();
    app.note.dirty = true;
    app.vault_crypto.modal = Some(crate::app::vault_crypto::CryptoModalKind::Unlock {
        target_path: "sec.md.enc".to_string(),
    });
    app.vault_crypto.password_draft = zeroize::Zeroizing::new(pw.to_string());
    app.submit_crypto_modal();
    assert!(std::fs::read_to_string(dir.join("plain.md"))
        .unwrap()
        .contains("DIRTY_BEFORE_UNLOCK"));

    app.open_note("plain.md");
    app.note.current_doc.body = "DIRTY_BEFORE_CREATE_ENC".to_string();
    app.note.dirty = true;
    app.vault_crypto.modal = Some(crate::app::vault_crypto::CryptoModalKind::CreateEncrypted);
    app.vault_crypto.title_draft = "NewEnc".to_string();
    app.submit_crypto_modal();
    assert!(std::fs::read_to_string(dir.join("plain.md"))
        .unwrap()
        .contains("DIRTY_BEFORE_CREATE_ENC"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn move_folder_remaps_open_tabs_split_and_wikilinks() {
    let dir = test_vault_dir("c10");
    std::fs::create_dir_all(dir.join("old")).unwrap();
    std::fs::create_dir_all(dir.join("dest")).unwrap();
    std::fs::write(dir.join("old/note.md"), "---\ntitle: Note\n---\n\nBody\n").unwrap();
    std::fs::write(
        dir.join("old/split_note.md"),
        "---\ntitle: Split\n---\n\nSplit\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("ref.md"),
        "---\ntitle: Ref\n---\n\nSee [[old/note]].\n",
    )
    .unwrap();
    let mut app = super::KronoApp::new_for_test(dir.clone());
    app.open_note("old/note.md");
    app.open_in_split(NavTarget::Note("old/split_note.md".into()));
    app.config.pinned_tabs = vec!["note:old/note.md".to_string()];

    app.move_folder_to_folder("old", "dest");

    assert_eq!(app.note.selected_path.as_deref(), Some("dest/old/note.md"));
    assert!(app
        .nav
        .recent_tabs
        .contains(&NavTarget::Note("dest/old/note.md".into())));
    assert!(app
        .nav
        .tab_mru
        .merged_with(&app.nav.recent_tabs)
        .contains(&NavTarget::Note("dest/old/note.md".into())));
    assert_eq!(
        app.config.pinned_tabs,
        vec!["note:dest/old/note.md".to_string()]
    );
    match app.split.right.as_ref() {
        Some(crate::app::split::SplitContent::Note(sn)) => {
            assert_eq!(sn.path, "dest/old/split_note.md");
        }
        _ => panic!("unexpected split.right"),
    }
    let ref_disk = std::fs::read_to_string(dir.join("ref.md")).unwrap();
    assert!(ref_disk.contains("dest/old/note"), "got: {ref_disk}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bulk_replace_and_english_map_flush_unsaved_buffers() {
    let dir = test_vault_dir("h19c_n03");
    std::fs::write(dir.join("a.md"), "---\ntitle: A\n---\n\n# A\n").unwrap();
    std::fs::write(dir.join("b.md"), "---\ntitle: B\n---\n\nfoo\n").unwrap();
    std::fs::create_dir_all(dir.join("english")).unwrap();
    std::fs::write(dir.join("c1.canvas"), "{}").unwrap();
    std::fs::write(dir.join("english/map.canvas"), "{}").unwrap();

    let mut app = super::KronoApp::new_for_test(dir.clone());
    app.open_note("a.md");
    app.open_in_split(NavTarget::Note("b.md".into()));
    if let Some(crate::app::split::SplitContent::Note(ref mut sn)) = app.split.right {
        sn.doc.body = "UNSAVED_SPLIT foo".to_string();
        sn.dirty = true;
    }
    app.modals.global_replace.find = "foo".to_string();
    app.modals.global_replace.replace = "bar".to_string();
    app.scan_global_replace();
    app.apply_global_replace();
    let b_disk = std::fs::read_to_string(dir.join("b.md")).unwrap();
    assert!(b_disk.contains("UNSAVED_SPLIT bar"), "got: {b_disk}");

    app.open_canvas("c1.canvas");
    app.active_canvas.dirty = true;
    let node = krono_core::canvas::CanvasNode {
        id: "n1".to_string(),
        text: Some("UNSAVED_CANVAS_NODE".to_string()),
        ..Default::default()
    };
    app.active_canvas.doc.nodes.push(node);

    app.load_english_map_canvas("english/map.canvas");
    let c1_disk = std::fs::read_to_string(dir.join("c1.canvas")).unwrap();
    assert!(c1_disk.contains("UNSAVED_CANVAS_NODE"), "got: {c1_disk}");

    let _ = std::fs::remove_dir_all(&dir);
}
