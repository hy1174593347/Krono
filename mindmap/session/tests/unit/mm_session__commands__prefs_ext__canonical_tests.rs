// Auto-moved from mindmap/session/src/commands/prefs_ext.rs (mod canonical_tests)

use super::canonical_shortcut;

#[test]
fn canonical_normalizes_symbol_and_text_modifiers() {
    assert_eq!(canonical_shortcut("⇧⌘Z").as_deref(), Some("cmd+shift+z"));
    assert_eq!(
        canonical_shortcut("Cmd+Shift+Z").as_deref(),
        Some("cmd+shift+z")
    );
    assert_eq!(canonical_shortcut("⌘Z").as_deref(), Some("cmd+z"));
}
