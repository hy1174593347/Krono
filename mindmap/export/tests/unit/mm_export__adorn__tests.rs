// Auto-moved from mindmap/export/src/adorn.rs (mod tests)

use super::*;

#[test]
fn parse_range_validation() {
    assert_eq!(parse_range("(0,2)"), Some((0, 2)));
    assert_eq!(parse_range("(3,3)"), Some((3, 3)));
    assert_eq!(parse_range("(2,1)"), None);
    assert_eq!(parse_range("master"), None);
    assert_eq!(parse_range("(0,)"), None);
}
