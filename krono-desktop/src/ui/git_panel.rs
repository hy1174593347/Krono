//! Git 面板：仓库状态、暂存与提交界面。（AI 补充的中文注释）
use super::components::{
    icon_button, primary_button, secondary_button, styled_text_input, toggle_switch,
};
use super::icons::{draw_icon, Icon};
use super::theme::{font_body, font_medium, font_mono, font_semibold, ThemePalette};
use super::{ShellAction, SyncAction, UiAction};
use crate::app::git::GitView;
use crate::i18n::{strings, Lang};
use crate::sync::git_local::{self, BranchInfo, GitChange, GitRepoStatus};
use crate::ui::empty_state::{glass_frame, GlassTier};
use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, CursorIcon, Id, Layout, Margin, Rect, RichText,
    Stroke, Ui,
};

/// 结构体：Git 面板 Ctx。
pub struct GitPanelCtx<'a> {
    pub busy: bool,
    /// True while a revert job is in flight (per-file revert buttons disabled).
    pub revert_busy: bool,
    pub git_auto_sync: &'a mut bool,
    pub lang: Lang,
    pub repo_name: String,
    /// Owned copy of the vault directory path (menu "open folder"/"copy path").
    pub repo_path: String,
    /// Full winc-parity UI state (views, popups, pickers, remotes, menu).
    /// Kept as one `&mut` so panel code can borrow individual fields
    /// without forcing lifetime unification on `GitPanelCtx` itself.
    pub git_ui: &'a mut crate::app::git::GitUiState,
}

/// Themed popup frame: follows the current ThemePalette for every theme
/// (dark/light), matching the styling of Krono's other modal dialogs.
fn themed_frame(p: &ThemePalette, inner_margin: Margin) -> egui::Frame {
    egui::Frame::popup(&egui::Style::default())
        .fill(p.bg_elevated)
        .stroke(egui::Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(inner_margin)
        .shadow(p.shadow_elevated)
}

fn status_letter_color(p: &ThemePalette, letter: &str) -> egui::Color32 {
    match letter {
        "U" | "A" => p.success,
        "M" | "R" | "C" => p.warning,
        "D" => p.danger,
        _ => p.text_muted,
    }
}

fn file_icon_for(path: &str) -> Icon {
    let lower = path.to_lowercase();
    if lower.ends_with(".rs")
        || lower.ends_with(".py")
        || lower.ends_with(".js")
        || lower.ends_with(".ts")
        || lower.ends_with(".json")
        || lower.ends_with(".toml")
        || lower.ends_with(".yml")
        || lower.ends_with(".yaml")
        || lower.ends_with(".c")
        || lower.ends_with(".cpp")
        || lower.ends_with(".h")
    {
        Icon::FileCode
    } else {
        Icon::Document
    }
}

/// 渲染 Git 面板。
pub fn render_git_panel(ui: &mut Ui, p: &ThemePalette, ctx: &mut GitPanelCtx<'_>) -> Vec<UiAction> {
    let mut actions: Vec<UiAction> = Vec::new();
    let s = strings(ctx.lang);
    let ctrl_enter = ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter));

    render_header(ui, p, ctx, &mut actions, s);
    ui.add_space(4.0);
    render_view_tabs(ui, p, ctx, &mut actions, s);

    if let Some(err) = ctx.git_ui.last_error.as_deref() {
        ui.add_space(3.0);
        ui.label(
            egui::RichText::new(crate::app::git::translate_git_error(err, ctx.lang))
                .font(font_body(12.0))
                .color(p.danger),
        );
    }
    ui.add_space(8.0);

    match ctx.git_ui.view {
        GitView::Changes => {
            render_changes_view(ui, p, ctx, &mut actions, ctrl_enter);
        }
        GitView::Log => {
            render_log_view(ui, p, ctx, &mut actions);
        }
        GitView::Output => {
            render_output_view(ui, p, ctx, &mut actions);
        }
    }

    ui.add_space(10.0);

    // ── Auto sync row (always visible, winc keeps it out of the way) ────
    ui.horizontal(|ui| {
        let mut auto = *ctx.git_auto_sync;
        if toggle_switch(ui, p, "git_auto_sync_toggle", &mut auto) {
            *ctx.git_auto_sync = auto;
            actions.push(ShellAction::ConfigChanged.into());
        }
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(s.git_auto_sync)
                .font(font_medium(12.5))
                .color(p.text_secondary),
        );
        ui.label(
            egui::RichText::new(s.git_auto_sync_desc)
                .font(font_body(12.0))
                .color(p.text_muted),
        );
    });

    // ── Popups (winc menu destinations) ──────────────────────────────────
    if ctx.git_ui.show_branches {
        render_branches_window(ui, p, ctx, &mut actions);
    }
    if ctx.git_ui.show_tags {
        let txt = ctx.git_ui.tags_text.clone();
        render_plain_window(ui, p, ctx, s.git_tags, "git_tags_win", &txt);
    }
    if ctx.git_ui.show_remotes {
        let txt = ctx.git_ui.remotes_text.clone();
        render_plain_window(ui, p, ctx, s.git_remotes, "git_remotes_win", &txt);
    }
    if ctx.git_ui.show_worktrees {
        let txt = ctx.git_ui.worktrees_text.clone();
        render_plain_window(ui, p, ctx, s.git_worktrees, "git_worktrees_win", &txt);
    }
    if ctx.git_ui.show_stashes {
        render_stashes_window(ui, p, ctx, &mut actions);
    }
    if ctx.git_ui.show_pull_from {
        render_transfer_window(ui, p, ctx, &mut actions, s, false);
    }
    if ctx.git_ui.show_push_to {
        render_transfer_window(ui, p, ctx, &mut actions, s, true);
    }
    if ctx.git_ui.show_remote_add {
        render_remote_add_window(ui, p, ctx, &mut actions, s);
    }

    actions
}

/// Segmented view switcher: always visible so the user can switch back
/// to the changes list from the log / output views.
fn render_view_tabs(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
    s: &crate::i18n::Strings,
) {
    let tabs = [
        (GitView::Changes, s.git_changes),
        (GitView::Log, s.git_log),
        (GitView::Output, s.git_output),
    ];
    egui::Frame::NONE
        .fill(p.bg_elevated)
        .stroke(egui::Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(val, lbl) in &tabs {
                    let active = ctx.git_ui.view == val;
                    let fg = if active {
                        p.accent_text
                    } else {
                        p.text_secondary
                    };
                    // Pre-measure so hover does not resize the button.
                    let galley =
                        ui.painter()
                            .layout_no_wrap(lbl.to_string(), font_medium(12.0), fg);
                    let btn =
                        egui::Button::new(RichText::new(lbl).font(font_medium(12.0)).color(fg))
                            .fill(if active {
                                p.accent_soft
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(vec2(galley.size().x + 21.0, 26.0));
                    if ui
                        .add(btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                        && ctx.git_ui.view != val
                    {
                        ctx.git_ui.view = val;
                        if matches!(val, GitView::Log | GitView::Output) {
                            actions.push(SyncAction::GitLogLoad.into());
                        }
                    }
                }
            });
        });
}

