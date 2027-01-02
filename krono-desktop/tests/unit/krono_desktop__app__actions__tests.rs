// krono_desktop 的 app__actions 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/actions.rs (mod tests)

use super::*;
use crate::ui::{CanvasAction, NoteAction};

#[test]
fn palette_cancel_restores_caret_and_clears_state_while_executed_does_not_restore() {
    with_action_app(|app, ctx| {
        let id = editor_pane_id("");
        for outcome in [
            PaletteOutcome::Executed,
            PaletteOutcome::Closed,
            PaletteOutcome::Cancelled,
        ] {
            ctx.memory_mut(|m| m.request_focus(id));
            app.capture_palette_restore(ctx);
            ctx.memory_mut(|m| m.surrender_focus(id));
            let restore = app.cmd_palette.restore.as_mut().unwrap();
            restore.range = None;
            restore.cursor = Some(3);
            app.finish_palette_close(ctx, PaletteOutcome::StillOpen);
            assert!(app.cmd_palette.restore.is_some());
            app.finish_palette_close(ctx, outcome);
            assert!(app.cmd_palette.restore.is_none());
            let cancelled = outcome == PaletteOutcome::Cancelled;
            assert_eq!(ctx.memory(|m| m.has_focus(id)), cancelled);
            assert_eq!(
                ctx.data(|d| d.get_temp::<usize>(id.with("pending_restore_cursor"))),
                cancelled.then_some(3)
            );
        }
    });
}

#[test]
fn palette_cancel_does_not_hijack_focus_when_non_editor_widget_had_focus() {
    with_action_app(|app, ctx| {
        let search = egui::Id::unique("sidebar_search");
        ctx.memory_mut(|m| m.request_focus(search));
        app.capture_palette_restore(ctx);
        assert!(app.cmd_palette.restore.is_none());
        app.finish_palette_close(ctx, PaletteOutcome::Cancelled);
        assert!(ctx.memory(|m| m.has_focus(search)));
    });
}

#[test]
fn palette_toggle_open_action_closes_with_cancel_restore() {
    with_action_app(|app, ctx| {
        app.open_in_split(NavTarget::Note("right.md".into()));
        app.split.active_pane = crate::app::split::SplitPane::Right;
        ctx.memory_mut(|m| m.request_focus(editor_pane_id("right")));
        app.handle_actions(ctx, vec![ShellAction::OpenPalette.into()]);
        assert!(app.cmd_palette.open);
        let restore = app.cmd_palette.restore.as_mut().unwrap();
        assert_eq!(restore.path, "right.md");
        restore.range = Some((1, 4));
        app.handle_actions(ctx, vec![ShellAction::OpenPalette.into()]);
        assert!(!app.cmd_palette.open && app.cmd_palette.restore.is_none());
        let id = editor_pane_id("right");
        assert!(ctx.memory(|m| m.has_focus(id)));
        assert_eq!(
            ctx.data(|d| d.get_temp::<(usize, usize)>(id.with("pending_restore_range"))),
            Some((1, 4))
        );
    });
}

#[test]
fn bound_main_action_executes_when_path_matches_and_drops_when_stale() {
    with_action_app(|app, ctx| {
        let dirty =
            UiAction::from(ShellAction::MarkDirty).bind_to_document(ActionPane::Main, "a.md");
        app.handle_actions(ctx, vec![dirty.clone()]);
        assert!(app.note.dirty);
        app.note.dirty = false;
        app.handle_actions(
            ctx,
            vec![
                NoteAction::OpenNote("b.md".into()).into(),
                dirty,
                UiAction::from(TaskAction::ToggleTask(0))
                    .bind_to_document(ActionPane::Main, "a.md"),
            ],
        );
        assert_eq!(app.note.selected_path.as_deref(), Some("b.md"));
        assert!(!app.note.dirty);
        assert!(app.note.current_doc.body.contains("- [ ] task b.md"));
    });
}

#[test]
fn bound_collection_and_canvas_actions_drop_on_stale_path() {
    with_action_app(|app, ctx| {
        app.active_collection.path = Some("new.board".into());
        app.active_canvas.path = Some("new.canvas".into());
        app.handle_actions(
            ctx,
            vec![
                UiAction::from(CollectionAction::MarkCollectionDirty)
                    .bind_to_document(ActionPane::Main, "old.board"),
                UiAction::from(CanvasAction::MarkCanvasDirty)
                    .bind_to_document(ActionPane::Main, "old.canvas"),
            ],
        );
        assert!(!app.active_collection.dirty && !app.active_canvas.dirty);
        let canvas_paste = UiAction::from(CanvasAction::PasteClipboardImage);
        assert!(canvas_paste.is_document_scoped());
        assert!(app.action_matches_main_document("new.canvas", &canvas_paste));
        assert!(!app.action_matches_main_document("a.md", &canvas_paste));
    });
}
