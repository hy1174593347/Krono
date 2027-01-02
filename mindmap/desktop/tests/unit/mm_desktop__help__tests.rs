// mm_desktop 的 help 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/desktop/src/help.rs (mod tests)

use super::*;

#[test]
fn temporary_program_locations_are_not_written_into_other_apps() {
    assert!(unstable(Path::new(
        "/private/var/folders/x/AppTranslocation/1/d/Ramo.app/Contents/MacOS/Ramo"
    )));
    assert!(unstable(Path::new(
        "/Volumes/Ramo/Ramo.app/Contents/MacOS/Ramo"
    )));
    assert!(!unstable(Path::new(
        "/Applications/Ramo.app/Contents/MacOS/Ramo"
    )));
    assert!(serve_agent_if_asked(&["Ramo".into(), "a.xmind".into()]).is_none());
}