/// winc-style header: repo name, branch selector with ahead/behind counts,
/// history / output buttons and the "⋯" command menu.
fn render_header(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
    s: &crate::i18n::Strings,
) {
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        let icon_rect = Rect::from_center_size(
            pos2(ui.cursor().min.x + 9.0, ui.cursor().min.y + 9.0),
            vec2(16.0, 16.0),
        );
        draw_icon(ui.painter(), icon_rect, Icon::GitHub, p.accent_text);
        ui.advance_cursor_after_rect(icon_rect);
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(&ctx.repo_name)
                .font(font_semibold(15.0))
                .color(p.text_primary),
        );
        ui.add_space(6.0);
        // Branch selector button: "⎇ branch  ↑N ↓N"
        let mut label = String::new();
        if let Some(st) = ctx.git_ui.status.as_ref() {
            label.push_str(&format!("\u{e0a2} {}", st.branch.as_deref().unwrap_or("—")));
            if st.ahead > 0 {
                label.push_str(&format!("  \u{2191}{}", st.ahead));
            }
            if st.behind > 0 {
                label.push_str(&format!("  \u{2193}{}", st.behind));
            }
        } else {
            label.push_str("\u{e0a2} …");
        }
        let branch_resp = egui::Button::new(
            egui::RichText::new(label)
                .font(font_mono(12.0))
                .color(p.text_secondary),
        )
        .min_size(vec2(0.0, 24.0));
        if ui.add(branch_resp).clicked() {
            ctx.git_ui.show_branches = true;
            actions.push(SyncAction::GitBranchesLoad.into());
        }
        // Snapshot state the header widgets need before the menu closure
        // mutably borrows `ctx` (winc "⋯" command menu button).
        let menu_open = ctx.git_ui.show_menu;
        let busy_header = ctx.busy;
        let out_active = matches!(ctx.git_ui.view, GitView::Output);
        let log_active = matches!(ctx.git_ui.view, GitView::Log);
        let mut pending_menu: Option<Rect> = None;
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let btn = egui::Button::new(
                RichText::new("\u{00b7}\u{00b7}\u{00b7}")
                    .font(font_semibold(14.0))
                    .color(if menu_open {
                        p.accent
                    } else {
                        p.text_secondary
                    }),
            )
            .min_size(vec2(26.0, 24.0))
            .fill(if menu_open {
                p.bg_hover
            } else {
                Color32::TRANSPARENT
            })
            .stroke(Stroke::new(
                1.0,
                if menu_open {
                    p.border_subtle
                } else {
                    Color32::TRANSPARENT
                },
            ))
            .corner_radius(CornerRadius::same(6));
            let btn_resp = ui.add(btn);
            if btn_resp.clicked() {
                ctx.git_ui.show_menu = !menu_open;
                if ctx.git_ui.show_menu {
                    ctx.git_ui.menu_path.clear();
                }
            } else if ctx.git_ui.show_menu {
                pending_menu = Some(btn_resp.rect);
            }
            if icon_button(ui, p, Icon::Sync, s.git_refresh_btn, false).clicked() && !busy_header {
                actions.push(SyncAction::GitRefresh.into());
            }
            if icon_button(ui, p, Icon::FileOutput, s.git_output, out_active).clicked() {
                if out_active {
                    ctx.git_ui.view = GitView::Changes;
                } else {
                    ctx.git_ui.view = GitView::Output;
                    actions.push(SyncAction::GitLogLoad.into());
                }
            }
            if icon_button(ui, p, Icon::Graph, s.git_log, log_active).clicked() {
                if log_active {
                    ctx.git_ui.view = GitView::Changes;
                } else {
                    ctx.git_ui.view = GitView::Log;
                    actions.push(SyncAction::GitLogLoad.into());
                }
            }
        });
        // The command menu is a custom Area so it can nest submenus, like
        // winc's native menu. Rendered after the layout closure so the
        // mutable borrow of `ctx` does not conflict with the widgets above.
        if let Some(anchor) = pending_menu {
            let ectx = ui.ctx().clone();
            // Snapshot first, then pass `ctx.git_ui` — the compiler inserts
            // an implicit reborrow (`&mut *ctx.git_ui`), so nothing moves.
            let snap = menu_snap(ctx);
            let mut ops = menu_ops(snap, ctx.git_ui);
            render_command_menu(&ectx, p, anchor, s, &mut ops, actions);
        }
    });
}

/// Make the default egui widget visuals (checkboxes, text inputs, buttons,
/// selectable labels) follow the current theme inside a popup.
fn apply_popup_visuals(ui: &mut Ui, p: &ThemePalette) {
    let v = ui.visuals_mut();
    v.override_text_color = Some(p.text_primary);
    v.extreme_bg_color = p.bg_input;
    v.faint_bg_color = p.bg_hover;
    v.hyperlink_color = p.accent;
    v.widgets.noninteractive.bg_fill = p.bg_elevated;
    v.widgets.noninteractive.weak_bg_fill = p.bg_elevated;
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text_primary);
    v.widgets.inactive.bg_fill = p.bg_input;
    v.widgets.inactive.weak_bg_fill = p.bg_input;
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, p.text_primary);
    v.widgets.hovered.bg_fill = p.bg_hover;
    v.widgets.hovered.weak_bg_fill = p.bg_hover;
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, p.text_primary);
    v.widgets.active.bg_fill = p.bg_selected;
    v.widgets.active.weak_bg_fill = p.bg_selected;
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, p.text_primary);
    v.widgets.open.bg_fill = p.bg_hover;
    v.selection.bg_fill = p.bg_selected;
    v.selection.stroke = egui::Stroke::new(1.0, p.accent);
    v.text_cursor.stroke = egui::Stroke::new(2.0, p.accent);
}

/// winc-parity command menu: one entry with an optional subtitle line
/// (winc `MenuLabel { title, subtitle }`), optional checkmark, and optional
/// nested submenu children rendered on hover.
struct MenuEntrySpec {
    label: String,
    subtitle: String,
    enabled: bool,
    checked: bool,
    separator: bool,
    cmd: MenuCmd,
    children: Vec<MenuEntrySpec>,
}

/// What a menu entry does when clicked.
enum MenuCmd {
    None,
    Pull,
    Push,
    Fetch,
    OpenPullFrom,
    OpenPushTo,
    OpenStashes,
    OpenRemotes,
    RemoteRemove(String),
    FetchRemote(String),
    PickPullFrom(String),
    PickPushTo(String),
    OpenRemoteAdd,
    Commit(bool),
    ToggleAmend,
    CheckAll(bool),
    Discard(bool),
    Checkout(String),
    OpenBranches,
    ReloadBranches,
    OpenTags,
    OpenWorktrees,
    OpenFolder,
    CopyPath,
    SetSort(bool),
    SetView(GitView),
}

fn menu_sep() -> MenuEntrySpec {
    MenuEntrySpec {
        label: String::new(),
        subtitle: String::new(),
        enabled: false,
        checked: false,
        separator: true,
        cmd: MenuCmd::None,
        children: Vec::new(),
    }
}

fn menu_item_spec(
    label: String,
    subtitle: String,
    enabled: bool,
    checked: bool,
    cmd: MenuCmd,
) -> MenuEntrySpec {
    MenuEntrySpec {
        label,
        subtitle,
        enabled,
        checked,
        separator: false,
        cmd,
        children: Vec::new(),
    }
}

fn menu_sub(label: String, children: Vec<MenuEntrySpec>) -> MenuEntrySpec {
    MenuEntrySpec {
        label,
        subtitle: String::new(),
        enabled: true,
        checked: false,
        separator: false,
        cmd: MenuCmd::None,
        children,
    }
}

/// Mutable state the menu operates on, bundled to keep recursion simple.
/// The UI state travels as one `&mut GitUiState`, which sidesteps the
/// invariant-lifetime unification that `&'a mut GitPanelCtx<'a>` caused.
struct MenuOps<'a> {
    busy: bool,
    has_remote: bool,
    remote: Option<String>,
    branch: Option<String>,
    ahead: usize,
    git_ui: &'a mut crate::app::git::GitUiState,
    repo_path: String,
    all_paths: Vec<String>,
}

/// Owned snapshot of everything the menu needs besides live UI state.
/// Built before `git_ui` is reborrowed so the borrows of `ctx` end first.
struct MenuSnap {
    busy: bool,
    has_remote: bool,
    remote: Option<String>,
    branch: Option<String>,
    ahead: usize,
    repo_path: String,
    all_paths: Vec<String>,
}

fn menu_snap(ctx: &GitPanelCtx<'_>) -> MenuSnap {
    let (has_remote, remote, branch, ahead) = match ctx.git_ui.status.as_ref() {
        Some(st) => (
            st.remote.is_some(),
            st.remote.clone(),
            st.branch.clone(),
            st.ahead,
        ),
        None => (false, None, None, 0),
    };
    let all_paths = ctx
        .git_ui
        .status
        .as_ref()
        .map(|st| {
            st.changes
                .iter()
                .chain(st.untracked.iter())
                .map(|c| c.path.clone())
                .collect()
        })
        .unwrap_or_default();
    MenuSnap {
        busy: ctx.busy,
        has_remote,
        remote,
        branch,
        ahead,
        repo_path: ctx.repo_path.clone(),
        all_paths,
    }
}

/// `git_ui` is reborrowed (`&mut *…`) rather than moved out of `*ctx`, which
/// is what made the old `&'a mut GitPanelCtx<'a>` signature need `'a` twice.
fn menu_ops(snap: MenuSnap, git_ui: &mut crate::app::git::GitUiState) -> MenuOps<'_> {
    MenuOps {
        busy: snap.busy,
        has_remote: snap.has_remote,
        remote: snap.remote,
        branch: snap.branch,
        ahead: snap.ahead,
        git_ui,
        repo_path: snap.repo_path,
        all_paths: snap.all_paths,
    }
}

