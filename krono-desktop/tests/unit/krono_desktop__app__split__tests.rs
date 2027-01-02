// krono_desktop 的 app__split 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/split.rs (mod tests)

use super::*;

#[test]
fn bound_split_action_drops_when_split_path_changed_or_closed() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.open_in_split(NavTarget::Note("right.md".into()));
        let dirty = UiAction::from(ShellAction::MarkDirty)
            .bind_to_document(ActionPane::SplitRight, "right.md");
        app.handle_right_pane_actions(
            ctx,
            vec![NoteAction::OpenNote("b.md".into()).into(), dirty.clone()],
        );
        assert!(
            matches!(&app.split.right,Some(SplitContent::Note(n)) if n.path == "b.md" && !n.dirty)
        );
        app.close_split();
        app.handle_actions(ctx, vec![dirty]);
        assert!(app.split.right.is_none() && !app.note.dirty);
    });
}

#[test]
fn bound_split_unsupported_edit_never_leaks_to_main_pane() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.open_in_split(NavTarget::Note("right.md".into()));
        let before = app.note.current_doc.body.clone();
        let extract = UiAction::from(NoteAction::ExtractSelectionToNote {
            start_char: 0,
            end_char: 4,
        });
        app.handle_actions(
            ctx,
            vec![extract
                .clone()
                .bind_to_document(ActionPane::SplitRight, "right.md")],
        );
        app.handle_right_pane_actions(ctx, vec![extract]);
        assert_eq!(app.note.current_doc.body, before);
        assert_eq!(app.note.selected_path.as_deref(), Some("a.md"));
        assert!(!app.note.dirty);
    });
}

#[test]
fn bound_split_mark_dirty_and_toggle_task_only_affect_matching_right_note() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.open_in_split(NavTarget::Note("right.md".into()));
        app.handle_actions(
            ctx,
            vec![UiAction::from(ShellAction::MarkDirty)
                .bind_to_document(ActionPane::SplitRight, "right.md")],
        );
        assert!(matches!(&app.split.right,Some(SplitContent::Note(n)) if n.dirty));
        app.handle_actions(
            ctx,
            vec![UiAction::from(TaskAction::ToggleTask(0))
                .bind_to_document(ActionPane::SplitRight, "right.md")],
        );
        assert!(
            matches!(&app.split.right,Some(SplitContent::Note(n)) if n.doc.body.contains("[x]"))
        );
        assert!(!app.note.dirty && app.note.current_doc.body.contains("[ ]"));
    });
}

#[test]
fn async_image_pick_ignores_stale_path_or_vault_epoch_and_routes_split_right_to_right_pane() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.open_in_split(NavTarget::Note("right.md".into()));
        app.split.active_pane = SplitPane::Right;
        app.view_mode = ViewMode::Collection;
        let target = app.active_image_target().unwrap();
        let epoch = app.watcher.vault_epoch();
        let src = app.config.vault_dir.join("pic.png");
        std::fs::write(
            &src,
            crate::ui::image_cache::encode_rgba_to_png(1, 1, &[255; 4]).unwrap(),
        )
        .unwrap();
        let before = app.note.current_doc.body.clone();
        let rev = app.input.save_revision;
        for (path, e) in [
            ("b.md", epoch),
            ("right.md", epoch.wrapping_add(1)),
            ("right.md", epoch),
        ] {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(Some(src.clone())).unwrap();
            let pick = super::super::ImagePickTarget::Editor {
                pane: ActionPane::SplitRight,
                path: path.into(),
            };
            let valid = pick == target && e == epoch;
            app.pending_image_pick = Some((pick, e, rx));
            app.poll_background_events(ctx);
            assert_eq!(app.config.vault_dir.join("assets/pic.png").exists(), valid);
            assert_eq!(app.input.save_revision > rev, valid);
            assert_eq!(app.note.current_doc.body, before);
        }
        assert!(
            std::fs::read_to_string(app.config.vault_dir.join("right.md"))
                .unwrap()
                .contains("![")
        );
    });
}

#[test]
fn split_and_main_reload_preserve_dirty_and_conflict_when_disk_read_fails() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.open_in_split(NavTarget::Note("right.md".into()));
        app.note.dirty = true;
        app.note.external_conflict = true;
        if let Some(SplitContent::Note(n)) = &mut app.split.right {
            n.dirty = true;
            n.external_conflict = true;
        }
        for p in ["a.md", "right.md"] {
            std::fs::remove_file(app.config.vault_dir.join(p)).unwrap();
        }
        app.handle_vault_action(ctx, VaultAction::ExternalReloadFromDisk);
        app.handle_right_pane_actions(ctx, vec![VaultAction::ExternalReloadFromDisk.into()]);
        assert!(
            app.note.dirty
                && app.note.external_conflict
                && app.note.current_doc.body.contains("task")
        );
        assert!(
            matches!(&app.split.right, Some(SplitContent::Note(n)) if n.dirty && n.external_conflict && n.doc.body.contains("task"))
        );
        // A locked encrypted reload must also keep the unsaved buffers intact.
        app.note.selected_path = Some("locked.md.enc".into());
        if let Some(SplitContent::Note(n)) = &mut app.split.right {
            n.path = "right.md.enc".into();
        }
        app.handle_vault_action(ctx, VaultAction::ExternalReloadFromDisk);
        assert!(app.force_reload_split_pane_from_disk().is_err());
        assert!(app.note.dirty && app.note.external_conflict);
        assert!(
            matches!(&app.split.right, Some(SplitContent::Note(n)) if n.dirty && n.external_conflict)
        );
        app.active_collection.path = Some("missing.board".into());
        app.active_collection.dirty = true;
        app.active_collection.external_conflict = true;
        app.handle_collection_action(ctx, CollectionAction::CollectionExternalReload);
        assert!(app.active_collection.dirty && app.active_collection.external_conflict);
        app.active_canvas.path = Some("missing.canvas".into());
        app.active_canvas.dirty = true;
        app.active_canvas.external_conflict = true;
        app.handle_canvas_action(ctx, crate::ui::CanvasAction::CanvasExternalReload);
        assert!(app.active_canvas.dirty && app.active_canvas.external_conflict);
        app.split.right = Some(SplitContent::Collection(Box::new(std::mem::take(
            &mut app.active_collection,
        ))));
        assert!(app.force_reload_split_pane_from_disk().is_err());
        let right = app.split.right.as_ref().unwrap();
        assert!(right.is_dirty() && right.has_external_conflict());
    });
}

#[test]
fn canvas_can_host_the_left_split_pane() {
    assert!(split_capable(ViewMode::Canvas));
    assert!(split_capable(ViewMode::Editor));
    assert!(split_capable(ViewMode::Collection));
    assert!(!split_capable(ViewMode::Graph));
    assert!(!split_capable(ViewMode::Settings));
}
