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
