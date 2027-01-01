// Auto-moved from mindmap/desktop/src/drag_shortcut_hooks.rs (mod tests)

use super::*;
use serde_json::json;

#[test]
fn sheet_drag_target_forward_backward_and_clamp() {
    // 向后拖：落点 2 格换算成取走后的插入下标 1
    assert_eq!(sheet_move_drag_target(0, 2, 3), Some(1));
    // 向前拖：落点 0 即插入 0
    assert_eq!(sheet_move_drag_target(2, 0, 3), Some(0));
    // 落在最后一个标签之后：移到末位
    assert_eq!(sheet_move_drag_target(0, 3, 3), Some(2));
    // 越界钳制到末位
    assert_eq!(sheet_move_drag_target(0, 99, 3), Some(2));
    // 无效源返回 None
    assert_eq!(sheet_move_drag_target(5, 0, 3), None);
    assert_eq!(sheet_move_drag_target(0, 0, 0), None);
    // 原位不产生命令
    assert_eq!(sheet_move_drag_args(1, 1, 3), None);
    assert_eq!(
        sheet_move_drag_args(2, 0, 3),
        Some(json!({ "sheet": 2, "index": 0 }))
    );
}

#[test]
fn shortcut_text_parses_modifiers_and_keys() {
    let (mods, key) = parse_shortcut_text("Cmd+Shift+Z").unwrap();
    assert!(mods.command && mods.shift && key == Key::Z);
    let (mods, key) = parse_shortcut_text("Ctrl+Alt+F5").unwrap();
    assert!(mods.ctrl && mods.alt && key == Key::F5);
    let (_, key) = parse_shortcut_text("Shift+Enter").unwrap();
    assert_eq!(key, Key::Enter);
    let (mods, key) = parse_shortcut_text("cmd+-").unwrap();
    assert!(mods.command && key == Key::Minus);
    assert!(parse_shortcut_text("Bogus+X").is_none());
    assert!(parse_shortcut_text("Cmd+").is_none());
    assert!(parse_shortcut_text("Cmd+NotAKey").is_none());
}

#[test]
fn custom_bindings_read_prefs_and_skip_broken_entries() {
    let prefs = json!({
        "bindings": {
            "edit.undo": "Cmd+Shift+Z",
            "topic.addChild": "Cmd+T",
            "broken": "Nonsense+",
            "empty": ""
        }
    });
    let (bindings, dropped) = custom_shortcut_bindings(Some(&prefs));
    assert_eq!(bindings.len(), 2);
    assert_eq!(dropped, 2);
    // 修饰键多的排前面
    assert_eq!(bindings[0].command, "edit.undo");
    assert!(bindings[0].modifiers.shift);
    // 顶层平铺格式也接受
    let flat = json!({ "edit.redo": "Cmd+Y" });
    let (flat_bindings, _) = custom_shortcut_bindings(Some(&flat));
    assert_eq!(flat_bindings.len(), 1);
    assert_eq!(flat_bindings[0].command, "edit.redo");
    let (symbols, _) = custom_shortcut_bindings(Some(&serde_json::json!({"file.save": "⇧⌘K"})));
    assert_eq!(symbols.len(), 1);
    assert!(symbols[0].modifiers.command && symbols[0].modifiers.shift);
    assert_eq!(symbols[0].key, Key::K);
    let (none, dropped) = custom_shortcut_bindings(None);
    assert!(none.is_empty() && dropped == 0);
}