/// Build the full winc-style menu (order matches winc's `commit_more_menu`).
fn build_command_menu(s: &crate::i18n::Strings, ops: &MenuOps) -> Vec<MenuEntrySpec> {
    let mut entries: Vec<MenuEntrySpec> = Vec::new();

    // Sync trio with winc-style subtitles.
    let rb = match (&ops.remote, &ops.branch) {
        (Some(r), Some(b)) => format!("{}/{}", r, b),
        _ => String::new(),
    };
    let sync_enabled = ops.has_remote && !ops.busy;
    let mut pull_sub = s.git_pull_sub_from.replace("{}", &rb);
    if rb.is_empty() {
        pull_sub = s.git_pull_sub_from.replace("{}", "origin");
    }
    entries.push(menu_item_spec(
        s.git_pull_btn.to_string(),
        pull_sub,
        sync_enabled,
        false,
        MenuCmd::Pull,
    ));
    let mut push_sub = if rb.is_empty() {
        s.git_push_sub_to.replace("{}", "origin/…")
    } else {
        s.git_push_sub_to.replace("{}", &rb)
    };
    if ops.ahead == 0 {
        push_sub.push_str(" · ");
        push_sub.push_str(s.git_push_nothing);
    }
    entries.push(menu_item_spec(
        s.git_push_btn.to_string(),
        push_sub,
        sync_enabled,
        false,
        MenuCmd::Push,
    ));
    entries.push(menu_item_spec(
        s.git_fetch.to_string(),
        s.git_fetch_sub.to_string(),
        sync_enabled,
        false,
        MenuCmd::Fetch,
    ));
    entries.push(menu_sep());

    // "Pull from…" / "Push to…" pickers.
    entries.push(menu_item_spec(
        s.git_pull_from.to_string(),
        String::new(),
        !ops.busy,
        false,
        MenuCmd::OpenPullFrom,
    ));
    entries.push(menu_item_spec(
        s.git_push_to.to_string(),
        String::new(),
        !ops.busy,
        false,
        MenuCmd::OpenPushTo,
    ));
    entries.push(menu_sep());

    // Stash.
    entries.push(menu_item_spec(
        s.git_stash_changes.to_string(),
        String::new(),
        !ops.busy,
        false,
        MenuCmd::OpenStashes,
    ));

    // Remotes submenu: each remote → fetch / pull-from / push-to / remove;
    // plus "Add remote…".
    let mut remote_children: Vec<MenuEntrySpec> = ops
        .git_ui
        .remote_names
        .iter()
        .map(|name| {
            let enabled = !ops.busy && ops.has_remote;
            menu_sub(
                name.clone(),
                vec![
                    menu_item_spec(
                        s.git_fetch_remote.replace("{}", name),
                        s.git_fetch_tip.to_string(),
                        enabled,
                        false,
                        MenuCmd::FetchRemote(name.clone()),
                    ),
                    menu_item_spec(
                        s.git_pull_from_remote.replace("{}", name),
                        s.git_pull_tip.to_string(),
                        enabled,
                        false,
                        MenuCmd::PickPullFrom(name.clone()),
                    ),
                    menu_item_spec(
                        s.git_push_to_remote.replace("{}", name),
                        s.git_push_tip.to_string(),
                        enabled,
                        false,
                        MenuCmd::PickPushTo(name.clone()),
                    ),
                    menu_item_spec(
                        s.git_remove_remote.replace("{}", name),
                        String::new(),
                        !ops.busy,
                        false,
                        MenuCmd::RemoteRemove(name.clone()),
                    ),
                ],
            )
        })
        .collect();
    remote_children.insert(
        0,
        menu_item_spec(
            s.git_remotes.to_string(),
            String::new(),
            !ops.busy,
            false,
            MenuCmd::OpenRemotes,
        ),
    );
    remote_children.push(menu_sep());
    remote_children.push(menu_item_spec(
        s.git_add_remote.to_string(),
        String::new(),
        !ops.busy,
        false,
        MenuCmd::OpenRemoteAdd,
    ));
    entries.push(menu_sub(s.git_remotes.to_string(), remote_children));

    // Commit submenu.
    let commit_children = vec![
        menu_item_spec(
            s.git_menu_commit.to_string(),
            String::new(),
            !ops.busy,
            false,
            MenuCmd::Commit(false),
        ),
        menu_item_spec(
            s.git_commit_and_push.to_string(),
            String::new(),
            !ops.busy,
            false,
            MenuCmd::Commit(true),
        ),
        menu_sep(),
        menu_item_spec(
            s.git_amend_last.to_string(),
            String::new(),
            !ops.busy,
            ops.git_ui.amend_last,
            MenuCmd::ToggleAmend,
        ),
    ];
    entries.push(menu_sub(s.git_menu_commit.to_string(), commit_children));

    // Changes submenu.
    let change_children = vec![
        menu_item_spec(
            s.git_check_all.to_string(),
            String::new(),
            true,
            false,
            MenuCmd::CheckAll(true),
        ),
        menu_item_spec(
            s.git_uncheck_all.to_string(),
            String::new(),
            true,
            false,
            MenuCmd::CheckAll(false),
        ),
        menu_sep(),
        menu_item_spec(
            s.git_discard_checked.to_string(),
            String::new(),
            !ops.busy,
            false,
            MenuCmd::Discard(false),
        ),
        menu_item_spec(
            s.git_discard_all.to_string(),
            String::new(),
            !ops.busy,
            false,
            MenuCmd::Discard(true),
        ),
    ];
    entries.push(menu_sub(s.git_changes.to_string(), change_children));

    // Branches submenu: checkout each, plus open branch manager / reload.
    let mut branch_children: Vec<MenuEntrySpec> = ops
        .git_ui
        .branches
        .iter()
        .map(|br| {
            menu_item_spec(
                br.name.clone(),
                String::new(),
                !br.current && !ops.busy,
                br.current,
                MenuCmd::Checkout(br.name.clone()),
            )
        })
        .collect();
    if !branch_children.is_empty() {
        branch_children.push(menu_sep());
    }
    branch_children.push(menu_item_spec(
        s.git_switch_branch.to_string(),
        String::new(),
        !ops.busy,
        false,
        MenuCmd::OpenBranches,
    ));
    branch_children.push(menu_item_spec(
        s.git_refresh_btn.to_string(),
        String::new(),
        !ops.busy,
        false,
        MenuCmd::ReloadBranches,
    ));
    entries.push(menu_sub(s.git_branches.to_string(), branch_children));

    // Tags / worktrees / repository.
    entries.push(menu_sub(
        s.git_tags.to_string(),
        vec![menu_item_spec(
            s.git_tags.to_string(),
            String::new(),
            !ops.busy,
            false,
            MenuCmd::OpenTags,
        )],
    ));
    entries.push(menu_sub(
        s.git_worktrees.to_string(),
        vec![menu_item_spec(
            s.git_worktrees.to_string(),
            String::new(),
            !ops.busy,
            false,
            MenuCmd::OpenWorktrees,
        )],
    ));
    entries.push(menu_sub(
        s.git_repositories.to_string(),
        vec![
            menu_item_spec(
                s.git_open_folder.to_string(),
                String::new(),
                true,
                false,
                MenuCmd::OpenFolder,
            ),
            menu_item_spec(
                s.git_copy_path.to_string(),
                String::new(),
                true,
                false,
                MenuCmd::CopyPath,
            ),
        ],
    ));
    entries.push(menu_sep());

    // View and sort.
    let sort_children = vec![
        menu_item_spec(
            s.git_sort_path.to_string(),
            String::new(),
            true,
            !ops.git_ui.sort_by_status,
            MenuCmd::SetSort(false),
        ),
        menu_item_spec(
            s.git_sort_status.to_string(),
            String::new(),
            true,
            ops.git_ui.sort_by_status,
            MenuCmd::SetSort(true),
        ),
    ];
    entries.push(menu_sub(s.git_display_sort.to_string(), sort_children));
    entries.push(menu_sep());

    // Show log / show git output (checked when active).
    entries.push(menu_item_spec(
        s.git_log.to_string(),
        String::new(),
        true,
        matches!(ops.git_ui.view, GitView::Log),
        MenuCmd::SetView(GitView::Log),
    ));
    entries.push(menu_item_spec(
        s.git_output.to_string(),
        String::new(),
        true,
        matches!(ops.git_ui.view, GitView::Output),
        MenuCmd::SetView(GitView::Output),
    ));

    entries
}

