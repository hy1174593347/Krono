// krono_desktop 的 ui__storyboard__mod 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/storyboard/mod.rs (mod tests)

use super::*;
use egui::{Context, Event, Id, RawInput};
use krono_core::storyboard::{StoryboardDoc, StoryboardTemplate};
use StoryboardViewMode::*;
fn context() -> Context {
    let ctx = Context::default();
    crate::ui::theme::setup_fonts(&ctx);
    ctx
}
fn editor(mode: StoryboardViewMode) -> StoryboardEditorState {
    let mut state = StoryboardEditorState {
        mode,
        path: Some("test.storyboard.json".into()),
        doc: StoryboardDoc::from_template("Test", StoryboardTemplate::YouTubeEssay, false),
        ..Default::default()
    };
    state.sync_md_draft_from_doc();
    state
}
fn frame(
    ctx: &Context,
    state: &mut StoryboardEditorState,
    lang: Lang,
    width: f32,
    events: Vec<Event>,
) -> bool {
    let mut marked = false;
    let raw = RawInput {
        events,
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 900.))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| {
        let actions = render_storyboard_view(
            ui,
            &ThemePalette::graphite(),
            lang,
            state,
            &[],
            Path::new("."),
            &mut ImageTextureCache::default(),
        );
        marked |= actions.iter().any(|a| {
            matches!(
                a,
                UiAction::Storyboard(StoryboardAction::MarkStoryboardDirty)
            )
        });
        assert!(ui.min_rect().is_finite());
        assert!(
            ui.min_rect().width() <= width + 1.,
            "{:?} {:?} {} vs {width}: {:?}",
            state.path,
            state.mode,
            state.brief_open,
            ui.min_rect()
        );
    });
    out.textures_delta.clear();
    marked
}
#[test]
fn strip_scales_and_clamps() {
    use strip::compute_strip_card_width as width;
    assert_eq!(width(0, 1.), 140.);
    assert_eq!(width(40, 1.), 180.);
    assert_eq!(width(80, 1.), 360.);
    assert_eq!(width(40, 2.), 360.);
    assert_eq!(width(40, f32::MAX), 360.);
    assert_eq!(width(80, f32::MIN), 180.);
    assert_eq!(width(u32::MAX, 2.), 480.);
}
#[test]
fn library_and_modes_render_in_both_languages() {
    let ctx = context();
    for lang in [Lang::Ru, Lang::En] {
        for width in [540., 1280.] {
            frame(
                &ctx,
                &mut StoryboardEditorState::default(),
                lang,
                width,
                vec![],
            );
            for mode in [Board, Strip, ShotList, ScriptMd, Prompter] {
                let mut state = editor(mode);
                state.doc.linked_md_path = Some("notes/script.md".into());
                state.doc.scenes[0].speech = "[[Test]]".into();
                for open in [false, true] {
                    state.brief_open = open;
                    assert!(!frame(&ctx, &mut state, lang, width, vec![]));
                }
            }
        }
    }
}
#[test]
fn live_script_and_shot_checkbox_edit_document() {
    let ctx = context();
    let mut state = editor(ScriptMd);
    state.md_draft.clear();
    frame(&ctx, &mut state, Lang::En, 1200., vec![]);
    let id = Id::unique(("sb_script_editor", &state.path, state.md_sync_rev));
    ctx.memory_mut(|m| m.request_focus(id));
    assert!(frame(
        &ctx,
        &mut state,
        Lang::En,
        1200.,
        vec![Event::Paste(
            "# Test\n\n## Opening\n\n- [ ] **[B-roll]** Detail\n\nHello world".into()
        )]
    ));
    assert!(state.dirty);
    assert_eq!(state.doc.scenes[0].title, "Opening");
    assert!(!state.md_draft_dirty);
    state.mode = ShotList;
    state.dirty = false;
    frame(&ctx, &mut state, Lang::En, 1200., vec![]);
    let pos = ctx
        .data(|d| d.get_temp::<Rect>(Id::unique("test_first_shot")))
        .unwrap()
        .center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        &ctx,
        &mut state,
        Lang::En,
        1200.,
        vec![Event::PointerMoved(pos), button(true)],
    );
    assert!(frame(
        &ctx,
        &mut state,
        Lang::En,
        1200.,
        vec![button(false)]
    ));
    assert!(state.dirty && state.doc.scenes[0].shots[0].done);
}
#[test]
fn prompter_stops_at_end() {
    let ctx = context();
    let mut state = editor(Prompter);
    state.doc.scenes.truncate(1);
    state.prompter_playing = true;
    state.prompter_scroll_y = 300.;
    frame(&ctx, &mut state, Lang::En, 1200., vec![]);
    assert!(!state.prompter_playing);
    assert!(state.prompter_last_tick.is_none());
    assert_eq!(state.prompter_scroll_y, 0.);
}
