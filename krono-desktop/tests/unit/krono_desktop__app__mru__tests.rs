// krono_desktop 的 app__mru 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/mru.rs (mod tests)

use super::*;

fn note(p: &str) -> NavTarget {
    NavTarget::Note(p.to_string())
}

#[test]
fn touch_moves_entry_to_front_once() {
    let mut mru = TabMru::default();
    mru.touch(&note("a.md"));
    mru.touch(&note("b.md"));
    mru.touch(&note("a.md"));
    assert_eq!(mru.stack, vec![note("a.md"), note("b.md")]);
}

#[test]
fn touch_ignores_view_targets() {
    let mut mru = TabMru::default();
    mru.touch(&NavTarget::View(crate::ui::ViewMode::Graph));
    assert!(mru.stack.is_empty());
}

#[test]
fn retain_drops_closed_targets() {
    let mut mru = TabMru::default();
    mru.touch(&note("a.md"));
    mru.touch(&note("b.md"));
    mru.retain(|t| t != &note("a.md"));
    assert_eq!(mru.stack, vec![note("b.md")]);
}

#[test]
fn snapshot_merge_appends_restored_tabs_after_mru() {
    let open = vec![
        note("a.md"),
        note("b.md"),
        note("c.md"),
        note("d.md"),
        note("e.md"),
    ];
    let mut mru = TabMru::default();
    mru.touch(&note("d.md"));
    mru.touch(&note("b.md"));
    assert_eq!(
        mru.merged_with(&open),
        vec![
            note("b.md"),
            note("d.md"),
            note("a.md"),
            note("c.md"),
            note("e.md")
        ]
    );
}

#[test]
fn snapshot_merge_skips_closed_and_duplicate_tabs() {
    let mut mru = TabMru::default();
    mru.touch(&note("closed.md"));
    mru.touch(&note("b.md"));
    mru.touch(&note("b.md"));
    let open = vec![note("b.md"), note("a.md")];
    assert_eq!(mru.merged_with(&open), vec![note("b.md"), note("a.md")]);
}

#[test]
fn seed_puts_active_on_top_and_keeps_the_rest() {
    let open = vec![note("a.md"), note("b.md"), note("c.md")];
    let mut mru = TabMru::default();
    mru.touch(&note("c.md"));
    mru.touch(&note("b.md"));
    mru.seed(&open, Some(&note("a.md")));
    assert_eq!(
        mru.merged_with(&open),
        vec![note("a.md"), note("b.md"), note("c.md")]
    );
}

#[test]
fn seed_handles_empty_session() {
    let mut mru = TabMru::default();
    mru.touch(&note("stale.md"));
    mru.seed(&[], None);
    assert!(mru.stack.is_empty());
}