/// Row height: taller when the entry carries a subtitle line.
/// Natural width of one menu level: the widest row (title, subtitle or
/// arrow column included), clamped to sane bounds. This replaces the old
/// fixed MENU_WIDTH so the menu is only as wide as its content (winc-style).
fn menu_level_width(ectx: &egui::Context, entries: &[MenuEntrySpec]) -> f32 {
    let mut w: f32 = 120.0;
    for entry in entries {
        if entry.separator {
            continue;
        }
        let t = ectx
            .fonts_mut(|f| f.layout_no_wrap(entry.label.clone(), font_medium(12.5), Color32::WHITE))
            .size()
            .x;
        // Width is driven by the TITLE only: subtitles (URLs etc.) never
        // widen the menu — they are ellipsized at draw time instead.
        let indent = if entry.checked || !entry.children.is_empty() {
            30.0
        } else {
            12.0
        };
        let arrow = if entry.children.is_empty() { 0.0 } else { 22.0 };
        let need = (indent + t + 10.0 + arrow).ceil();
        w = w.max(need);
    }
    w.clamp(110.0, 320.0)
}

/// Ellipsize `text` so its galley width fits within `max_w`.
fn ellipsize_to_width(
    ectx: &egui::Context,
    text: &str,
    font_id: egui::FontId,
    max_w: f32,
) -> String {
    let fits = |s: &str| {
        ectx.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font_id.clone(), egui::Color32::WHITE))
            .size()
            .x
            <= max_w
    };
    if fits(text) {
        return text.to_string();
    }
    let mut lo = 0usize;
    let mut hi = text.chars().count();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cand: String = text.chars().take(mid).collect();
        if fits(&cand) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = text.chars().take(lo).collect();
    out.push('\u{2026}');
    out
}

fn menu_row_height(entry: &MenuEntrySpec) -> f32 {
    if entry.separator {
        9.0
    } else if entry.subtitle.is_empty() {
        26.0
    } else {
        38.0
    }
}

fn menu_exec(
    cmd: MenuCmd,
    s: &crate::i18n::Strings,
    ops: &mut MenuOps,
    actions: &mut Vec<UiAction>,
) {
    match cmd {
        MenuCmd::None => {}
        MenuCmd::Pull => actions.push(SyncAction::GitPull.into()),
        MenuCmd::Push => actions.push(SyncAction::GitPush.into()),
        MenuCmd::Fetch => actions.push(SyncAction::GitFetch.into()),
        MenuCmd::OpenPullFrom => {
            if ops.git_ui.pick_remote.is_empty() {
                ops.git_ui.pick_remote = ops
                    .remote
                    .clone()
                    .or_else(|| ops.git_ui.remote_names.first().cloned())
                    .unwrap_or_default();
            }
            if ops.git_ui.pick_branch.is_empty() {
                ops.git_ui.pick_branch = ops.branch.clone().unwrap_or_default();
            }
            ops.git_ui.show_pull_from = true;
        }
        MenuCmd::OpenPushTo => {
            if ops.git_ui.pick_remote.is_empty() {
                ops.git_ui.pick_remote = ops
                    .remote
                    .clone()
                    .or_else(|| ops.git_ui.remote_names.first().cloned())
                    .unwrap_or_default();
            }
            if ops.git_ui.pick_branch.is_empty() {
                ops.git_ui.pick_branch = ops.branch.clone().unwrap_or_default();
            }
            ops.git_ui.show_push_to = true;
        }
        MenuCmd::OpenStashes => {
            ops.git_ui.show_stashes = true;
            actions.push(SyncAction::GitStashesLoad.into());
        }
        MenuCmd::OpenRemotes => {
            ops.git_ui.show_remotes = true;
            actions.push(SyncAction::GitRemotesLoad.into());
        }
        MenuCmd::RemoteRemove(name) => {
            actions.push(SyncAction::GitRemoteRemove { name }.into());
        }
        MenuCmd::FetchRemote(remote) => {
            actions.push(SyncAction::GitFetchRemote { remote }.into());
        }
        MenuCmd::PickPullFrom(remote) => {
            ops.git_ui.pick_remote = remote;
            ops.git_ui.show_pull_from = true;
        }
        MenuCmd::PickPushTo(remote) => {
            ops.git_ui.pick_remote = remote;
            ops.git_ui.show_push_to = true;
        }
        MenuCmd::OpenRemoteAdd => ops.git_ui.show_remote_add = true,
        MenuCmd::Commit(push) => actions.push(SyncAction::GitCommit { push }.into()),
        MenuCmd::ToggleAmend => ops.git_ui.amend_last = !ops.git_ui.amend_last,
        MenuCmd::CheckAll(check) => {
            if check {
                ops.git_ui.deselected.clear();
            } else {
                ops.git_ui.deselected = ops.all_paths.iter().cloned().collect();
            }
        }
        MenuCmd::Discard(all) => {
            actions.push(SyncAction::GitDiscard { all }.into());
        }
        MenuCmd::Checkout(branch) => actions.push(SyncAction::GitCheckout { branch }.into()),
        MenuCmd::OpenBranches => {
            ops.git_ui.show_branches = true;
            actions.push(SyncAction::GitBranchesLoad.into());
        }
        MenuCmd::ReloadBranches => actions.push(SyncAction::GitBranchesLoad.into()),
        MenuCmd::OpenTags => {
            ops.git_ui.show_tags = true;
            actions.push(SyncAction::GitTagsLoad.into());
        }
        MenuCmd::OpenWorktrees => {
            ops.git_ui.show_worktrees = true;
            actions.push(SyncAction::GitWorktreesLoad.into());
        }
        MenuCmd::OpenFolder => {
            actions.push(ShellAction::OpenInFolder(ops.repo_path.clone()).into());
        }
        MenuCmd::CopyPath => {
            actions.push(ShellAction::CopyText(ops.repo_path.clone()).into());
        }
        MenuCmd::SetSort(by_status) => ops.git_ui.sort_by_status = by_status,
        MenuCmd::SetView(view) => {
            ops.git_ui.view = view;
            actions.push(SyncAction::GitLogLoad.into());
        }
    }
    let _ = s;
}

