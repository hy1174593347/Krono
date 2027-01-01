use crate::i18n::{strings, Lang};
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::theme::{font_body, font_medium, font_semibold, ThemePalette};
use crate::ui::{UiAction, VaultAction};
use eframe::egui::{self, pos2, vec2, CornerRadius, RichText, Sense, Ui};
use std::path::Path;

/// One entry of the `.trash` tree.
struct TrashNode {
    name: String,
    /// Slash-separated path relative to `.trash`.
    rel: String,
    is_dir: bool,
    children: Vec<TrashNode>,
}

fn scan_trash(dir: &Path, rel_prefix: &str, depth: usize) -> Vec<TrashNode> {
    let mut out: Vec<TrashNode> = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    let mut entries: Vec<std::path::PathBuf> =
        rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    entries.sort_by(|a, b| {
        let da = b.is_dir();
        let db = a.is_dir();
        da.cmp(&db)
            .then_with(|| a.file_name().cmp(&b.file_name()))
    });
    for path in entries {
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let rel = if rel_prefix.is_empty() {
            name.clone()
        } else {
            format!("{rel_prefix}/{name}")
        };
        let is_dir = path.is_dir();
        let children = if is_dir && depth < 8 {
            scan_trash(&path, &rel, depth + 1)
        } else {
            Vec::new()
        };
        out.push(TrashNode {
            name,
            rel,
            is_dir,
            children,
        });
    }
    out
}

fn count_nodes(nodes: &[TrashNode]) -> usize {
    nodes.iter().map(|n| 1 + count_nodes(&n.children)).sum()
}

/// Trash viewer panel: lists files and folders under `<vault>/.trash`,
/// folders expand as a tree, right-click offers restore / permanent delete.
pub fn render_trash_view(
    ui: &mut Ui,
    ctx: &egui::Context,
    p: &ThemePalette,
    lang: Lang,
    vault_dir: &Path,
    actions: &mut Vec<UiAction>,
) {
    let s = strings(lang);
    let trash_dir = vault_dir.join(".trash");
    let nodes = if trash_dir.is_dir() {
        scan_trash(&trash_dir, "", 0)
    } else {
        Vec::new()
    };

    // Header row: title + item count + empty-trash button.
    let total: usize = count_nodes(&nodes);
    ui.horizontal(|ui| {
        let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        draw_icon(ui.painter(), ir, Icon::Trash, p.accent_text);
        ui.add_space(6.0);
        ui.label(
            RichText::new(s.sb_module_trash)
                .font(font_semibold(15.0))
                .color(p.text_primary),
        );
        if total > 0 {
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("{total}"))
                    .font(font_body(11.5))
                    .color(p.text_muted),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if total > 0 {
                let empty_btn = egui::Button::new(
                    RichText::new(s.trash_empty_all)
                        .font(font_medium(12.0))
                        .color(p.danger),
                )
                .fill(egui::Color32::TRANSPARENT)
                .stroke(egui::Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(6));
                if ui.add_sized(vec2(110.0, 26.0), empty_btn).clicked() {
                    actions.push(VaultAction::TrashEmptyAll.into());
                }
                // 全部还原放在“清空回收站”左边（right_to_left 布局，后加的在左）。
                let restore_btn = egui::Button::new(
                    RichText::new(s.trash_restore_all)
                        .font(font_medium(12.0))
                        .color(p.accent_text),
                )
                .fill(egui::Color32::TRANSPARENT)
                .stroke(egui::Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(6));
                if ui.add_sized(vec2(96.0, 26.0), restore_btn).clicked() {
                    actions.push(VaultAction::TrashRestoreAll.into());
                }
            }
        });
    });
    ui.add_space(8.0);

    if nodes.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(s.trash_empty)
                    .font(font_medium(13.0))
                    .color(p.text_muted),
            );
        });
        draw_trash_menu(ctx, p, lang, actions);
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            render_trash_nodes(ui, ctx, p, lang, &nodes, actions);
        });

    draw_trash_menu(ctx, p, lang, actions);
}

