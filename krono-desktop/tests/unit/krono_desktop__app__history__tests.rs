// krono_desktop 的 app__history 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/history.rs (mod tests)

use super::*;
use crate::app::actions::with_action_app;
use std::fs;

#[test]
fn restore_history_blocks_encrypted_note_without_modifying_disk_or_index() {
    with_action_app(|app, _| {
        let count = app.index.list_notes().unwrap().len();
        for path in ["secret.md.enc", "board.canvas"] {
            let file = app.config.vault_dir.join(path);
            fs::write(&file, "original").unwrap();
            app.request_note_history(path);
            app.request_history_version(path, "sha");
            assert!(app.history.content_error.is_some() && app.history.selected_content.is_none());
            app.history.confirm_restore_sha = Some("sha".into());
            app.restore_history_version(path, "private");
            assert!(app.history.confirm_restore_sha.is_none());
            assert_eq!(fs::read_to_string(file).unwrap(), "original");
            assert_eq!(app.index.list_notes().unwrap().len(), count);
            assert!(app.index.search("private").unwrap().is_empty());
        }
    });
}

#[test]
fn restore_history_blocks_when_main_or_split_note_is_dirty_or_externally_modified() {
    with_action_app(|app, _| {
        app.open_in_split(crate::ui::NavTarget::Note("right.md".into()));
        for path in ["a.md", "right.md"] {
            let file = app.config.vault_dir.join(path);
            let before = fs::read(&file).unwrap();
            for (dirty, conflict) in [(true, false), (false, true), (false, false)] {
                if path == "a.md" {
                    app.note.dirty = dirty;
                    app.note.external_conflict = conflict;
                } else if let Some(SplitContent::Note(n)) = &mut app.split.right {
                    n.dirty = dirty;
                    n.external_conflict = conflict;
                }
                if !dirty && !conflict {
                    fs::write(&file, "external").unwrap();
                }
                app.restore_history_version(path, "restore");
                if dirty || conflict {
                    assert_eq!(fs::read(&file).unwrap(), before);
                } else {
                    assert_eq!(fs::read_to_string(&file).unwrap(), "external");
                }
            }
        }
        assert!(
            app.note.external_conflict && app.split.right.as_ref().unwrap().has_external_conflict()
        );
    });
}

#[test]
fn restore_history_succeeds_for_clean_markdown_and_updates_baseline_and_revision() {
    with_action_app(|app, _| {
        let rev = app.input.save_revision;
        app.restore_history_version("a.md", "restored\r\n");
        assert_eq!(
            fs::read_to_string(app.config.vault_dir.join("a.md")).unwrap(),
            "restored\n"
        );
        assert_eq!(app.input.save_revision, rev + 1);
        assert_eq!(
            app.vault.open_doc_saved_shas["a.md"],
            crate::storage::vault::compute_text_blob_sha("restored\n")
        );
        assert!(app.note.current_doc.body.contains("restored"));
    });
}

#[test]
fn restore_history_rejects_stale_unopened_path_and_unknown_baseline() {
    with_action_app(|app, _| {
        let b_file = app.config.vault_dir.join("b.md");
        let before_b = fs::read_to_string(&b_file).unwrap();
        let rev_before = app.input.save_revision;
        app.history.confirm_restore_sha = Some("stale-sha".into());
        app.restore_history_version("b.md", "overwritten");
        assert!(app.history.confirm_restore_sha.is_none());
        assert_eq!(fs::read_to_string(&b_file).unwrap(), before_b);
        assert_eq!(app.input.save_revision, rev_before);

        let a_file = app.config.vault_dir.join("a.md");
        let before_a = fs::read_to_string(&a_file).unwrap();
        app.vault.open_doc_saved_shas.remove("a.md");
        app.restore_history_version("a.md", "overwritten");
        assert_eq!(fs::read_to_string(&a_file).unwrap(), before_a);
        assert!(app.note.external_conflict);
        assert_eq!(app.input.save_revision, rev_before);
    });
}
