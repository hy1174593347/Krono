// krono_desktop 的 ui__floating_note 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/floating_note.rs (mod tests)

use super::*;

#[test]
fn open_and_close_roundtrip() {
    let mut st = FloatingNoteState::default();
    assert!(!st.is_open());
    st.open("a.md".into(), "A".into(), "body".into());
    assert!(st.is_open());
    assert_eq!(st.path.as_deref(), Some("a.md"));
    st.close();
    assert!(!st.is_open());
    assert!(st.cached_body.is_empty());
}

#[test]
fn geometry_is_remembered_for_the_session() {
    let mut st = FloatingNoteState::default();
    st.remember_geometry(Rect::from_min_size(
        egui::pos2(120.0, 80.0),
        vec2(600.0, 500.0),
    ));
    assert_eq!(st.pos, Some(egui::pos2(120.0, 80.0)));
    assert_eq!(st.size, vec2(600.0, 500.0));
}

#[test]
fn remembered_size_never_goes_below_minimum() {
    let mut st = FloatingNoteState::default();
    st.remember_geometry(Rect::from_min_size(egui::Pos2::ZERO, vec2(10.0, 10.0)));
    assert!(st.size.x >= MIN_SIZE.x && st.size.y >= MIN_SIZE.y);
}

#[test]
fn raw_mode_toggles() {
    let mut st = FloatingNoteState::default();
    assert!(!st.raw);
    st.toggle_raw();
    assert!(st.raw);
}
