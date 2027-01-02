// krono_desktop 的 ui__components 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/components.rs (mod tests)

use super::*;

#[test]
fn external_conflict_banner_fits_narrow_and_wide_viewports() {
    let ctx = egui::Context::default();
    crate::ui::theme::setup_fonts(&ctx);
    let p = ThemePalette::for_preset(
        crate::config::ThemePreset::Graphite,
        crate::config::AccentPreset::SteelBlue,
    );
    for width in [240.0, 360.0, 720.0] {
        for lang in [Lang::Ru, Lang::En] {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(raw, |ui| {
                let available = ui.available_width();
                let banner = ui.scope(|ui| {
                    render_external_conflict_banner(ui, &p, lang, Some(&"W".repeat(300)))
                });
                assert!(banner.response.rect.width() <= available + 0.1);
            });
            output.textures_delta.clear();
            let s = strings(lang);
            for label in [
                s.ext_conflict_reload,
                s.ext_conflict_keep,
                s.ext_conflict_copy,
            ] {
                assert!(
                    output.shapes.iter().any(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == label =>
                            text.pos.x >= 0.0 && text.pos.x + text.galley.size().x <= width,
                        _ => false,
                    }),
                    "{label} at {width}"
                );
            }
        }
    }
}

struct Draft {
    session: Option<TitleDraftSession>,
    title: String,
}
impl Draft {
    fn focus() -> Self {
        let mut draft = Self {
            title: "Original".into(),
            session: None,
        };
        draft.step(TitleEvents {
            gained: true,
            ..Default::default()
        });
        draft
    }
    fn step(&mut self, mut events: TitleEvents) -> TitleInputOutcome {
        events.focused = !events.lost;
        let mut buf = self
            .session
            .as_ref()
            .map_or_else(|| self.title.clone(), |s| s.draft_title.clone());
        if events.changed {
            buf.push('!');
        }
        resolve_title_input_transition(&mut self.session, "a", &mut self.title, &buf, events)
    }
    fn edited() -> Self {
        let mut draft = Self::focus();
        let out = draft.step(TitleEvents {
            changed: true,
            ..Default::default()
        });
        assert!(!out.changed && !out.committed);
        draft
    }
}

#[test]
fn title_draft_does_not_mutate_committed_title_before_commit_and_escape_preserves_original() {
    let mut draft = Draft {
        session: None,
        title: "Initial".into(),
    };
    let out = draft.step(TitleEvents {
        gained: true,
        changed: true,
        ..Default::default()
    });
    assert_eq!(draft.title, "Initial");
    assert!(!out.committed && !out.changed);
    let out = draft.step(TitleEvents {
        lost: true,
        escape: true,
        ..Default::default()
    });
    assert!(out.reverted && !out.committed && !out.changed);
    assert_eq!(draft.title, "Initial");
    assert!(draft.session.is_none());
}

#[test]
fn title_input_lost_focus_during_ime_composition_does_not_commit() {
    let mut draft = Draft::edited();
    let out = draft.step(TitleEvents {
        lost: true,
        composing: true,
        enter: true,
        ..Default::default()
    });
    assert_eq!(out, TitleInputOutcome::default());
    assert_eq!(draft.title, "Original");
    assert!(draft.session.is_none());
}

#[test]
fn title_input_untouched_blur_does_not_commit() {
    let mut draft = Draft::focus();
    let out = draft.step(TitleEvents {
        lost: true,
        ..Default::default()
    });
    assert!(!out.committed && draft.session.is_none());
}

#[test]
fn title_input_edit_then_enter_commits_and_focuses_body() {
    let out = Draft::edited().step(TitleEvents {
        enter: true,
        ..Default::default()
    });
    assert!(out.committed && out.move_focus_to_body);
}

#[test]
fn title_input_untouched_enter_moves_focus_to_body_without_commit() {
    let out = Draft::focus().step(TitleEvents {
        enter: true,
        ..Default::default()
    });
    assert!(!out.committed && out.move_focus_to_body);
}