fn render_trash_nodes(
    ui: &mut Ui,
    ctx: &egui::Context,
    p: &ThemePalette,
    lang: Lang,
    nodes: &[TrashNode],
    actions: &mut Vec<UiAction>,
) {
    let glass = crate::ui::empty_state::get_frame_bg_art(ctx).glass_ui;
    for node in nodes {
        if node.is_dir {
            // 自定义目录行：折叠箭头 + 悬停“还原”按钮。
            // 展开状态存在 temp data 里，跨帧保持。
            let open_id = egui::Id::unique(("trash_dir_open", &node.rel));
            let open = ctx.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
            let row_w = ui.available_width().max(80.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 26.0), Sense::click());
            let hovered = resp.hovered();
            if hovered {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(5), p.surface_hover(glass));
            }
            let chev_rect = egui::Rect::from_center_size(
                pos2(rect.left() + 10.0, rect.center().y),
                vec2(12.0, 12.0),
            );
            draw_icon(
                ui.painter(),
                chev_rect,
                if open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                p.text_muted,
            );
            let icon_rect = egui::Rect::from_center_size(
                pos2(rect.left() + 26.0, rect.center().y),
                vec2(14.0, 14.0),
            );
            draw_icon(
                ui.painter(),
                icon_rect,
                if open {
                    Icon::FolderOpen
                } else {
                    Icon::Folder
                },
                if hovered {
                    p.text_primary
                } else {
                    p.text_secondary
                },
            );
            let g = ui
                .painter()
                .layout_no_wrap(node.name.clone(), font_medium(12.5), p.text_primary);
            ui.painter().galley(
                pos2(rect.left() + 40.0, rect.center().y - g.size().y * 0.5),
                g,
                p.text_primary,
            );
            let on_btn = hover_restore_button(ui, &rect, hovered, p, glass);
            if resp.clicked() {
                if on_btn {
                    actions.push(VaultAction::TrashRestore(node.rel.clone()).into());
                } else {
                    ctx.data_mut(|d| d.insert_temp(open_id, !open));
                }
            }
            if resp.secondary_clicked() {
                open_trash_menu(ctx, &node.rel);
            }
            if open {
                ui.indent(("trash_indent", &node.rel), |ui| {
                    render_trash_nodes(ui, ctx, p, lang, &node.children, actions);
                });
            }
        } else {
            let row_w = ui.available_width().max(80.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 26.0), Sense::click());
            if resp.hovered() {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(5), p.surface_hover(glass));
            }
            let icon_rect = egui::Rect::from_center_size(
                pos2(rect.left() + 18.0, rect.center().y),
                vec2(13.0, 13.0),
            );
            draw_icon(
                ui.painter(),
                icon_rect,
                Icon::Document,
                if resp.hovered() {
                    p.text_primary
                } else {
                    p.text_secondary
                },
            );
            let g = ui
                .painter()
                .layout_no_wrap(node.name.clone(), font_body(12.0), p.text_primary);
            ui.painter().galley(
                pos2(rect.left() + 32.0, rect.center().y - g.size().y * 0.5),
                g,
                p.text_primary,
            );
            let on_btn = hover_restore_button(ui, &rect, resp.hovered(), p, glass);
            if resp.clicked() && on_btn {
                actions.push(VaultAction::TrashRestore(node.rel.clone()).into());
            }
            if resp.secondary_clicked() {
                open_trash_menu(ctx, &node.rel);
            }
        }
    }
}

