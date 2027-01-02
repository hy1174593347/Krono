//! 侧边栏文件夹：文件夹节点的渲染。（AI 补充的中文注释）
use super::tree::{is_folder_move_allowed, FolderDragState, FolderRowGeom, ItemDragState};
use crate::i18n::{strings, Lang};
use crate::ui::components::{context_menu_row, hairline_h};
use crate::ui::icons::{draw_icon, Icon};
use crate::ui::motion::{anim_bool_eased, lerp_color, with_alpha};
use crate::ui::theme::{font_medium, ThemePalette};
use crate::ui::{CreateItemKind, UiAction, VaultAction};
use eframe::egui;
use eframe::egui::{pos2, vec2, CornerRadius, CursorIcon, Rect, Sense, Stroke, Ui};

/// Measure the natural width of a context-menu level: widest row label plus
/// the fixed icon gutter, right padding and submenu arrow allowance. Mirrors
/// what context_menu_row paints (font_medium(12.5) + row text color) so CJK
/// text is measured with the same glyph fallback.
fn ctx_menu_width(ui: &Ui, labels: &[&str], allow_arrow: bool) -> f32 {
    let mut text_w = 0.0_f32;
    for label in labels {
        let g = ui.ctx().fonts_mut(|f| {
            f.layout_no_wrap(
                (*label).to_string(),
                font_medium(12.5),
                egui::Color32::WHITE,
            )
        });
        text_w = text_w.max(g.size().x);
    }
    let arrow = if allow_arrow { 18.0 } else { 0.0 };
    (28.0 + text_w + 16.0 + arrow).clamp(110.0, 380.0)
}

/// Single click handler for "New subfolder", shared by BOTH the hover "+"
/// popup menu and the right-click context menu. It only queues the action;
/// the frame-level action handler opens the input dialog (identical timing
/// for both menus). `plus_menu_id` closes the hand-rolled popup when set;
/// the egui-managed right-click menu does not need it.
fn emit_start_create_subfolder(
    actions: &mut Vec<UiAction>,
    folder: &str,
    ctx: &egui::Context,
    plus_menu_id: Option<egui::Id>,
) {
    actions.push(VaultAction::StartCreateSubfolder(folder.to_string()).into());
    if let Some(id) = plus_menu_id {
        ctx.data_mut(|d| d.insert_temp(id, false));
    }
    ctx.request_repaint();
}