#[test]
fn title_input_edit_then_tab_or_blur_commits() {
    let mut draft = Draft::edited();
    let out = draft.step(TitleEvents {
        lost: true,
        ..Default::default()
    });
    assert!(out.changed && out.committed && draft.session.is_none());
    assert_eq!(draft.title, "Original!");
    let mut draft = Draft::edited();
    draft.session.as_mut().unwrap().draft_title.pop();
    let out = draft.step(TitleEvents {
        lost: true,
        ..Default::default()
    });
    assert!(!out.committed);
}

#[test]
fn title_input_edit_then_escape_reverts_and_does_not_commit() {
    let mut draft = Draft::edited();
    let out = draft.step(TitleEvents {
        escape: true,
        ..Default::default()
    });
    assert!(out.reverted && !out.changed && !out.committed);
    assert_eq!(draft.title, "Original");
}

#[test]
fn title_input_ignores_enter_and_escape_during_ime_preedit() {
    let mut draft = Draft::edited();
    for enter in [true, false] {
        let out = draft.step(TitleEvents {
            enter,
            escape: !enter,
            composing: true,
            ..Default::default()
        });
        assert_eq!(out, TitleInputOutcome::default());
        assert!(draft.session.is_some());
    }
}

#[test]
fn title_input_doc_switch_resets_stale_draft_session() {
    let mut draft = Draft::edited();
    let mut other = String::from("Other");
    resolve_title_input_transition(
        &mut draft.session,
        "b",
        &mut other,
        "Other",
        TitleEvents {
            focused: true,
            escape: true,
            ..Default::default()
        },
    );
    assert_eq!(other, "Other");
    assert!(draft.session.is_none());
}

#[test]
fn enqueue_deduplicates_and_moves_toast_to_the_end() {
    let mut toasts = Vec::new();
    enqueue_toast(&mut toasts, Toast::new("Sync failed", ToastKind::Error));
    enqueue_toast(&mut toasts, Toast::new("Other", ToastKind::Info));
    let repeat = Toast::new("  Sync\nfailed  ", ToastKind::Error).with_details("Retry later");
    let refreshed_at = repeat.created_at;
    enqueue_toast(&mut toasts, repeat);
    assert_eq!(toasts.len(), 2);
    assert_eq!(toasts[0].message, "Other");
    assert_eq!(toasts[1].message, "Sync failed");
    assert_eq!(toasts[1].count, 2);
    assert_eq!(toasts[1].created_at, refreshed_at);
    assert_eq!(toasts[1].details.as_deref(), Some("Retry later"));
}

#[test]
fn enqueue_updates_keyed_toast_and_keeps_previous_details() {
    let mut toasts = Vec::new();
    for toast in [
        Toast::new("First", ToastKind::Error).with_details("Details"),
        Toast::new("Second", ToastKind::Error),
        Toast::new("Other kind", ToastKind::Info),
    ] {
        enqueue_toast(&mut toasts, toast.with_dedup_key("sync"));
    }
    assert_eq!(toasts.len(), 2);
    assert_eq!(toasts[0].message, "Second");
    assert_eq!(toasts[0].details.as_deref(), Some("Details"));
    assert_eq!(toasts[0].count, 2);
}

#[test]
fn enqueue_caps_stack_and_evicts_non_errors_first() {
    let mut toasts = Vec::new();
    for (message, kind) in [
        ("error", ToastKind::Error),
        ("old info", ToastKind::Info),
        ("success", ToastKind::Success),
        ("new info", ToastKind::Info),
    ] {
        enqueue_toast(&mut toasts, Toast::new(message, kind));
    }
    assert_eq!(toasts.len(), MAX_VISIBLE_TOASTS);
    assert_eq!(toasts[0].message, "error");
    assert_eq!(toasts[1].message, "success");
    assert_eq!(toasts[2].message, "new info");
}

