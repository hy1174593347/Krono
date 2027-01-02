// krono_desktop 的 app__sync 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/sync.rs (mod tests)

use super::*;
use krono_core::crypto::encrypt_note_str;
use std::sync::atomic::{AtomicU64, Ordering};

static SYNC_TEST_ID: AtomicU64 = AtomicU64::new(0);

fn temp_vault_dir() -> std::path::PathBuf {
    let id = SYNC_TEST_ID.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("krono_sync_enc_test_{}_{}", std::process::id(), id));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sync_result_waits_for_local_metadata_commit_before_reporting_success() {
    let dir = temp_vault_dir();
    let mut app = KronoApp::new_for_test(dir.clone());
    let ctx = egui::Context::default();
    app.config.github_repo = "owner/repo".into();
    app.config.github_branch = "main".into();
    app.settings_ui.has_saved_github_token = true;
    app.sync_ui.last_sync_ts = Some(10);
    app.sync_ui.last_sync_commit = Some("old-head".into());
    let base = std::collections::HashMap::from([("note.md".into(), "new-base".into())]);
    app.index
        .exec_test_sql(
            "CREATE TRIGGER reject_sync_commit BEFORE INSERT ON meta
                 WHEN NEW.key = 'last_sync_commit'
                 BEGIN SELECT RAISE(ABORT, 'rejected sync commit'); END;",
        )
        .unwrap();
    app.handle_sync_result(
        &ctx,
        SyncRequestIdentity {
            request_id: 1,
            vault_epoch: app.watcher.vault_epoch(),
            repo: app.config.github_repo.clone(),
            branch: app.config.github_branch.clone(),
            origin: SyncOrigin::Manual,
            save_revision: 0,
        },
        Ok(SyncSummary {
            new_base_hashes: base.clone(),
            pushed: 1,
            pulled: 0,
            deleted_local: 0,
            deleted_remote: 0,
            conflicts: Vec::new(),
            head_sha: "new-head".into(),
            pending_conflicts: Vec::new(),
        }),
    );
    let path = crate::sync::github::sync_checkpoint_path(&dir);
    let checkpoint: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let synced_at = checkpoint["synced_at"].as_i64().unwrap();
    assert_eq!(
        checkpoint["base_hashes"],
        serde_json::to_value(&base).unwrap()
    );
    assert_eq!(checkpoint["head_sha"], "new-head");
    assert!(app.sync_ui.pending_local_sync_reconcile);
    assert_eq!(app.sync_ui.last_sync_ts, Some(10));
    assert_eq!(app.sync_ui.last_sync_commit.as_deref(), Some("old-head"));
    let status = strings(app.config.language).sync_index_updating_status;
    assert_eq!(app.sync_ui.last_bg_sync_error.as_deref(), Some(status));
    assert_eq!(app.settings_ui.test_feedback, Some((false, status.into())));
    let toast = app.modals.toasts.last().unwrap();
    assert_eq!(toast.message, status);
    assert!(matches!(toast.kind, ToastKind::Info));
    assert!(app
        .modals
        .toasts
        .iter()
        .all(|toast| !toast.message.starts_with("Git Sync:")));
    assert!(app.index.load_sync_state().unwrap().is_empty());
    assert_eq!(app.index.get_meta("last_sync_time").unwrap(), None);

    assert!(!app.try_reconcile_pending_local_sync());
    assert!(path.is_file());
    assert_eq!(app.sync_ui.consecutive_sync_failures, 2);
    app.index
        .exec_test_sql("DROP TRIGGER reject_sync_commit")
        .unwrap();
    assert!(app.try_reconcile_pending_local_sync());
    assert!(!app.sync_worker.is_busy());
    assert!(!path.exists());
    assert!(!app.sync_ui.pending_local_sync_reconcile);
    assert_eq!(app.sync_ui.last_sync_ts, Some(synced_at));
    assert_eq!(app.sync_ui.last_sync_commit.as_deref(), Some("new-head"));
    assert_eq!(
        app.index
            .load_sync_state_for_target("owner/repo", "main")
            .unwrap(),
        base
    );
    assert_eq!(
        app.index.get_meta("last_sync_time").unwrap(),
        Some(synced_at.to_string())
    );
    assert_eq!(
        app.index.get_meta("last_sync_commit").unwrap().as_deref(),
        Some("new-head")
    );
    assert!(app.sync_ui.last_bg_sync_error.is_none());
    assert!(app.settings_ui.test_feedback.is_none());
    assert!(app.sync_ui.next_sync_attempt_at.is_none());
    drop(app);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pending_commit_survives_failed_checkpoint_and_success_on_another_target() {
    let dir = temp_vault_dir();
    let mut app = KronoApp::new_for_test(dir.clone());
    let ctx = egui::Context::default();
    let checkpoint = crate::sync::github::sync_checkpoint_path(&dir);
    fs::create_dir_all(&checkpoint).unwrap();
    app.config.github_repo = "https://github.com/owner/repo.git".into();
    app.config.github_branch = " main ".into();
    let base = std::collections::HashMap::from([("note.md".into(), "a-base".into())]);
    app.index
        .exec_test_sql(
            "CREATE TRIGGER reject_a_commit BEFORE INSERT ON meta
             WHEN NEW.key = 'last_sync_commit' AND NEW.value = 'a-head'
             BEGIN SELECT RAISE(ABORT, 'rejected a commit'); END;",
        )
        .unwrap();
    let finish = |app: &mut KronoApp, request_id, base, head: &str| {
        app.handle_sync_result(
            &ctx,
            SyncRequestIdentity {
                request_id,
                vault_epoch: app.watcher.vault_epoch(),
                repo: app.config.github_repo.clone(),
                branch: app.config.github_branch.clone(),
                origin: SyncOrigin::Manual,
                save_revision: 0,
            },
            Ok(SyncSummary {
                new_base_hashes: base,
                pushed: 1,
                pulled: 0,
                deleted_local: 0,
                deleted_remote: 0,
                conflicts: Vec::new(),
                head_sha: head.into(),
                pending_conflicts: Vec::new(),
            }),
        );
    };
    finish(&mut app, 1, base.clone(), "a-head");
    assert!(checkpoint.is_dir());
    fs::remove_dir(&checkpoint).unwrap();
    let a_key = ("owner/repo".into(), "main".into());
    let pending = &app.sync_ui.pending_local_sync_commits[&a_key];
    let synced_at = pending.synced_at;
    assert_eq!(pending.base_hashes, base);
    assert_eq!(pending.head_sha, "a-head");
    assert!(app.has_pending_local_sync_reconcile());
    assert!(!app.try_reconcile_pending_local_sync());
    assert_eq!(
        app.sync_ui.pending_local_sync_commits[&a_key].synced_at,
        synced_at
    );
    assert!(app.index.load_sync_state().unwrap().is_empty());
    assert!(!checkpoint.exists());

    app.config.github_branch = "other".into();
    assert!(app.try_reconcile_pending_local_sync());
    let other_base = std::collections::HashMap::from([("note.md".into(), "b-base".into())]);
    finish(&mut app, 2, other_base.clone(), "b-head");
    assert!(!app.has_pending_local_sync_reconcile());
    assert_eq!(
        app.index
            .load_sync_state_for_target("owner/repo", "other")
            .unwrap(),
        other_base
    );
    assert_eq!(app.sync_ui.last_sync_commit.as_deref(), Some("b-head"));

    app.config.github_repo = "owner/repo".into();
    app.config.github_branch = "main".into();
    assert!(app.has_pending_local_sync_reconcile());
    assert!(!app.try_reconcile_pending_local_sync());
    app.index
        .exec_test_sql("DROP TRIGGER reject_a_commit")
        .unwrap();
    assert!(app.try_reconcile_pending_local_sync());
    assert!(app.sync_ui.pending_local_sync_commits.is_empty());
    assert!(!app.has_pending_local_sync_reconcile());
    assert!(!app.sync_worker.is_busy());
    assert!(!checkpoint.exists());
    assert_eq!(
        app.index
            .load_sync_state_for_target("owner/repo", "main")
            .unwrap(),
        base
    );
    assert_eq!(
        app.index.get_meta("last_sync_commit").unwrap().as_deref(),
        Some("a-head")
    );
    assert_eq!(
        app.index.get_meta("last_sync_time").unwrap(),
        Some(synced_at.to_string())
    );
    assert_eq!(app.sync_ui.last_sync_commit.as_deref(), Some("a-head"));
    assert_eq!(app.sync_ui.last_sync_ts, Some(synced_at));
    drop(app);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unreadable_sync_state_aborts_before_starting_worker() {
    let dir = temp_vault_dir();
    let mut app = KronoApp::new_for_test(dir.clone());
    app.config.github_repo = "owner/repo".into();
    app.config.github_branch = "main".into();
    app.settings_ui.has_saved_github_token = true;
    app.index.exec_test_sql("DROP TABLE sync_state").unwrap();

    assert!(!app.trigger_sync_with_origin(&egui::Context::default(), SyncOrigin::Manual));
    assert!(!app.sync_worker.is_busy());
    let status = strings(app.config.language).toast_sync_db_read_failed;
    assert_eq!(app.sync_ui.last_bg_sync_error.as_deref(), Some(status));
    let toast = app.modals.toasts.last().unwrap();
    assert_eq!(toast.message, status);
    assert!(toast.details.as_deref().unwrap().contains("sync_state"));
    drop(app);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn encrypted_reload_updates_doc_with_valid_password() {
    let dir = temp_vault_dir();
    let mut doc = NoteDocument::default();
    doc.frontmatter.title = "Vault Secret".into();
    doc.body = "updated secret body\n".into();
    let enc = encrypt_note_str(&doc.serialize(), "pw-1").unwrap();
    fs::write(dir.join("secret.md.enc"), enc).unwrap();

    let res = reload_encrypted_note_from_disk(&dir, "secret.md.enc", false, Some("pw-1"));
    match res {
        EncryptedReloadOutcome::Updated { doc: loaded, .. } => {
            assert_eq!(loaded.frontmatter.title, "Vault Secret");
            assert_eq!(loaded.body, "updated secret body\n");
        }
        other => panic!("expected Updated, got {other:?}"),
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn encrypted_reload_requests_unlock_when_reencrypted_with_other_password() {
    let dir = temp_vault_dir();
    let enc = encrypt_note_str("# Secret\nnew\n", "other-pw").unwrap();
    fs::write(dir.join("secret.md.enc"), enc).unwrap();

    let res = reload_encrypted_note_from_disk(&dir, "secret.md.enc", false, Some("pw-1"));
    assert_eq!(res, EncryptedReloadOutcome::NeedsUnlock);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn encrypted_reload_marks_conflict_when_dirty() {
    let dir = temp_vault_dir();
    let res = reload_encrypted_note_from_disk(&dir, "secret.md.enc", true, Some("pw-1"));
    assert_eq!(res, EncryptedReloadOutcome::KeepDirtyConflict);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn encrypted_reload_detects_deleted_encrypted_file() {
    let dir = temp_vault_dir();
    let res = reload_encrypted_note_from_disk(&dir, "missing.md.enc", false, Some("pw-1"));
    assert_eq!(res, EncryptedReloadOutcome::DeletedOnDisk);
    let _ = fs::remove_dir_all(&dir);
}