/// Draw one level of the command menu as a floating Area. Submenu children
/// open on hover, flipped to the left near the right screen edge.
#[allow(clippy::too_many_arguments)]
fn draw_menu_level(
    ectx: &egui::Context,
    p: &ThemePalette,
    menu_id: &'static str,
    pos: egui::Pos2,
    depth: usize,
    path: &mut Vec<usize>,
    entries: &[MenuEntrySpec],
    s: &crate::i18n::Strings,
    ops: &mut MenuOps<'_>,
    actions: &mut Vec<UiAction>,
) {
    // The id must identify this exact menu (its path chain), not just the
    // depth, so nested/sibling menus never collide.
    let area_id = egui::Id::unique((menu_id, path.clone()));
    let order = egui::Order::Foreground;
    let total_h: f32 = entries.iter().map(menu_row_height).sum::<f32>() + 8.0;
    // Content-based width (winc-style): each level is only as wide as its
    // widest row, not a fixed MENU_WIDTH.
    let menu_w = menu_level_width(ectx, entries);
    let wa = crate::ui::motion::with_alpha;

    let mut draw_rows = |ui: &mut Ui| {
        ui.set_width(menu_w);
        ui.set_max_width(menu_w);
        for (idx, entry) in entries.iter().enumerate() {
            if entry.separator {
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                continue;
            }
            let h = menu_row_height(entry);
            // Unique per (menu level, row) so nested menus don't collide.
            let row_path = {
                let mut v = path.clone();
                v.push(idx);
                v
            };
            let (rect, resp) = ui
                .push_id(("git_menu_row", menu_id, row_path.clone()), |ui| {
                    ui.allocate_exact_size(vec2(menu_w - 8.0, h), egui::Sense::click())
                })
                .inner;
            let hovered = entry.enabled && resp.hovered();
            let fg = if entry.enabled {
                p.text_primary
            } else {
                p.text_muted
            };

            // Hover highlight (accent tint + outline, same style as Krono menus).
            if hovered {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(6), wa(p.accent, 0.16));
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(6),
                    Stroke::new(1.0, wa(p.accent, 0.45)),
                    egui::StrokeKind::Inside,
                );
            }

            // Checkmark column for checked entries.
            if entry.checked {
                draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        pos2(rect.min.x + 18.0, rect.center().y),
                        vec2(13.0, 13.0),
                    ),
                    Icon::Check,
                    p.accent,
                );
            }
            let text_x = if entry.checked || !entry.children.is_empty() {
                rect.min.x + 30.0
            } else {
                rect.min.x + 12.0
            };

            // Title line (+ optional winc-style subtitle line).
            let title_g = ui
                .painter()
                .layout_no_wrap(entry.label.clone(), font_medium(12.5), fg);
            let sub_g = if entry.subtitle.is_empty() {
                None
            } else {
                let max_w = (rect.max.x - text_x - 6.0).max(40.0);
                let shown = ellipsize_to_width(ectx, &entry.subtitle, font_body(10.5), max_w);
                Some(
                    ui.painter()
                        .layout_no_wrap(shown, font_body(10.5), p.text_muted),
                )
            };
            let block_h = title_g.size().y + sub_g.as_ref().map_or(0.0, |g| g.size().y + 2.0);
            let ty = rect.center().y - block_h * 0.5;
            ui.painter().galley(pos2(text_x, ty), title_g.clone(), fg);
            if let Some(g) = &sub_g {
                ui.painter().galley(
                    pos2(text_x, ty + title_g.size().y + 2.0),
                    g.clone(),
                    p.text_muted,
                );
            }

            // Submenu arrow.
            if !entry.children.is_empty() {
                ui.painter().text(
                    pos2(rect.max.x - 14.0, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    "\u{203a}",
                    font_semibold(13.0),
                    if hovered { p.accent } else { p.text_muted },
                );
            }

            // Click handling.
            if entry.enabled && resp.clicked() {
                let keep_open = matches!(entry.cmd, MenuCmd::ToggleAmend | MenuCmd::SetSort(_));
                menu_exec(clone_cmd(&entry.cmd), s, ops, actions);
                if !keep_open && entry.children.is_empty() {
                    ops.git_ui.show_menu = false;
                    ops.git_ui.menu_path.clear();
                }
            }

            // Submenu — winc-style persistent path. The open path is stored
            // in GitUiState, so once a submenu is open it STAYS open when the
            // pointer leaves it; it is only replaced when another row of the
            // same menu is hovered, and closed when the menu closes.
            if !entry.children.is_empty()
                && (hovered || ops.git_ui.menu_path.starts_with(&row_path))
            {
                ops.git_ui.menu_path.truncate(depth);
                ops.git_ui.menu_path.push(idx);
                let screen = ectx.viewport_rect();
                let child_h: f32 = entry.children.iter().map(menu_row_height).sum::<f32>() + 8.0;
                let child_w = menu_level_width(ectx, &entry.children);
                // Place the submenu to the RIGHT of the parent menu
                // (level x origin), aligned with the hovered row's top
                // edge. When the right side has no room on screen, flip
                // to the LEFT of the parent menu instead.
                let menu_left = pos.x;
                let menu_right = pos.x + menu_w;
                let child_x = if menu_right + child_w + 8.0 <= screen.max.x {
                    menu_right + 4.0
                } else {
                    (menu_left - child_w - 4.0).max(screen.min.x + 4.0)
                };
                let child_y = rect
                    .min
                    .y
                    .min((screen.max.y - child_h - 8.0).max(screen.min.y + 4.0))
                    .max(screen.min.y + 4.0);
                path.push(idx);
                draw_menu_level(
                    ectx,
                    p,
                    menu_id,
                    pos2(child_x, child_y),
                    depth + 1,
                    path,
                    &entry.children,
                    s,
                    ops,
                    actions,
                );
            }
        }
    };

    let frame = egui::Frame::popup(&egui::Style::default())
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(4))
        .shadow(p.shadow_elevated);
    let frame_margin = frame.inner_margin + frame.outer_margin;
    let area_w = menu_w + (frame_margin.left + frame_margin.right) as f32;
    egui::Area::new(area_id)
        .order(order)
        .fixed_pos(pos)
        .show(ectx, |ui| {
            ui.set_width(area_w);
            frame.show(ui, |ui| {
                if total_h > 460.0 {
                    egui::ScrollArea::vertical()
                        .max_height(460.0)
                        .auto_shrink([false, false])
                        .show(ui, draw_rows);
                } else {
                    draw_rows(ui);
                }
            });
        });
}

/// Clone a MenuCmd (all variants are cheap clones).
fn clone_cmd(cmd: &MenuCmd) -> MenuCmd {
    match cmd {
        MenuCmd::None => MenuCmd::None,
        MenuCmd::Pull => MenuCmd::Pull,
        MenuCmd::Push => MenuCmd::Push,
        MenuCmd::Fetch => MenuCmd::Fetch,
        MenuCmd::OpenPullFrom => MenuCmd::OpenPullFrom,
        MenuCmd::OpenPushTo => MenuCmd::OpenPushTo,
        MenuCmd::OpenStashes => MenuCmd::OpenStashes,
        MenuCmd::OpenRemotes => MenuCmd::OpenRemotes,
        MenuCmd::RemoteRemove(n) => MenuCmd::RemoteRemove(n.clone()),
        MenuCmd::FetchRemote(n) => MenuCmd::FetchRemote(n.clone()),
        MenuCmd::PickPullFrom(n) => MenuCmd::PickPullFrom(n.clone()),
        MenuCmd::PickPushTo(n) => MenuCmd::PickPushTo(n.clone()),
        MenuCmd::OpenRemoteAdd => MenuCmd::OpenRemoteAdd,
        MenuCmd::Commit(p) => MenuCmd::Commit(*p),
        MenuCmd::ToggleAmend => MenuCmd::ToggleAmend,
        MenuCmd::CheckAll(c) => MenuCmd::CheckAll(*c),
        MenuCmd::Discard(a) => MenuCmd::Discard(*a),
        MenuCmd::Checkout(b) => MenuCmd::Checkout(b.clone()),
        MenuCmd::OpenBranches => MenuCmd::OpenBranches,
        MenuCmd::ReloadBranches => MenuCmd::ReloadBranches,
        MenuCmd::OpenTags => MenuCmd::OpenTags,
        MenuCmd::OpenWorktrees => MenuCmd::OpenWorktrees,
        MenuCmd::OpenFolder => MenuCmd::OpenFolder,
        MenuCmd::CopyPath => MenuCmd::CopyPath,
        MenuCmd::SetSort(b) => MenuCmd::SetSort(*b),
        MenuCmd::SetView(v) => MenuCmd::SetView(*v),
    }
}

/// Render the whole winc-style command menu below `anchor`, with a full-screen
/// invisible layer behind it that closes the menu when clicking outside.
fn render_command_menu(
    ectx: &egui::Context,
    p: &ThemePalette,
    anchor: Rect,
    s: &crate::i18n::Strings,
    ops: &mut MenuOps<'_>,
    actions: &mut Vec<UiAction>,
) {
    // Background click-catcher: closes the menu on any click outside it.
    let screen = ectx.viewport_rect();
    let bg = egui::Area::new(egui::Id::unique("git_menu_bg"))
        .order(egui::Order::Background)
        .fixed_pos(screen.min)
        .show(ectx, |ui| ui.allocate_rect(screen, egui::Sense::click()));
    if bg.inner.clicked() {
        ops.git_ui.show_menu = false;
        ops.git_ui.menu_path.clear();
        return;
    }

    let entries = build_command_menu(s, ops);
    let top_w = menu_level_width(ectx, &entries);
    let menu_x =
        (anchor.center().x - top_w * 0.5).clamp(screen.min.x + 8.0, screen.max.x - top_w - 8.0);
    let menu_pos = pos2(menu_x, anchor.max.y + 6.0);
    let mut path: Vec<usize> = Vec::new();
    draw_menu_level(
        ectx,
        p,
        "git_command_menu",
        menu_pos,
        0,
        &mut path,
        &entries,
        s,
        ops,
        actions,
    );
}