#[test]
fn enqueue_truncates_at_a_unicode_boundary_and_preserves_details() {
    let message = format!("  {}\noriginal  ", "я".repeat(250));
    let mut toasts = Vec::new();
    enqueue_toast(&mut toasts, Toast::new(&message, ToastKind::Error));
    let toast = &toasts[0];
    assert_eq!(toast.message.chars().count(), 240);
    assert_eq!(toast.message, format!("{}…", "я".repeat(239)));
    assert_eq!(toast.details.as_deref(), Some(message.as_str()));
}

#[test]
fn toast_widths_bound_long_unbroken_messages() {
    let ctx = egui::Context::default();
    ctx.begin_pass(egui::RawInput::default());
    for viewport_w in [360.0, 1920.0] {
        let (outer_w, text_w) = compute_toast_widths(viewport_w);
        assert!(text_w < outer_w && outer_w <= viewport_w - 32.0);
        let galley = ctx.fonts_mut(|fonts| {
            fonts.layout(
                "W".repeat(240),
                egui::FontId::proportional(12.5),
                Color32::WHITE,
                text_w,
            )
        });
        assert!(galley.rows.len() > 1);
        assert!(galley.size().x <= text_w);
    }
    ctx.end_pass().textures_delta.clear();
}

#[test]
fn rendered_toast_fits_width_with_details_and_close_button() {
    let ctx = egui::Context::default();
    crate::ui::theme::setup_fonts(&ctx);
    let palette = ThemePalette::for_preset(
        crate::config::ThemePreset::Graphite,
        crate::config::AccentPreset::SteelBlue,
    );
    crate::ui::theme::apply_palette(&ctx, &palette);
    for viewport_w in [360.0, 1920.0] {
        let (outer_w, text_w) = compute_toast_widths(viewport_w);
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(viewport_w, 600.0))),
            ..Default::default()
        };
        let mut toast =
            Toast::new("W".repeat(240), ToastKind::Error).with_details("W".repeat(1000));
        toast.expanded = true;
        toast.count = 2;
        let mut rendered_width = 0.0;
        let mut output = ctx.run_ui(raw, |ui| {
            rendered_width = ui
                .scope(|ui| {
                    ui.set_max_width(outer_w);
                    render_toast(
                        ui,
                        &palette,
                        Lang::En,
                        &mut toast,
                        outer_w - TOAST_FRAME_WIDTH,
                        text_w,
                    );
                })
                .response
                .rect
                .width();
        });
        output.textures_delta.clear();
        assert!(
            rendered_width > 0.0 && rendered_width <= outer_w,
            "{rendered_width} exceeds {outer_w}"
        );
    }
}

#[test]
fn tag_autocomplete_filters_orders_and_offers_create() {
    let existing = vec![
        "backend".to_string(),
        "База".to_string(),
        "баг".to_string(),
        "архив".to_string(),
        "ui-ux".to_string(),
    ];
    let already = vec!["База".to_string()];

    let (m, create) = filter_tag_suggestions("  #БА ", &existing, &already);
    assert_eq!(m, vec!["баг"]);
    assert_eq!(create, Some("ба".to_string()));

    let (m2, create2) = filter_tag_suggestions("баг", &existing, &already);
    assert_eq!(m2, vec!["баг"]);
    assert_eq!(create2, None);

    let (m3, create3) = filter_tag_suggestions("  Новый   Тег ", &existing, &already);
    assert!(m3.is_empty());
    assert_eq!(create3, Some("новый тег".to_string()));
}

#[test]
fn modal_open_focus_triggers_on_first_and_reopened_frames() {
    assert!(should_focus_on_frame(None, 0));
    assert!(should_focus_on_frame(None, 10));
    assert!(!should_focus_on_frame(Some(5), 6));
    assert!(!should_focus_on_frame(Some(5), 5));
    assert!(should_focus_on_frame(Some(5), 7));
    assert!(should_focus_on_frame(Some(5), 42));
}