#[allow(clippy::too_many_arguments)]
/// 渲染 flat 文件夹 row。
pub(super) fn render_flat_folder_row(
    ui: &mut Ui,
    p: &ThemePalette,
    lang: Lang,
    folder_path: &str,
    parent_prefix: &str,
    display_folder_name: &str,
    depth: usize,
    is_open: bool,
    is_pinned: bool,
    is_daily_root: bool,
    is_daily_boards: bool,
    is_daily_inner: bool,
    compact_touch: bool,
    vault_folders: &[String],
    active_item_drag: Option<&ItemDragState>,
    drop_target: &mut Option<String>,
    kb_sel: Option<(&str, bool)>,
    folder_geoms: &mut Vec<FolderRowGeom>,
    actions: &mut Vec<UiAction>,
) {
    let s = strings(lang);
    let indent = (depth as f32) * 14.0;
    let glass = crate::ui::empty_state::get_frame_bg_art(ui.ctx()).glass_ui;
    let folder_h = if compact_touch { 38.0 } else { 30.0 };
    let folder_drag_id = egui::Id::unique("krono_folder_drag");
    let active_drag = ui
        .ctx()
        .data(|d| d.get_temp::<FolderDragState>(folder_drag_id))
        .filter(|st| st.active);

    let w = ui.available_width().max(60.0);
    let sense = if is_daily_inner || compact_touch {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, folder_h), sense);
    folder_geoms.push(FolderRowGeom {
        parent_prefix: parent_prefix.to_string(),
        folder_path: folder_path.to_string(),
        is_pinned,
        is_daily_inner,
        is_open,
        rect,
    });
    if !is_daily_inner && resp.drag_started() {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let st = FolderDragState {
                parent_prefix: parent_prefix.to_string(),
                folder_path: folder_path.to_string(),
                label: display_folder_name.to_string(),
                is_daily_root,
                is_pinned,
                start_pos: pos,
                drop_target: None,
                active: false,
            };
            ui.ctx().data_mut(|d| d.insert_temp(folder_drag_id, st));
        }
    }
    let is_dragging_this = active_drag
        .as_ref()
        .is_some_and(|st| st.folder_path == folder_path);

    let open_t = anim_bool_eased(
        ui.ctx(),
        ui.make_persistent_id(("fld_open", folder_path)),
        is_open,
        0.12,
    );
    let hov = if is_dragging_this {
        0.0
    } else {
        anim_bool_eased(ui.ctx(), resp.id.with("hov"), resp.hovered(), 0.10)
    };
    if hov > 0.01 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(7),
            with_alpha(p.surface_hover(glass), hov),
        );
    }
    let chev_center = pos2(rect.left() + 8.0 + indent, rect.center().y);
    let angle = open_t * std::f32::consts::FRAC_PI_2;
    let (sin_a, cos_a) = angle.sin_cos();
    let rot_pt = |lx: f32, ly: f32| -> egui::Pos2 {
        pos2(
            chev_center.x + lx * cos_a - ly * sin_a,
            chev_center.y + lx * sin_a + ly * cos_a,
        )
    };
    let chev_col = if is_dragging_this {
        with_alpha(p.text_muted, 0.38)
    } else {
        lerp_color(p.text_secondary, p.text_primary, hov)
    };
    ui.painter().add(egui::Shape::line(
        vec![rot_pt(-1.8, -3.2), rot_pt(1.8, 0.0), rot_pt(-1.8, 3.2)],
        Stroke::new(1.4_f32, chev_col),
    ));
    let f_rect = Rect::from_center_size(
        pos2(rect.left() + 23.0 + indent, rect.center().y),
        vec2(14.0, 14.0),
    );
    let f_icon = if is_daily_root {
        Icon::CalendarDays
    } else if is_daily_boards {
        Icon::Board
    } else if open_t >= 0.45 {
        Icon::FolderOpen
    } else {
        Icon::Folder
    };
    draw_icon(
        ui.painter(),
        f_rect,
        f_icon,
        if is_daily_root || is_daily_boards {
            p.accent_text
        } else {
            p.text_secondary
        },
    );
    let txt_col = lerp_color(p.text_secondary, p.text_primary, hov);
    let g =
        ui.painter()
            .layout_no_wrap(display_folder_name.to_string(), font_medium(12.5), txt_col);
    ui.painter().galley(
        pos2(
            rect.left() + 35.0 + indent,
            rect.center().y - g.size().y * 0.5,
        ),
        g,
        txt_col,
    );
    if is_pinned {
        let pin_x = if !is_daily_inner {
            rect.right() - 26.0
        } else {
            rect.right() - 10.0
        };
        draw_icon(
            ui.painter(),
            Rect::from_center_size(pos2(pin_x, rect.center().y), vec2(11.0, 11.0)),
            Icon::Pin,
            p.accent_text,
        );
    }

    // Quick-create "+" button on the right edge (hover-revealed): opens a
    // small menu to create a note or a subfolder directly in this folder.
    if !is_daily_inner {
        let plus_menu_id = ui.make_persistent_id(("fld_plus_menu", folder_path));
        let toggle_id = ui.make_persistent_id(("fld_plus_toggle", folder_path));
        let plus_menu_open = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(plus_menu_id))
            .unwrap_or(false);
        let plus_rect =
            Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(18.0, 18.0));
        if plus_menu_open || hov > 0.5 {
            let plus_resp = ui.interact(
                plus_rect,
                ui.make_persistent_id(("fld_plus_btn", folder_path)),
                Sense::click(),
            );
            if plus_resp.hovered() || plus_menu_open {
                ui.painter()
                    .rect_filled(plus_rect, CornerRadius::same(5), p.surface_hover(glass));
            }
            draw_icon(
                ui.painter(),
                plus_rect.shrink(4.0),
                Icon::Plus,
                lerp_color(p.text_secondary, p.text_primary, hov),
            );
            if plus_resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                let now_open = !plus_menu_open;
                let frame_key = ui.input(|i| i.time);
                ui.ctx().data_mut(|d| {
                    d.insert_temp(plus_menu_id, now_open);
                    d.insert_temp(toggle_id, frame_key);
                });
            }
        }
        let menu_rect_id = ui.make_persistent_id(("fld_plus_menu_rect", folder_path));
        // Click anywhere closes the menu, EXCEPT:
        // - the frame that opened it via the "+" button (timestamp exempt);
        // - a click landing inside the menu surface itself. This close check
        //   runs BEFORE the menu is rendered in the same frame, so without
        //   this exemption a click on a menu item closed the menu first and
        //   the item's row was never interacted with — the click was
        //   silently lost. (The right-click menu, managed by egui itself,
        //   never had this race.)
        if ui.input(|i| i.pointer.any_click()) {
            let current_time = ui.input(|i| i.time);
            let toggle_frame = ui
                .ctx()
                .data(|d| d.get_temp::<f64>(toggle_id))
                .unwrap_or(f64::MAX);
            let click_pos = ui.input(|i| i.pointer.interact_pos());
            let menu_rect = ui.ctx().data(|d| d.get_temp::<Rect>(menu_rect_id));
            let inside_menu = click_pos.is_some_and(|pt| menu_rect.is_some_and(|r| r.contains(pt)));
            if (current_time - toggle_frame).abs() > 1e-6 && !inside_menu {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(plus_menu_id, false);
                    d.insert_temp(menu_rect_id, Rect::ZERO);
                });
            }
        }
        if ui
            .ctx()
            .data(|d| d.get_temp::<bool>(plus_menu_id))
            .unwrap_or(false)
        {
            // Fit the menu to its text content via the shared measurement
            // helper (same formula as the right-click menu).
            let menu_w = ctx_menu_width(
                ui,
                &[s.folder_ctx_new_note, s.folder_ctx_new_subfolder],
                false,
            );
            let area_resp =
                egui::Area::new(ui.make_persistent_id(("fld_plus_menu_area", folder_path)))
                    .order(egui::Order::Tooltip)
                    .movable(false)
                    .fixed_pos(pos2(
                        (plus_rect.right() - menu_w).max(rect.left()),
                        plus_rect.bottom() + 3.0,
                    ))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            // Cap the available width: without this the Area
                            // defaults to the full default_area_size width and
                            // the rows (which fill available_width) paint the
                            // whole sidebar regardless of set_min_width.
                            ui.set_max_width(menu_w);
                            ui.set_min_width(menu_w);
                            if context_menu_row(ui, p, Icon::Document, s.folder_ctx_new_note, false)
                                .clicked()
                            {
                                actions.push(
                                    VaultAction::CreateInFolder {
                                        folder: folder_path.to_string(),
                                        kind: CreateItemKind::Note,
                                    }
                                    .into(),
                                );
                                ui.ctx().data_mut(|d| d.insert_temp(plus_menu_id, false));
                                ui.close();
                            }
                            if context_menu_row(
                                ui,
                                p,
                                Icon::Folder,
                                s.folder_ctx_new_subfolder,
                                false,
                            )
                            .clicked()
                            {
                                emit_start_create_subfolder(
                                    actions,
                                    folder_path,
                                    ui.ctx(),
                                    Some(plus_menu_id),
                                );
                                ui.close();
                            }
                        });
                    });
            // Remember where the menu surface is so the close check above
            // can exempt clicks aimed at its rows.
            ui.ctx()
                .data_mut(|d| d.insert_temp(menu_rect_id, area_resp.response.rect));
        }
    }
    if !is_daily_inner {
        if let Some(drag) = active_item_drag {
            let src_parent = drag.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            if src_parent != folder_path {
                let hovered_drop = ui
                    .ctx()
                    .pointer_interact_pos()
                    .or_else(|| ui.ctx().pointer_hover_pos())
                    .is_some_and(|pos| rect.contains(pos));
                if hovered_drop {
                    *drop_target = Some(folder_path.to_string());
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(6),
                        with_alpha(p.accent, 0.16),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(6),
                        Stroke::new(1.5_f32, p.accent),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }
    if let Some((sel_k, moved)) = kb_sel {
        if sel_k == folder_path {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.5_f32, p.accent),
                egui::StrokeKind::Inside,
            );
            if moved {
                resp.scroll_to_me(Some(egui::Align::Center));
            }
        }
    }
    let resp = resp.on_hover_cursor(if is_dragging_this {
        CursorIcon::Grabbing
    } else {
        CursorIcon::PointingHand
    });
    // A click on the "+" quick-create area must not toggle the folder.
    let plus_area_clicked = ui.input(|i| {
        i.pointer.any_click()
            && i.pointer.latest_pos().is_some_and(|pos| {
                Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(20.0, 20.0))
                    .contains(pos)
            })
    });
    if resp.clicked() && !plus_area_clicked {
        actions.push(VaultAction::ToggleFolder(folder_path.to_string()).into());
    }
    if !is_daily_inner {
        let folder_ctx = folder_path.to_string();
        resp.context_menu(|ui| {
            let menu_w = ctx_menu_width(
                ui,
                &[
                    if is_pinned {
                        s.folder_ctx_unpin
                    } else {
                        s.folder_ctx_pin
                    },
                    s.folder_ctx_new_note,
                    s.folder_ctx_new_board,
                    s.folder_ctx_new_table,
                    s.folder_ctx_new_canvas,
                    s.folder_ctx_new_subfolder,
                    s.folder_ctx_move_to,
                    s.folder_ctx_delete,
                ],
                true,
            );
            ui.set_min_width(menu_w);
            ui.set_max_width(menu_w);
            let pin_lbl = if is_pinned {
                s.folder_ctx_unpin
            } else {
                s.folder_ctx_pin
            };
            let pin_ic = if is_pinned { Icon::PinOff } else { Icon::Pin };
            if context_menu_row(ui, p, pin_ic, pin_lbl, false).clicked() {
                actions.push(VaultAction::TogglePinFolder(folder_ctx.clone()).into());
                ui.close();
            }
            if !is_daily_root {
                ui.add_space(3.0);
                hairline_h(ui, p);
                ui.add_space(3.0);
                if context_menu_row(ui, p, Icon::Document, s.folder_ctx_new_note, false).clicked() {
                    actions.push(
                        VaultAction::CreateInFolder {
                            folder: folder_ctx.clone(),
                            kind: CreateItemKind::Note,
                        }
                        .into(),
                    );
                    ui.close();
                }
                if context_menu_row(ui, p, Icon::Board, s.folder_ctx_new_board, false).clicked() {
                    actions.push(
                        VaultAction::CreateInFolder {
                            folder: folder_ctx.clone(),
                            kind: CreateItemKind::Board,
                        }
                        .into(),
                    );
                    ui.close();
                }
                if context_menu_row(ui, p, Icon::Table, s.folder_ctx_new_table, false).clicked() {
                    actions.push(
                        VaultAction::CreateInFolder {
                            folder: folder_ctx.clone(),
                            kind: CreateItemKind::Table,
                        }
                        .into(),
                    );
                    ui.close();
                }
                if context_menu_row(ui, p, Icon::Canvas, s.folder_ctx_new_canvas, false).clicked() {
                    actions.push(
                        VaultAction::CreateInFolder {
                            folder: folder_ctx.clone(),
                            kind: CreateItemKind::Canvas,
                        }
                        .into(),
                    );
                    ui.close();
                }
                ui.add_space(3.0);
                hairline_h(ui, p);
                ui.add_space(3.0);
                if context_menu_row(ui, p, Icon::Folder, s.folder_ctx_new_subfolder, false)
                    .clicked()
                {
                    emit_start_create_subfolder(actions, &folder_ctx, ui.ctx(), None);
                    ui.close();
                }
                let can_move_to_root = is_folder_move_allowed(folder_path, "");
                let move_targets: Vec<&String> = vault_folders
                    .iter()
                    .filter(|dest| is_folder_move_allowed(folder_path, dest))
                    .collect();
                if can_move_to_root || !move_targets.is_empty() {
                    ui.menu_button(s.folder_ctx_move_to, |ui| {
                        let mut move_labels: Vec<&str> = vec![s.folder_ctx_move_to_root];
                        for dest in move_targets.iter() {
                            move_labels.push(dest.as_str());
                        }
                        let move_w = ctx_menu_width(ui, &move_labels, false);
                        ui.set_min_width(move_w);
                        ui.set_max_width(move_w);
                        if can_move_to_root
                            && context_menu_row(
                                ui,
                                p,
                                Icon::Folder,
                                s.folder_ctx_move_to_root,
                                false,
                            )
                            .clicked()
                        {
                            actions.push(
                                VaultAction::MoveFolderToFolder {
                                    src_folder: folder_ctx.clone(),
                                    dest_parent: String::new(),
                                }
                                .into(),
                            );
                            ui.close();
                        }
                        if can_move_to_root && !move_targets.is_empty() {
                            ui.add_space(3.0);
                            hairline_h(ui, p);
                            ui.add_space(3.0);
                        }
                        egui::ScrollArea::vertical()
                            .max_height(260.0)
                            .show(ui, |ui| {
                                for dest in &move_targets {
                                    if context_menu_row(ui, p, Icon::Folder, dest, false).clicked()
                                    {
                                        actions.push(
                                            VaultAction::MoveFolderToFolder {
                                                src_folder: folder_ctx.clone(),
                                                dest_parent: (*dest).clone(),
                                            }
                                            .into(),
                                        );
                                        ui.close();
                                    }
                                }
                            });
                    });
                }
                ui.add_space(3.0);
                hairline_h(ui, p);
                ui.add_space(3.0);
                if context_menu_row(ui, p, Icon::Trash, s.folder_ctx_delete, true).clicked() {
                    actions.push(VaultAction::DeleteFolder(folder_ctx).into());
                    ui.close();
                }
            }
        });
    }
    if depth > 0 {
        let guide_x = (rect.left() + 8.0 + ((depth - 1) as f32) * 14.0).round();
        ui.painter().line_segment(
            [pos2(guide_x, rect.top()), pos2(guide_x, rect.bottom())],
            Stroke::new(1.0_f32, p.border_hairline),
        );
    }
}