/// winc "Pull from… / Push to…" dialog: pick a remote and a branch, then run
/// the transfer. Shared by both directions.
fn render_transfer_window(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
    s: &crate::i18n::Strings,
    push: bool,
) {
    let open_field: &mut bool = if push {
        &mut ctx.git_ui.show_push_to
    } else {
        &mut ctx.git_ui.show_pull_from
    };
    let mut open = *open_field;
    let title = if push { s.git_push_to } else { s.git_pull_from };
    let branches: Vec<BranchInfo> = ctx.git_ui.branches.to_vec();
    let remotes: Vec<String> = ctx.git_ui.remote_names.to_vec();
    let busy = ctx.busy;
    egui::Window::new(
        egui::RichText::new(title)
            .font(font_medium(13.0))
            .color(p.text_primary),
    )
    .open(&mut open)
    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
    .collapsible(false)
    .resizable(false)
    .default_width(340.0)
    .frame(themed_frame(p, Margin::same(16)))
    .show(ui.ctx(), |ui| {
        apply_popup_visuals(ui, p);
        ui.add_space(2.0);
        // Remote picker.
        ui.label(
            egui::RichText::new(s.git_pick_remote)
                .font(font_medium(12.0))
                .color(p.text_secondary),
        );
        ui.add_space(2.0);
        if remotes.is_empty() {
            ui.label(
                egui::RichText::new(s.git_no_remote)
                    .font(font_body(12.0))
                    .color(p.text_muted),
            );
        } else {
            let cur = if ctx.git_ui.pick_remote.is_empty() {
                s.git_pick_remote.to_string()
            } else {
                ctx.git_ui.pick_remote.clone()
            };
            egui::ComboBox::from_id_salt("git_transfer_remote")
                .selected_text(&cur)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    apply_popup_visuals(ui, p);
                    for r in &remotes {
                        if ui
                            .selectable_label(ctx.git_ui.pick_remote == *r, r)
                            .clicked()
                        {
                            ctx.git_ui.pick_remote = r.clone();
                        }
                    }
                });
        }
        ui.add_space(8.0);
        // Branch picker.
        ui.label(
            egui::RichText::new(s.git_pick_branch)
                .font(font_medium(12.0))
                .color(p.text_secondary),
        );
        ui.add_space(2.0);
        if branches.is_empty() {
            ui.label(
                egui::RichText::new("—")
                    .font(font_mono(12.0))
                    .color(p.text_muted),
            );
        } else {
            let cur = if ctx.git_ui.pick_branch.is_empty() {
                s.git_pick_branch.to_string()
            } else {
                ctx.git_ui.pick_branch.clone()
            };
            egui::ComboBox::from_id_salt("git_transfer_branch")
                .selected_text(&cur)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    apply_popup_visuals(ui, p);
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            for b in &branches {
                                if ui
                                    .selectable_label(ctx.git_ui.pick_branch == b.name, &b.name)
                                    .clicked()
                                {
                                    ctx.git_ui.pick_branch = b.name.clone();
                                }
                            }
                        });
                });
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let can_run = !busy && !ctx.git_ui.pick_remote.is_empty();
            let label = if push { s.git_push_btn } else { s.git_pull_btn };
            let resp = primary_button(ui, p, Some(Icon::Sync), label, !can_run);
            if resp.clicked() && can_run {
                let branch = if ctx.git_ui.pick_branch.is_empty() {
                    "HEAD".to_string()
                } else {
                    ctx.git_ui.pick_branch.clone()
                };
                if push {
                    actions.push(
                        SyncAction::GitPushTo {
                            remote: ctx.git_ui.pick_remote.clone(),
                            branch,
                        }
                        .into(),
                    );
                } else {
                    actions.push(
                        SyncAction::GitPullFrom {
                            remote: ctx.git_ui.pick_remote.clone(),
                            branch,
                        }
                        .into(),
                    );
                }
                *open_field = false;
            }
            let cancel = secondary_button(ui, p, None, s.cancel_btn);
            if cancel.clicked() {
                *open_field = false;
            }
        });
    });
    if !open {
        *open_field = false;
    }
}

/// winc "Add remote…" dialog: name + URL text inputs.
fn render_remote_add_window(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
    s: &crate::i18n::Strings,
) {
    let mut open = ctx.git_ui.show_remote_add;
    egui::Window::new(
        egui::RichText::new(s.git_add_remote)
            .font(font_medium(13.0))
            .color(p.text_primary),
    )
    .open(&mut open)
    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
    .collapsible(false)
    .resizable(false)
    .default_width(360.0)
    .frame(themed_frame(p, Margin::same(16)))
    .show(ui.ctx(), |ui| {
        apply_popup_visuals(ui, p);
        ui.add_space(2.0);
        let _ = styled_text_input(
            ui,
            p,
            &mut ctx.git_ui.remote_name_draft,
            s.git_remote_name_hint,
            false,
            ui.available_width(),
        );
        ui.add_space(8.0);
        let _ = styled_text_input(
            ui,
            p,
            &mut ctx.git_ui.remote_url_draft,
            s.git_remote_url_hint,
            false,
            ui.available_width(),
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let can_run = !ctx.busy
                && !ctx.git_ui.remote_name_draft.trim().is_empty()
                && !ctx.git_ui.remote_url_draft.trim().is_empty();
            let resp = primary_button(ui, p, Some(Icon::Plus), s.git_add_btn, !can_run);
            if resp.clicked() && can_run {
                actions.push(
                    SyncAction::GitRemoteAdd {
                        name: ctx.git_ui.remote_name_draft.trim().to_string(),
                        url: ctx.git_ui.remote_url_draft.trim().to_string(),
                    }
                    .into(),
                );
                ctx.git_ui.show_remote_add = false;
            }
            let cancel = secondary_button(ui, p, None, s.cancel_btn);
            if cancel.clicked() {
                ctx.git_ui.show_remote_add = false;
            }
        });
    });
    if !open {
        ctx.git_ui.show_remote_add = false;
    }
}

fn render_plain_window(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    title: &str,
    id: &str,
    text: &str,
) {
    let mut open = true;
    egui::Window::new(
        egui::RichText::new(title)
            .font(font_medium(13.0))
            .color(p.text_primary),
    )
    .open(&mut open)
    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
    .collapsible(false)
    .resizable(true)
    .default_width(420.0)
    .default_height(320.0)
    .frame(themed_frame(p, Margin::same(16)))
    .show(ui.ctx(), |ui| {
        apply_popup_visuals(ui, p);
        egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if text.trim().is_empty() {
                    ui.label(
                        egui::RichText::new("—")
                            .font(font_mono(12.0))
                            .color(p.text_muted),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(text)
                            .font(font_mono(12.0))
                            .color(p.text_secondary),
                    );
                }
            });
    });
    if !open {
        match id {
            "git_tags_win" => ctx.git_ui.show_tags = false,
            "git_remotes_win" => ctx.git_ui.show_remotes = false,
            "git_worktrees_win" => ctx.git_ui.show_worktrees = false,
            _ => {}
        }
    }
}

fn render_branches_window(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
) {
    let s = strings(ctx.lang);
    let mut open = ctx.git_ui.show_branches;
    let branches: Vec<BranchInfo> = ctx.git_ui.branches.to_vec();
    egui::Window::new(
        egui::RichText::new(s.git_branches)
            .font(font_medium(13.0))
            .color(p.text_primary),
    )
    .open(&mut open)
    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
    .collapsible(false)
    .default_width(360.0)
    .default_height(340.0)
    .frame(themed_frame(p, Margin::same(16)))
    .show(ui.ctx(), |ui| {
        apply_popup_visuals(ui, p);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if branches.is_empty() {
                ui.label(
                    egui::RichText::new("—")
                        .font(font_mono(12.0))
                        .color(p.text_muted),
                );
                return;
            }
            for br in &branches {
                let (resp, br, del) = ui
                    .horizontal(|ui| {
                        if br.current {
                            draw_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    pos2(ui.cursor().min.x + 7.0, ui.cursor().center().y),
                                    vec2(13.0, 13.0),
                                ),
                                Icon::Check,
                                p.accent_text,
                            );
                            ui.add_space(20.0);
                        } else {
                            ui.add_space(22.0);
                        }
                        let resp = ui.selectable_label(br.current, &br.name);
                        let mut del = None;
                        if !br.current {
                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                let d = icon_button(ui, p, Icon::Trash, s.git_stash_drop, false);
                                if d.clicked() && !ctx.busy {
                                    del = Some(br.name.clone());
                                }
                            });
                        }
                        (resp, br, del)
                    })
                    .inner;
                if resp.clicked() && !br.current && !ctx.busy {
                    actions.push(
                        SyncAction::GitCheckout {
                            branch: br.name.clone(),
                        }
                        .into(),
                    );
                }
                if let Some(name) = del {
                    actions.push(SyncAction::GitDeleteBranch { branch: name }.into());
                }
            }
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        let _ = styled_text_input(
            ui,
            p,
            &mut ctx.git_ui.new_branch_draft,
            s.git_new_branch_hint,
            false,
            ui.available_width(),
        );
        ui.add_space(6.0);
        let resp = primary_button(ui, p, Some(Icon::Plus), s.git_create_branch, false);
        if resp.clicked() && !ctx.git_ui.new_branch_draft.trim().is_empty() && !ctx.busy {
            actions.push(SyncAction::GitCreateBranch.into());
        }
    });
    if !open {
        ctx.git_ui.show_branches = false;
    }
}

