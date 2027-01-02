//! 主框架渲染：标题栏、中央工作区与各面板的组合。（AI 补充的中文注释）
mod central;
mod chrome;
mod overlays;
mod side_panels;

use super::{today_local, KronoApp};
use crate::i18n::{format_relative_time, strings};
use crate::ui::{motion::anim_bool_eased, LayoutClass, SyncUiState, ViewMode};
use central::CentralWorkspaceCtx;
use eframe::egui;

impl KronoApp {
    /// 渲染 workspace 帧。
    pub(super) fn render_workspace_frame(&mut self, root_ui: &mut egui::Ui) {
        let ctx = &root_ui.ctx().clone();
        self.poll_tmdb_events();
        // 拼写词典延迟到真正进入编辑器视图时才在后台加载：启动首帧不再
        // 立即构建英语词典（省启动 CPU 与 5-10MB 常驻内存）。词典就绪前
        // render_chunk 里 spellchecker.is_ready() 为 false，只是暂不画红色
        // 波浪线，不影响编辑；就绪后自动出现。
        if self.config.editor_spellcheck
            && self.view_mode == crate::ui::ViewMode::Editor
            && self.note.selected_path.is_some()
        {
            self.spellchecker.ensure_loaded();
            self.spellchecker.poll_ready();
        }
        crate::ui::empty_state::set_frame_bg_art(ctx, self.config.bg_art_settings());
        self.render_titlebar_chrome(root_ui);

        let embedded_notes = if self.view_mode == ViewMode::Editor
            && self.editor_mode != crate::ui::EditorMode::Edit
        {
            Self::collect_embedded_notes_from_parts(
                &self.vault.notes,
                &self.config.vault_dir,
                &mut self.vault.embedded_notes_cache,
                &self.note.current_doc.body,
            )
        } else if self.view_mode == ViewMode::Canvas {
            let md_paths: Vec<String> = self
                .active_canvas
                .doc
                .nodes
                .iter()
                .filter(|n| n.kind == krono_core::canvas::CanvasNodeKind::File)
                .filter_map(|n| n.file.clone())
                .filter(|fp| {
                    krono_core::path::VaultFileKind::from_path(fp)
                        == Some(krono_core::path::VaultFileKind::Markdown)
                })
                .collect();
            self.collect_embedded_notes_for_paths(&md_paths)
        } else {
            std::collections::HashMap::new()
        };
        let layout = LayoutClass::from_width(ctx.viewport_rect().width());
        if layout != self.responsive.last_layout_class {
            self.responsive.drawer_sidebar_open = false;
            self.responsive.drawer_inspector_open = false;
            self.responsive.last_layout_class = layout;
        }

        let desktop_sidebar_t = anim_bool_eased(
            ctx,
            egui::Id::unique("krono_sidebar_anim"),
            layout.is_desktop() && self.config.sidebar_open,
            0.18,
        );
        let drawer_sidebar_t = anim_bool_eased(
            ctx,
            egui::Id::unique("krono_sidebar_drawer_anim"),
            layout == LayoutClass::Compact && self.responsive.drawer_sidebar_open,
            0.18,
        );
        let desktop_inspector_t = anim_bool_eased(
            ctx,
            egui::Id::unique("krono_inspector_anim"),
            layout.is_desktop() && self.view_mode == ViewMode::Editor && self.config.inspector_open,
            0.18,
        );
        let drawer_inspector_t = anim_bool_eased(
            ctx,
            egui::Id::unique("krono_inspector_drawer_anim"),
            !layout.is_desktop()
                && self.view_mode == ViewMode::Editor
                && self.responsive.drawer_inspector_open,
            0.18,
        );

        let palette = self.palette;
        let lang = self.config.language;
        let s = strings(lang);
        let sync_busy = self.sync_worker.is_busy();
        let sync_configured = self
            .config
            .is_github_configured(self.settings_ui.has_saved_github_token);
        let sync_status_text = if sync_busy {
            s.syncing_label.to_string()
        } else if self.has_pending_local_sync_reconcile() {
            s.sync_index_updating_short.to_string()
        } else if !sync_configured {
            s.sync_not_configured.to_string()
        } else if let Some(ts) = self.sync_ui.last_sync_ts {
            format_relative_time(lang, ts)
        } else {
            s.synced_label.to_string()
        };

        let sync_ui = SyncUiState {
            busy: sync_busy,
            angle: self.sync_ui.sync_angle,
            configured: sync_configured,
            pending_changes: self.sync_ui.pending_sync_changes,
            status_text: &sync_status_text,
        };
        let can_back = self.can_nav_back();
        let can_forward = self.can_nav_forward();
        let recent_items = self.build_recent_tab_items();
        let vault_dir_snap = self.config.vault_dir.clone();
        let vault_counts = self.vault_counts();
        let today = today_local();
        let due_tasks_badge = self.due_tasks_badge_count(today);

        let mut actions = Vec::new();

        // 1. Desktop Left Sidebar (smoothly animated width)
        self.render_desktop_sidebar_panel(
            root_ui,
            &palette,
            lang,
            layout,
            desktop_sidebar_t,
            today,
            sync_ui,
            due_tasks_badge,
            &mut actions,
        );

        // 2. Mobile Bottom Tab Bar (declared BEFORE CentralPanel so it reserves bottom inset)
        self.render_mobile_bottom_bar_chrome(root_ui, &palette, lang, layout, &mut actions);

        // 3. Top Bar
        self.render_topbar_chrome(
            root_ui,
            &palette,
            lang,
            layout,
            sync_ui,
            can_back,
            can_forward,
            &recent_items,
            &mut actions,
        );

        let prev_lg_depth = self.note.local_graph_depth;

        // 4. Desktop Right Inspector (smoothly animated panel, hidden by default)
        self.render_desktop_inspector_panel(
            root_ui,
            &palette,
            lang,
            layout,
            desktop_inspector_t,
            &mut actions,
        );

        // 5. Zen Footer & Central Panel
        self.render_zen_footer_chrome(root_ui, &palette, lang, &mut actions);
        let available_boards: Vec<(String, String)> = self
            .vault
            .collections
            .iter()
            .filter(|c| c.kind == krono_core::path::VaultFileKind::Board)
            .map(|c| (c.path.clone(), c.title.clone()))
            .collect();
        let cctx = CentralWorkspaceCtx {
            palette,
            lang,
            layout,
            today,
            sync_busy,
            vault_counts,
            vault_dir_snap: &vault_dir_snap,
            embedded_notes: &embedded_notes,
            available_boards: &available_boards,
        };
        self.render_central_workspace(root_ui, ctx, &cctx, &mut actions);

        // 6. Overlay Drawers for Compact & Mobile viewports (AFTER CentralPanel)
        self.render_overlay_side_drawers(
            ctx,
            &palette,
            lang,
            layout,
            drawer_sidebar_t,
            drawer_inspector_t,
            today,
            sync_ui,
            due_tasks_badge,
            &mut actions,
        );

        if self.note.local_graph_depth != prev_lg_depth {
            self.refresh_document_derivations();
        }

        // 6b. Handle sidebar/panel actions immediately: the subfolder dialog
        // state lives on the app and is rendered by the overlay layer in step
        // 7 of THIS frame, so actions must be applied before the overlays run
        // (previously they waited until the end of the frame, which lost the
        // same-frame click interaction with the popup menu that queued them).
        if !actions.is_empty() {
            let actions = std::mem::take(&mut actions)
                .into_iter()
                .map(|action| {
                    if action.is_document_scoped() {
                        if let Some(path) = self.main_action_path(&action) {
                            return action
                                .bind_to_document(crate::ui::actions::ActionPane::Main, path);
                        }
                    }
                    action
                })
                .collect::<Vec<_>>();
            self.handle_actions(ctx, actions);
        }

        // 6c. The menu item that opens a modal was clicked while the pointer
        // was over the popup; that same click must not immediately land on
        // the freshly rendered full-screen modal backdrop and dismiss it.
        // Skip one frame of backdrop click handling.
        if self.modals.create_subfolder_parent.is_some() {
            crate::ui::skip_modal_backdrop_clicks(ctx);
        }

        // 7. Modals, Overlays & Wikilink Peek
        self.render_frame_overlays(ctx, &palette, lang, today, &available_boards, &mut actions);

        // The modal flag must be computed AFTER the overlay layer: blocking
        // dialogs (create-item modal, subfolder dialog, ...) open during step 7,
        // and a stale "false" flag makes the editor swallow keyboard input
        // (Escape) before the dialog can close it.
        crate::ui::set_frame_modal_open(ctx, self.is_any_modal_open());

        // 7b. Handle actions produced by the modal layer immediately: dialogs
        // are rendered here, so their results must not wait an extra frame.
        if !actions.is_empty() {
            self.handle_actions(ctx, std::mem::take(&mut actions));
        }

        // 8. Animated Toasts
        self.render_toasts_chrome(ctx, &palette);

        if self.view_mode != ViewMode::Settings {
            self.settings_ui.recording_shortcut = None;
        }
        if !actions.is_empty() {
            // Bind chrome and overlay edits before any queued navigation runs.
            let actions = actions
                .into_iter()
                .map(|action| {
                    if action.is_document_scoped() {
                        if let Some(path) = self.main_action_path(&action) {
                            return action
                                .bind_to_document(crate::ui::actions::ActionPane::Main, path);
                        }
                    }
                    action
                })
                .collect();
            self.handle_actions(ctx, actions);
        }
        self.sync_and_save_vault_ui_state();
    }
}
