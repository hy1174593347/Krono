// krono_desktop 的 keybindings 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from krono-desktop/src/keybindings.rs (mod tests)

use super::*;

fn press(physical_key: Option<egui::Key>, modifiers: egui::Modifiers) -> egui::InputState {
    let mut input = egui::InputState::default();
    input.events.push(egui::Event::Key {
        key: egui::Key::Q,
        physical_key,
        pressed: true,
        repeat: false,
        modifiers,
    });
    input
}

#[test]
fn russian_positions_override_logical_keys() {
    use KeyCode::*;
    for key in [D, S, K, Comma, Period, Semicolon, OpenBracket, CloseBracket] {
        let mut input = press(Some(key.to_egui()), egui::Modifiers::CTRL);
        let combo = KeyCombo::new(true, false, false, key);
        assert!(combo.matches_input(&input));
        assert!(!KeyCombo::new(true, false, false, Q).matches_input(&input));
        assert_eq!(capture_pressed_combo(&input), Some(combo));
        assert!(combo.consume_input(&mut input));
        assert!(!combo.matches_input(&input));
    }
    let mut input = press(Some(egui::Key::Plus), egui::Modifiers::CTRL);
    input.events.push(input.events[0].clone());
    assert!(KeyCombo::new(true, false, false, Equals).consume_input(&mut input));
    assert_eq!(input.events.len(), 1);
}

#[test]
fn altgr_and_active_preedit_preserve_input() {
    let combo = KeyCombo::new(true, false, true, KeyCode::Q);
    for text in ["@", "€", "ł"] {
        let mut input = press(None, egui::Modifiers::CTRL | egui::Modifiers::ALT);
        assert!(combo.matches_input(&input));
        input.events.push(egui::Event::Text(text.into()));
        assert!(!combo.matches_input(&input));
        assert!(!combo.consume_input(&mut input));
        assert_eq!(capture_pressed_combo(&input), None);
    }
    let combo = KeyCombo::new(true, false, false, KeyCode::Q);
    use egui::ImeEvent::*;
    for (ime, allowed) in [
        (
            Preedit {
                text: "に".into(),
                active_range_chars: None,
            },
            false,
        ),
        (
            Preedit {
                text: String::new(),
                active_range_chars: None,
            },
            true,
        ),
        (Commit("日".into()), true),
    ] {
        let mut input = press(None, egui::Modifiers::CTRL);
        input.events.push(egui::Event::Ime(ime));
        assert_eq!(combo.matches_input(&input), allowed);
        assert_eq!(capture_pressed_combo(&input), allowed.then_some(combo));
        assert_eq!(combo.consume_input(&mut input), allowed);
    }
}

#[test]
#[allow(deprecated)]
fn ime_composing_persists_across_frames_and_clears_after_commit_or_empty_preedit() {
    use egui::ImeEvent::*;
    let preedit = |text: &str| Preedit {
        text: text.into(),
        active_range_chars: None,
    };
    let enter = egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for end in [Commit("日".into()), preedit(""), Disabled] {
        let (active, prev) = update_ime_composing_state(false, &[egui::Event::Ime(preedit("に"))]);
        assert!(active && prev);
        let (active, prev) =
            update_ime_composing_state(prev, &[enter.clone(), egui::Event::Ime(end)]);
        assert!(active && !prev);
        assert_eq!(
            update_ime_composing_state(prev, std::slice::from_ref(&enter)),
            (false, false)
        );
    }
}

#[test]
fn ime_context_tracks_composition_once_per_pass() {
    let ctx = egui::Context::default();
    let preedit = egui::ImeEvent::Preedit {
        text: "に".into(),
        active_range_chars: None,
    };
    for (events, expected) in [
        (vec![egui::Event::Ime(preedit)], true),
        (vec![], true),
        (
            vec![egui::Event::Ime(egui::ImeEvent::Commit("日".into()))],
            true,
        ),
        (vec![], false),
    ] {
        ctx.begin_pass(egui::RawInput {
            events,
            ..Default::default()
        });
        for _ in 0..2 {
            assert_eq!(is_ime_composing_ctx(&ctx), expected);
        }
        ctx.end_pass().textures_delta.clear();
    }
}

