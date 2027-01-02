// mm_style 的 custom_shape 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/style/src/custom_shape.rs (mod tests)

use super::*;

#[test]
fn a_contour_survives_being_written_and_bad_ones_are_refused() {
    let id = "ramo.svg:0 0,1000 0,1000 1000,0 1000|~100 500,900 500";
    let contour = Custom::parse(id).unwrap().contour();
    assert_eq!((contour.faces.len(), contour.lines.len()), (1, 1));
    assert_eq!(contour.id(), id);
    assert!(contour.room > 0.9);
    assert_eq!(Custom::parse(id), Custom::parse(id));
    for bad in [
        "ramo.svg:",
        "ramo.svg:0 0,5 5",
        "ramo.svg:0 0,2000 0,5 5",
        "ramo.svg:0 0,nan 0,5 5",
        "rect",
    ] {
        assert_eq!(Custom::parse(bad), None, "{bad}");
    }
    let long = format!("ramo.svg:{}", vec!["1 1"; MAX_POINTS + 1].join(","));
    assert_eq!(Custom::parse(&long), None);
}

#[test]
fn a_triangle_leaves_less_room_than_a_box() {
    let triangle = Custom::parse("ramo.svg:500 0,1000 1000,0 1000").unwrap();
    assert!(triangle.contour().room <= 0.6);
}
