// krono_desktop 的 ui__mod 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/mod.rs (mod tests)

use super::*;

#[test]
fn classifies_responsive_breakpoints() {
    assert_eq!(LayoutClass::from_width(360.0), LayoutClass::Mobile);
    assert_eq!(LayoutClass::from_width(599.0), LayoutClass::Mobile);
    assert_eq!(LayoutClass::from_width(600.0), LayoutClass::Compact);
    assert_eq!(LayoutClass::from_width(899.0), LayoutClass::Compact);
    assert_eq!(LayoutClass::from_width(900.0), LayoutClass::Desktop);
    assert_eq!(LayoutClass::from_width(1280.0), LayoutClass::Desktop);
}