#[test]
fn altgr_is_correlated_to_its_own_key_event_not_unrelated_text_in_same_frame() {
    let mods = egui::Modifiers::CTRL | egui::Modifiers::ALT;
    let mut input = press(Some(egui::Key::A), egui::Modifiers::NONE);
    input.events.push(egui::Event::Text("a".into()));
    input.events.extend(press(Some(egui::Key::S), mods).events);
    let save = KeyCombo::new(true, false, true, KeyCode::S);
    assert!(save.matches_input(&input));
    assert_eq!(capture_pressed_combo(&input), Some(save));
    for idx in [0, 1] {
        let mut input = press(None, mods);
        input.events.insert(idx, egui::Event::Text("@".into()));
        assert!(!KeyCombo::new(true, false, true, KeyCode::Q).matches_input(&input));
        assert_eq!(capture_pressed_combo(&input), None);
    }
}

#[test]
fn fixed_conflicts_cover_editor_clipboard_and_tabs() {
    let mut cfg = KeybindingsConfig::default();
    for &fixed in FixedShortcut::ALL {
        cfg.set(ShortcutAction::NewItem, fixed.combo());
        assert_eq!(
            find_fixed_conflicts(&cfg)[&ShortcutAction::NewItem],
            vec![fixed]
        );
    }
}

#[test]
fn default_keybindings_have_zero_conflicts() {
    let cfg = KeybindingsConfig::default();
    let conflicts = find_conflicts(&cfg);
    assert!(
        conflicts.is_empty(),
        "expected 0 conflicts, got: {conflicts:?}"
    );
}

#[test]
fn find_conflicts_detects_two_and_three_way_collisions() {
    let mut cfg = KeybindingsConfig::default();
    let combo = KeyCombo::new(true, false, false, KeyCode::K);
    cfg.set(ShortcutAction::CloseTab, combo);
    let two = find_conflicts(&cfg);
    assert_eq!(two.len(), 2);
    assert_eq!(
        two[&ShortcutAction::CommandPalette],
        vec![ShortcutAction::CloseTab]
    );
    assert_eq!(
        two[&ShortcutAction::CloseTab],
        vec![ShortcutAction::CommandPalette]
    );

    cfg.set(ShortcutAction::NewItem, combo);
    let three = find_conflicts(&cfg);
    assert_eq!(three.len(), 3);
    assert_eq!(three[&ShortcutAction::NewItem].len(), 2);
}

#[test]
fn key_combo_formats_and_roundtrips_json() {
    let c1 = KeyCombo::new(true, true, false, KeyCode::E);
    if cfg!(target_os = "macos") {
        assert_eq!(c1.format_display(), "⌘+Shift+E");
    } else {
        assert_eq!(c1.format_display(), "Ctrl+Shift+E");
    }
    let c2 = KeyCombo::new(false, false, true, KeyCode::Num1);
    if cfg!(target_os = "macos") {
        assert_eq!(c2.format_display(), "⌥+1");
    } else {
        assert_eq!(c2.format_display(), "Alt+1");
    }
    assert_eq!(
        KeyCombo::new(false, false, false, KeyCode::F11).format_display(),
        "F11"
    );

    let mut cfg = KeybindingsConfig::default();
    cfg.set(ShortcutAction::CloseTab, c1);
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: KeybindingsConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, cfg);
    assert_eq!(decoded.combo_for(ShortcutAction::CloseTab), c1);
}

#[test]
fn capture_pressed_combo_ignores_bare_shift_letter() {
    let mut shift_a = egui::InputState::default();
    shift_a.events = vec![egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::SHIFT,
    }];
    shift_a.modifiers = egui::Modifiers::SHIFT;
    assert_eq!(capture_pressed_combo(&shift_a), None);

    let mut ctrl_shift_a = egui::InputState::default();
    ctrl_shift_a.events = vec![egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    }];
    ctrl_shift_a.modifiers = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
    assert_eq!(
        capture_pressed_combo(&ctrl_shift_a),
        Some(KeyCombo::new(true, true, false, KeyCode::A))
    );
}
