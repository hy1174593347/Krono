// mm_desktop 的 quick 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/quick.rs (mod tests)

use super::login_item;
use std::path::Path;

#[test]
fn login_item_quotes_odd_program_paths() {
    let (path, content) = login_item(Path::new("/home/a"), Path::new("/opt/我的 $软件/100%/Ramo"));
    assert_eq!(
        path,
        Path::new("/home/a/.config/autostart/ramo-quick.desktop")
    );
    assert!(content.contains("Exec=\"/opt/我的 \\$软件/100%%/Ramo\" --quick\n"));
}
