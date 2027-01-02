// krono_desktop 的 ui__storyboard__script_md 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/storyboard/script_md.rs (mod tests)

use super::*;
#[test]
fn transient_shot_edits_preserve_original_metadata() {
    let mut state = StoryboardEditorState {
        doc: krono_core::storyboard::StoryboardDoc::new("Title", false),
        ..Default::default()
    };
    state.doc.scenes[0].shots[0].image_path = Some("frame.png".into());
    state.sync_md_draft_from_doc();
    let original = state.doc.clone();
    let md = state.md_draft.clone();
    for tag in [
        "**[A-roll]*",
        "**[A-roll]",
        "**[A-roll",
        "[A-roll]**",
        "ordinary prose",
    ] {
        state.md_draft = md.replace("**[A-roll]**", tag);
        assert!(!apply_draft(&mut state));
        assert!(state.md_draft_dirty);
        assert_eq!(state.doc, original);
    }
    // Deleting the shot line cleanly removes the shot; retyping it still restores metadata from md_base_doc.
    state.md_draft = md
        .lines()
        .filter(|l| !l.contains("sh_"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(apply_draft(&mut state));
    assert!(state.doc.scenes[0].shots.is_empty());
    state.md_draft = md;
    assert!(apply_draft(&mut state));
    assert!(!state.md_draft_dirty);
    assert_eq!(state.doc, original);
}
