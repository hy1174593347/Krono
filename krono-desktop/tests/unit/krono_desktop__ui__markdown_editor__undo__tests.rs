// krono_desktop 的 ui__markdown_editor__undo 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/markdown_editor/undo.rs (mod tests)

use super::*;

#[test]
fn typing_burst_coalesces_without_cloning_per_keystroke() {
    let mut history = EditorUndoHistory::default();
    let start = Instant::now();
    let mut body = String::new();
    for (idx, ch) in ["a", "б", "😀", "c", "д", "🚀", "e", "ж", "f", "я"]
        .iter()
        .enumerate()
    {
        let next = format!("{body}{ch}");
        history.record_typing(
            &body,
            &next,
            idx,
            idx + 1,
            start + Duration::from_millis(idx as u64 * 5),
        );
        body = next;
    }
    assert_eq!(history.undo.len(), 1);
    let (restored, cursor) = history.undo(&body, body.chars().count()).unwrap();
    assert_eq!(restored, "");
    assert_eq!(cursor, 0);
    let (redone, _) = history.redo(&restored, cursor).unwrap();
    assert_eq!(redone, body);
}

#[test]
fn byte_budget_evicts_old_entries_and_keeps_latest_step() {
    let mut history = EditorUndoHistory::default();
    for idx in 0..3 {
        history.checkpoint(&"x".repeat(4 * 1024 * 1024 + idx), idx);
    }
    assert!(!history.undo.is_empty());
    assert_eq!(history.undo.last().unwrap().0.len(), 4 * 1024 * 1024 + 2);
    assert!(history.undo.len() <= 1);
}

#[test]
fn sync_external_resets_history_even_on_same_length_document() {
    let mut history = EditorUndoHistory::default();
    history.sync_external("abcd", 4);
    history.checkpoint("abcd", 4);
    history.sync_after_mutation("abcde", 5);
    history.sync_external("wxyz", 4);
    assert!(history.undo.is_empty());
    assert!(history.redo.is_empty());
}

#[test]
fn switching_between_two_notes_with_identical_text_resets_undo_history() {
    let mut history = EditorUndoHistory::default();
    history.sync_external_for_doc("vault::a.md", "hello", 5);
    history.checkpoint("hello", 5);
    history.sync_after_mutation("same", 4);
    assert!(!history.undo.is_empty());

    history.sync_external_for_doc("vault::b.md", "same", 4);
    assert!(
        history.undo("same", 4).is_none(),
        "switching to a different note with identical text must not leak Note A's undo stack"
    );
}

#[test]
fn byte_budget_preserves_latest_undo_and_latest_redo_for_large_doc() {
    let mut history = EditorUndoHistory::default();
    let big_a = "a".repeat(5 * 1024 * 1024);
    let big_b = "b".repeat(5 * 1024 * 1024);
    history.checkpoint(&big_a, 1);
    history.sync_after_mutation(&big_b, 2);
    let (restored, _) = history.undo(&big_b, 2).expect("undo available");
    assert_eq!(restored.len(), big_a.len());
    assert_eq!(history.redo.len(), 1, "latest redo must survive byte trim");
    let (redone, _) = history.redo(&restored, 1).expect("redo available");
    assert_eq!(redone.len(), big_b.len());
}
