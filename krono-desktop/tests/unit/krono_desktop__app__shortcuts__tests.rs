// krono_desktop 的 app 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from krono-desktop/src/app/shortcuts.rs (mod tests)

use super::*;
use ShortcutAction::*;

fn input(combo: KeyCombo) -> egui::InputState {
    let mut i = egui::InputState::default();
    i.events.push(egui::Event::Key {
        key: egui::Key::Q,
        physical_key: Some(combo.key.to_egui()),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: combo.ctrl,
            shift: combo.shift,
            alt: combo.alt,
            ..Default::default()
        },
    });
    i
}

#[test]
fn modal_palette_and_composition_priority() {
    let kb = KeybindingsConfig::default();
    let mut sc = ShortcutContext {
        palette_open: true,
        blocking_modal_open: true,
        ..Default::default()
    };
    for &action in ShortcutAction::ALL {
        assert_eq!(
            resolve_global_shortcut(&kb, &input(kb.combo_for(action)), &sc),
            None
        );
    }
    sc.blocking_modal_open = false;
    for action in [NewItem, SaveDocument, DailyNote, CommandPalette] {
        assert_eq!(
            resolve_global_shortcut(&kb, &input(kb.combo_for(action)), &sc),
            (action == CommandPalette).then_some(action)
        );
    }
    let mut i = input(kb.combo_for(CommandPalette));
    i.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
        text: "に".into(),
        active_range_chars: None,
    }));
    let ctx = egui::Context::default();
    ctx.input_mut(|state| state.events = i.events.clone());
    assert!(keybindings::is_ime_composing_ctx(&ctx));
    i.events.pop();
    i.events
        .push(egui::Event::Ime(egui::ImeEvent::Commit("日".into())));
    assert_eq!(resolve_global_shortcut(&kb, &i, &sc), Some(CommandPalette));
}

#[test]
fn blocking_modal_covers_canvas_modals_and_right_collection_editor() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.view_mode = ViewMode::Canvas;
        for modal in 0..3 {
            app.active_canvas.file_picker_open = modal == 0;
            app.active_canvas.convert_card_modal = (modal == 1).then(Default::default);
            if modal == 2 {
                let c = crate::ui::collection_view::CollectionEditorState {
                    editing_record_id: Some("row".into()),
                    ..Default::default()
                };
                app.split.right = Some(crate::app::split::SplitContent::Collection(Box::new(c)));
            }
            ctx.input_mut(|i| {
                i.events = input(app.config.keybindings.combo_for(CommandPalette)).events
            });
            app.handle_shortcuts(ctx);
            assert!(!app.cmd_palette.open);
        }
    });
}

#[test]
fn ctrl_tab_overlay_cycles_on_repeated_ctrl_tab_and_ctrl_shift_tab() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.open_note("b.md");
        app.open_note("right.md");
        app.ctrl_tab_press(ctx, 1);
        let start = app.nav.ctrl_tab.as_ref().unwrap().selected;
        for shift in [false, true] {
            ctx.input_mut(|i| {
                i.modifiers = egui::Modifiers {
                    ctrl: true,
                    shift,
                    ..Default::default()
                };
                i.events = vec![egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: i.modifiers,
                }];
            });
            app.handle_shortcuts(ctx);
            let st = app.nav.ctrl_tab.as_ref().unwrap();
            assert_eq!(
                st.selected,
                if shift {
                    start
                } else {
                    (start + 1) % st.entries.len()
                }
            );
            assert!(ctx.input(|i| i.events.is_empty()));
        }
    });
}

#[test]
fn mode_shortcut_routes_to_active_right_split_note_not_main() {
    crate::app::actions::with_action_app(|app, ctx| {
        app.open_in_split(crate::ui::NavTarget::Note("right.md".into()));
        app.split.active_pane = crate::app::split::SplitPane::Right;
        let main = app.editor_mode;
        use crate::ui::EditorMode;
        for (action, mode) in [
            (ModeRead, EditorMode::Read),
            (ModeEdit, EditorMode::Edit),
            (ModeSplit, EditorMode::Split),
        ] {
            ctx.input_mut(|i| i.events = input(app.config.keybindings.combo_for(action)).events);
            app.handle_shortcuts(ctx);
            assert!(
                matches!(&app.split.right, Some(crate::app::split::SplitContent::Note(n)) if n.editor_mode==mode)
            );
            assert!(app.editor_mode == main);
        }
    });
}

#[test]
fn canvas_and_editor_reserve_combos_by_context() {
    let mut kb = KeybindingsConfig::default();
    let mut sc = ShortcutContext {
        canvas_shortcuts_active: true,
        canvas_has_selection: true,
        ..Default::default()
    };
    assert_eq!(
        resolve_global_shortcut(&kb, &input(kb.combo_for(DailyNote)), &sc),
        None
    );
    sc.canvas_has_selection = false;
    assert_eq!(
        resolve_global_shortcut(&kb, &input(kb.combo_for(DailyNote)), &sc),
        Some(DailyNote)
    );
    sc.canvas_has_selection = true;
    kb.set(DailyNote, KeyCombo::new(true, true, false, KeyCode::D));
    assert_eq!(
        resolve_global_shortcut(&kb, &input(kb.combo_for(DailyNote)), &sc),
        Some(DailyNote)
    );
    let sc = ShortcutContext {
        editor_text_focused: true,
        wants_text: true,
        has_editable_note_open: true,
        ..Default::default()
    };
    kb.set(NewItem, KeyCombo::new(true, false, false, KeyCode::B));
    assert_eq!(
        resolve_global_shortcut(&kb, &input(kb.combo_for(NewItem)), &sc),
        None
    );
}

#[test]
fn active_note_and_global_conflicts() {
    let mut kb = KeybindingsConfig::default();
    let i = input(kb.combo_for(FindInNote));
    for (main, right, note, eligible) in [
        (true, false, false, true),
        (false, true, true, true),
        (true, true, false, false),
        (false, false, true, false),
    ] {
        let sc = ShortcutContext {
            has_editable_note_open: note_eligible(main, right, note),
            ..Default::default()
        };
        assert_eq!(
            resolve_global_shortcut(&kb, &i, &sc),
            eligible.then_some(FindInNote)
        );
    }
    kb.set(SaveDocument, kb.combo_for(FindInNote));
    kb.set(NewItem, kb.combo_for(FindInNote));
    let sc = ShortcutContext {
        has_editable_note_open: true,
        ..Default::default()
    };
    assert_eq!(resolve_global_shortcut(&kb, &i, &sc), Some(SaveDocument));
    kb.set(CommandPalette, kb.combo_for(FindInNote));
    assert_eq!(resolve_global_shortcut(&kb, &i, &sc), Some(CommandPalette));
}