fn render_stashes_window(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
) {
    let s = strings(ctx.lang);
    let mut open = ctx.git_ui.show_stashes;
    let text = ctx.git_ui.stashes_text.to_string();
    egui::Window::new(
        egui::RichText::new(s.git_stashes)
            .font(font_medium(13.0))
            .color(p.text_primary),
    )
    .open(&mut open)
    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
    .collapsible(false)
    .default_width(460.0)
    .default_height(360.0)
    .frame(themed_frame(p, Margin::same(16)))
    .show(ui.ctx(), |ui| {
        apply_popup_visuals(ui, p);
        let _ = styled_text_input(
            ui,
            p,
            &mut ctx.git_ui.stash_msg_draft,
            s.git_stash_msg_hint,
            false,
            ui.available_width(),
        );
        ui.add_space(6.0);
        let resp = secondary_button(ui, p, Some(Icon::Plus), s.git_stash_changes);
        if resp.clicked() && !ctx.busy {
            actions.push(SyncAction::GitStash.into());
        }
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            if text.trim().is_empty() {
                ui.label(
                    egui::RichText::new("—")
                        .font(font_mono(12.0))
                        .color(p.text_muted),
                );
                return;
            }
            let mut do_index: Option<(usize, bool)> = None;
            let mut do_drop: Option<usize> = None;
            for line in text.lines() {
                // Lines look like: stash@{0}: On main: message
                let idx = parse_stash_index(line);
                let msg = line
                    .find(':')
                    .map(|pos| line[pos + 1..].trim().to_string())
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(msg)
                            .font(font_mono(12.0))
                            .color(p.text_secondary),
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let drop = secondary_button(ui, p, Some(Icon::Trash), s.git_stash_drop);
                        if drop.clicked() && !ctx.busy {
                            if let Some(i) = idx {
                                do_drop = Some(i);
                            }
                        }
                        let apply = secondary_button(ui, p, Some(Icon::Check), s.git_stash_apply);
                        if apply.clicked() && !ctx.busy {
                            if let Some(i) = idx {
                                do_index = Some((i, true));
                            }
                        }
                    });
                });
            }
            if let Some((i, pop)) = do_index {
                actions.push(SyncAction::GitStashApply { index: i, pop }.into());
            }
            if let Some(i) = do_drop {
                actions.push(SyncAction::GitStashDrop { index: i }.into());
            }
        });
    });
    if !open {
        ctx.git_ui.show_stashes = false;
    }
}

fn parse_stash_index(line: &str) -> Option<usize> {
    let start = line.find("{")?;
    let end = line.find('}')?;
    if start < end {
        line[start + 1..end].parse().ok()
    } else {
        None
    }
}

fn render_changes_view(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
    ctrl_enter: bool,
) {
    let s = strings(ctx.lang);

    // Branch / HEAD summary line (winc shows it under the repo name).
    if let Some(st) = ctx.git_ui.status.as_ref() {
        let mut parts: Vec<String> = Vec::new();
        if let Some(h) = st.head_short.as_deref() {
            parts.push(h.to_string());
        }
        parts.push(match st.remote.as_deref() {
            Some(r) => r.to_string(),
            None => s.git_no_remote.to_string(),
        });
        ui.label(
            egui::RichText::new(parts.join("  ·  "))
                .font(font_mono(11.5))
                .color(p.text_secondary),
        );
    }
    ui.add_space(8.0);

    let selected_count = ctx
        .git_ui
        .status
        .as_ref()
        .map(|st| {
            st.changes
                .len()
                .saturating_add(st.untracked.len())
                .saturating_sub(
                    ctx.git_ui
                        .deselected
                        .iter()
                        .filter(|d| {
                            st.changes
                                .iter()
                                .chain(st.untracked.iter())
                                .any(|c| &c.path == *d)
                        })
                        .count(),
                )
        })
        .unwrap_or(0);

    let commit_label = s.git_commit_n.replace("{n}", &selected_count.to_string());

    // winc "View and sort": optionally sort the change list by status letter.
    let mut sorted_status: Option<GitRepoStatus> = None;
    if let (true, Some(st)) = (ctx.git_ui.sort_by_status, ctx.git_ui.status.as_ref()) {
        let mut owned = st.clone();
        owned.changes.sort_by(|a, b| {
            a.status_letter()
                .cmp(b.status_letter())
                .then(a.path.cmp(&b.path))
        });
        owned.untracked.sort_by(|a, b| {
            a.status_letter()
                .cmp(b.status_letter())
                .then(a.path.cmp(&b.path))
        });
        sorted_status = Some(owned);
    }
    let shown_status: Option<GitRepoStatus> = sorted_status.or_else(|| ctx.git_ui.status.clone());

    let list_area = |ui: &mut Ui, ctx: &mut GitPanelCtx<'_>, actions: &mut Vec<UiAction>| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .max_height(430.0)
            .show(ui, |ui| {
                let Some(st) = shown_status.as_ref() else {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(if ctx.busy { "…" } else { " " })
                            .font(font_body(12.5))
                            .color(p.text_muted),
                    );
                    return;
                };
                if st.changes.is_empty() && st.untracked.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(s.git_no_changes)
                            .font(font_body(12.5))
                            .color(p.text_muted),
                    );
                    return;
                }
                if !st.changes.is_empty() {
                    render_group(
                        ui,
                        p,
                        st,
                        ctx,
                        actions,
                        s.git_changes,
                        st.changes.len(),
                        true,
                    );
                }
                if !st.untracked.is_empty() {
                    ui.add_space(6.0);
                    render_group(
                        ui,
                        p,
                        st,
                        ctx,
                        actions,
                        s.git_untracked_files,
                        st.untracked.len(),
                        false,
                    );
                }
                // winc-style bulk revert of the current checkbox selection.
                let selected_revert_paths: Vec<String> = {
                    let keep = |c: &GitChange| !ctx.git_ui.deselected.contains(&c.path);
                    st.changes
                        .iter()
                        .filter(|c| keep(c))
                        .map(|c| c.repo_path.clone())
                        .chain(
                            st.untracked
                                .iter()
                                .filter(|c| keep(c))
                                .map(|c| c.path.clone()),
                        )
                        .collect()
                };
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let resp = secondary_button(
                        ui,
                        p,
                        Some(Icon::Undo),
                        &s.git_revert_selected
                            .replace("{n}", &selected_revert_paths.len().to_string()),
                    );
                    if resp.clicked() && !selected_revert_paths.is_empty() && !ctx.revert_busy {
                        actions.push(
                            SyncAction::GitRevertFiles {
                                paths: selected_revert_paths,
                            }
                            .into(),
                        );
                    }
                });
            });
    };

    let list_card = glass_frame(
        ui,
        p,
        GlassTier::Regular,
        CornerRadius::same(10),
        Margin::symmetric(10, 8),
        1.0,
        |ui| list_area(ui, ctx, actions),
    );
    let _ = list_card;
    ui.add_space(10.0);

    // ── Commit box (winc-style bottom panel) ────────────────────────────
    let mut do_commit = |ctx: &mut GitPanelCtx<'_>, push: bool| {
        if !ctx.busy {
            actions.push(SyncAction::GitCommit { push }.into());
        }
    };

    glass_frame(
        ui,
        p,
        GlassTier::Regular,
        CornerRadius::same(10),
        Margin::symmetric(14, 10),
        1.0,
        |ui| {
            let mut amend = ctx.git_ui.amend_last;
            if ui
                .add(egui::Checkbox::new(&mut amend, s.git_amend_last))
                .changed()
            {
                ctx.git_ui.amend_last = amend;
            }
            ui.add_space(4.0);
            let _ = styled_text_input(
                ui,
                p,
                &mut ctx.git_ui.commit_msg,
                s.git_commit_msg_hint,
                false,
                ui.available_width(),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let resp = primary_button(ui, p, Some(Icon::Check), &commit_label, false);
                if resp.clicked() {
                    do_commit(ctx, false);
                }
                let resp2 = secondary_button(ui, p, None, s.git_commit_and_push);
                if resp2.clicked() && !ctx.busy {
                    do_commit(ctx, true);
                }
            });
        },
    );

    if ctrl_enter {
        do_commit(ctx, false);
    }
}

fn render_log_view(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
) {
    let s = strings(ctx.lang);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(s.git_log)
                .font(font_medium(13.0))
                .color(p.text_primary),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, p, Icon::Sync, s.git_refresh_btn, false).clicked() && !ctx.busy {
                actions.push(SyncAction::GitLogLoad.into());
            }
        });
    });
    ui.add_space(4.0);
    let text = ctx.git_ui.log_text.to_string();
    let card = glass_frame(
        ui,
        p,
        GlassTier::Regular,
        CornerRadius::same(10),
        Margin::symmetric(10, 8),
        1.0,
        |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(460.0)
                .show(ui, |ui| {
                    if text.trim().is_empty() {
                        ui.label(
                            egui::RichText::new(if ctx.busy { "…" } else { "—" })
                                .font(font_mono(12.0))
                                .color(p.text_muted),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(text)
                                .font(font_mono(12.0))
                                .color(p.text_secondary),
                        );
                    }
                });
        },
    );
    let _ = card;
}

