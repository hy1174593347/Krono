// Auto-moved from mindmap/layout/src/direction.rs (mod tests)

use super::*;
#[test]
fn mixed_lines_preserve_numbers_and_line_boundaries() {
    let mut pieces = Vec::new();
    for_display("العدد: 12.50\nQ3\n\nتقرير (Q3).", |p| {
        pieces.push(p.to_string())
    });
    assert_eq!(
        pieces,
        [
            "12.50",
            "العدد: ",
            "\n",
            "Q3",
            "\n",
            "\n",
            ".(",
            "Q3",
            "تقرير ("
        ]
    );
    assert!(rtl_base("12 – كتاب"));
    assert!(!rtl_base("Q3: كتاب"));
}
