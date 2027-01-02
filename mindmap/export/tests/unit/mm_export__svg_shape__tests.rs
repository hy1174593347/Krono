// mm_export 的 svg_shape 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/export/src/svg_shape.rs (mod tests)

use super::*;

fn svg(body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">{body}</svg>"#
    )
}

#[test]
fn outlines_holes_and_strokes_are_told_apart() {
    let ring = svg(
        r#"<path fill-rule="evenodd" d="M10 10H90V90H10ZM30 30H70V70H30Z"/><path d="M20 50H80" fill="none" stroke="red"/>"#,
    );
    let id = svg_shape(&ring).unwrap();
    assert_eq!(
        id,
        "ramo.svg:0 0,1000 0,1000 1000,0 1000|~250 250,750 250,750 750,250 750,250 250|~125 500,875 500"
    );
    assert!(svg_shape(&svg(r#"<circle cx="50" cy="50" r="40"/>"#)).is_ok());
    assert!(svg_shape(&svg("")).is_err());
    assert!(svg_shape("not svg").is_err());
}