/// 行尾的“还原”小按钮：行悬停时显示。返回指针是否落在按钮区域内，
/// 由调用方结合行的 clicked 事件决定动作（还原 / 展开折叠）。
fn hover_restore_button(
    ui: &mut Ui,
    row_rect: &egui::Rect,
    row_hovered: bool,
    p: &ThemePalette,
    glass: bool,
) -> bool {
    if !row_hovered {
        return false;
    }
    let btn_r = egui::Rect::from_center_size(
        pos2(row_rect.right() - 16.0, row_rect.center().y),
        vec2(22.0, 22.0),
    );
    let ptr = ui.ctx().pointer_hover_pos();
    let hov = ptr.is_some_and(|mp| btn_r.contains(mp));
    if hov {
        ui.painter()
            .rect_filled(btn_r, CornerRadius::same(5), p.surface_hover(glass));
    }
    draw_icon(
        ui.painter(),
        btn_r,
        Icon::RotateCcw,
        if hov { p.accent_text } else { p.text_muted },
    );
    hov
}

#[derive(Clone)]
struct TrashMenuOpen {
    rel: String,
    pos: egui::Pos2,
}

fn open_trash_menu(ctx: &egui::Context, rel: &str) {
    let pos = ctx
        .pointer_latest_pos()
        .unwrap_or_else(|| egui::pos2(0.0, 0.0));
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique("trash_ctx_open"),
            TrashMenuOpen {
                rel: rel.to_string(),
                pos,
            },
        )
    });
}

/// Draws the right-click popup (Restore / Delete permanently) plus a
/// background click-catcher that closes it. Persisted across frames via
/// temp data; rows call `open_trash_menu` on secondary click.
fn draw_trash_menu(
    ctx: &egui::Context,
    p: &ThemePalette,
    lang: Lang,
    actions: &mut Vec<UiAction>,
) {
    let open_id = egui::Id::unique("trash_ctx_open");
    let Some(menu) = ctx.data(|d| d.get_temp::<TrashMenuOpen>(open_id)) else {
        return;
    };
    let rel = &menu.rel;
    let pos = menu.pos;
    let s = strings(lang);

    // Background click-catcher BELOW interactive widgets: clicks on tree
    // rows still reach the rows; clicks elsewhere close the menu.
    let screen = ctx.viewport_rect();
    let bg = egui::Area::new(egui::Id::unique("trash_ctx_bg"))
        .order(egui::Order::Background)
        .fixed_pos(screen.min)
        .show(ctx, |ui| ui.allocate_rect(screen, Sense::click()));
    if bg.inner.clicked() {
        ctx.data_mut(|d| d.remove::<TrashMenuOpen>(open_id));
        return;
    }

    egui::Area::new(egui::Id::unique("trash_ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos + vec2(4.0, 4.0))
        .show(ctx, |ui| {
            let frame = egui::Frame::popup(&egui::Style::default())
                .fill(p.bg_elevated)
                .stroke(egui::Stroke::new(1.0, p.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(4))
                .shadow(p.shadow_elevated);
            frame.show(ui, |ui| {
                ui.set_width(170.0);
                let glass = crate::ui::empty_state::get_frame_bg_art(ctx).glass_ui;
                let row = |ui: &mut Ui, label: &str, color: egui::Color32| -> bool {
                    let (r, resp) = ui.allocate_exact_size(vec2(162.0, 26.0), Sense::click());
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(r, CornerRadius::same(5), p.surface_hover(glass));
                    }
                    let g = ui
                        .painter()
                        .layout_no_wrap(label.to_string(), font_medium(12.0), color);
                    ui.painter().galley(
                        pos2(r.left() + 10.0, r.center().y - g.size().y * 0.5),
                        g,
                        color,
                    );
                    resp.clicked()
                };
                if row(ui, s.trash_restore, p.text_primary) {
                    actions.push(VaultAction::TrashRestore(rel.clone()).into());
                    ctx.data_mut(|d| d.remove::<TrashMenuOpen>(open_id));
                }
                if row(ui, s.trash_delete_permanent, p.danger) {
                    actions.push(VaultAction::TrashPurge(rel.clone()).into());
                    ctx.data_mut(|d| d.remove::<TrashMenuOpen>(open_id));
                }
            });
        });
}