fn render_output_view(
    ui: &mut Ui,
    p: &ThemePalette,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
) {
    let s = strings(ctx.lang);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(s.git_output)
                .font(font_medium(13.0))
                .color(p.text_primary),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, p, Icon::Trash, s.git_clear_output, false).clicked() {
                git_local::clear_console();
            }
            if icon_button(ui, p, Icon::RotateCcw, s.git_refresh_btn, false).clicked() {
                actions.push(SyncAction::GitLogLoad.into());
            }
        });
    });
    ui.add_space(4.0);
    let lines = git_local::console_lines();
    let text = lines.join("\n");
    let card = glass_frame(
        ui,
        p,
        GlassTier::Regular,
        CornerRadius::same(10),
        Margin::symmetric(10, 8),
        1.0,
        |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(460.0)
                .show(ui, |ui| {
                    if text.trim().is_empty() {
                        ui.label(
                            egui::RichText::new("—")
                                .font(font_mono(12.0))
                                .color(p.text_muted),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(text)
                                .font(font_mono(11.5))
                                .color(p.text_secondary),
                        );
                    }
                });
        },
    );
    let _ = card;
    let _ = ctx;
}

#[allow(clippy::too_many_arguments)]
fn render_group(
    ui: &mut Ui,
    p: &ThemePalette,
    st: &GitRepoStatus,
    ctx: &mut GitPanelCtx<'_>,
    actions: &mut Vec<UiAction>,
    title: &str,
    count: usize,
    with_numstat: bool,
) {
    let items: &Vec<GitChange> = if with_numstat {
        &st.changes
    } else {
        &st.untracked
    };
    let all_selected = items
        .iter()
        .all(|c| !ctx.git_ui.deselected.contains(&c.path));

    ui.horizontal(|ui| {
        let mut select_all = all_selected;
        if ui.add(egui::Checkbox::new(&mut select_all, "")).changed() {
            for c in items {
                if select_all {
                    ctx.git_ui.deselected.remove(&c.path);
                } else {
                    ctx.git_ui.deselected.insert(c.path.clone());
                }
            }
        }
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(format!("{title} ({count})"))
                .font(font_medium(12.5))
                .color(p.text_primary),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if with_numstat {
                let (adds, dels) = items.iter().fold((0usize, 0usize), |acc, c| {
                    let (a, d) = st.numstat.get(&c.path).copied().unwrap_or((0, 0));
                    (acc.0 + a, acc.1 + d)
                });
                if adds > 0 {
                    ui.label(
                        egui::RichText::new(format!("+{adds}"))
                            .font(font_mono(11.5))
                            .color(p.success),
                    );
                }
                if dels > 0 {
                    ui.label(
                        egui::RichText::new(format!("-{dels}"))
                            .font(font_mono(11.5))
                            .color(p.danger),
                    );
                }
            }
        });
    });
    ui.add_space(2.0);

    for ch in items {
        let s = strings(ctx.lang);
        let ectx = ui.ctx().clone();
        let repo_path = ch.repo_path.clone();
        let path_label = ch.path.clone();

        // Row hit area (covers the full row so hover/right-click work
        // anywhere on the line, winc-style).
        let row_rect = ui.available_rect_before_wrap();
        let row_hovered = ui.rect_contains_pointer(row_rect);

        ui.horizontal(|ui| {
            ui.add_space(14.0);
            let mut selected = !ctx.git_ui.deselected.contains(&ch.path);
            if ui.add(egui::Checkbox::new(&mut selected, "")).changed() {
                if selected {
                    ctx.git_ui.deselected.remove(&ch.path);
                } else {
                    ctx.git_ui.deselected.insert(ch.path.clone());
                }
            }
            ui.add_space(4.0);
            draw_icon(
                ui.painter(),
                Rect::from_center_size(
                    pos2(ui.cursor().min.x + 7.0, ui.cursor().center().y),
                    vec2(13.0, 13.0),
                ),
                file_icon_for(&ch.path),
                p.text_muted,
            );
            ui.add_space(20.0);
            ui.label(
                egui::RichText::new(&ch.path)
                    .font(font_mono(12.0))
                    .color(p.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let letter = ch.status_letter();
                ui.label(
                    egui::RichText::new(letter)
                        .font(font_mono(11.5))
                        .color(status_letter_color(p, letter)),
                );
                if with_numstat {
                    if let Some((a, d)) = st.numstat.get(&ch.path) {
                        if *d > 0 {
                            ui.label(
                                egui::RichText::new(format!("-{d}"))
                                    .font(font_mono(11.5))
                                    .color(p.danger),
                            );
                        }
                        if *a > 0 {
                            ui.label(
                                egui::RichText::new(format!("+{a}"))
                                    .font(font_mono(11.5))
                                    .color(p.success),
                            );
                        }
                    }
                }
                // Per-file revert button (winc parity): restores this
                // file to HEAD.
                let revert_btn = icon_button(
                    ui,
                    p,
                    Icon::Undo,
                    s.git_revert,
                    row_hovered && !ctx.revert_busy,
                );
                if revert_btn.clicked() && !ctx.revert_busy {
                    actions.push(
                        SyncAction::GitRevertFiles {
                            paths: vec![repo_path.clone()],
                        }
                        .into(),
                    );
                }
            });
        });

        // Right-click on the row opens the revert context menu.
        let ctx_open_id = Id::unique("git_row_ctx_open");
        if row_hovered && ui.input(|i| i.pointer.secondary_clicked()) {
            let pos = ui.input(|i| i.pointer.latest_pos()).unwrap_or(row_rect.min);
            ectx.data_mut(|d| {
                d.insert_temp(
                    ctx_open_id,
                    GitRowMenuOpen {
                        repo_path: repo_path.clone(),
                        path_label: path_label.clone(),
                        pos,
                    },
                )
            });
        }

        let open_menu = ectx.data(|d| d.get_temp::<GitRowMenuOpen>(ctx_open_id));
        if let Some(menu) = open_menu {
            if menu.repo_path != repo_path {
                // This row is not the menu owner: nothing to draw here.
                continue;
            }
            let pos = menu.pos;
            let screen = ectx.viewport_rect();

            // Full-viewport click catcher BELOW interactive widgets: a
            // click anywhere outside the menu closes it, while clicks on
            // rows / buttons still reach their widgets.
            let bg_resp = egui::Area::new(Id::unique("git_row_ctx_bg"))
                .order(egui::Order::Background)
                .fixed_pos(screen.min)
                .show(&ectx, |ui| ui.allocate_rect(screen, egui::Sense::click()))
                .inner;
            if bg_resp.clicked() {
                ectx.data_mut(|d| d.remove::<GitRowMenuOpen>(ctx_open_id));
                continue;
            }

            egui::Area::new(Id::unique("git_row_ctx_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos + vec2(4.0, 4.0))
                .show(&ectx, |ui| {
                    let frame = egui::Frame::popup(&egui::Style::default())
                        .fill(p.bg_elevated)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .inner_margin(Margin::symmetric(4, 4));
                    frame.show(ui, |ui| {
                        ui.label(
                            RichText::new(&menu.path_label)
                                .font(font_mono(11.5))
                                .color(p.text_muted),
                        );
                        ui.add_space(2.0);
                        let revert_one =
                            ui.button(RichText::new(s.git_revert).font(font_body(12.5)));
                        if revert_one.clicked() && !ctx.revert_busy {
                            actions.push(
                                SyncAction::GitRevertFiles {
                                    paths: vec![menu.repo_path.clone()],
                                }
                                .into(),
                            );
                            ectx.data_mut(|d| d.remove::<GitRowMenuOpen>(ctx_open_id));
                        }
                        let revert_sel =
                            ui.button(RichText::new(s.git_revert_selected).font(font_body(12.5)));
                        if revert_sel.clicked() && !ctx.revert_busy {
                            let keep = |c: &GitChange| !ctx.git_ui.deselected.contains(&c.path);
                            let paths: Vec<String> = st
                                .changes
                                .iter()
                                .filter(|c| keep(c))
                                .map(|c| c.repo_path.clone())
                                .chain(
                                    st.untracked
                                        .iter()
                                        .filter(|c| keep(c))
                                        .map(|c| c.path.clone()),
                                )
                                .collect();
                            actions.push(SyncAction::GitRevertFiles { paths }.into());
                            ectx.data_mut(|d| d.remove::<GitRowMenuOpen>(ctx_open_id));
                        }
                    });
                });
        }
    }
}

/// Payload describing which change row owns the open context menu.
#[derive(Clone)]
struct GitRowMenuOpen {
    repo_path: String,
    path_label: String,
    pos: egui::Pos2,
}
