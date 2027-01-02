// mm_session 的 commands__prefs_ext 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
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
