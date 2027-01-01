// Auto-moved from mindmap/export/src/fonts.rs (mod tests)

use super::*;

#[test]
fn widths_come_from_the_fonts_the_renderer_uses() {
    if system().ids.is_empty() {
        return;
    }
    let w = |text: &str, weight: u16| {
        FontMeasurer
            .measure_face(
                text,
                &Face {
                    weight,
                    ..Face::plain(20.0)
                },
            )
            .w
    };
    assert!(w("iiii", 400) < w("WWWW", 400) * 0.6);
    assert!((w("中文", 400) - 40.0).abs() < 1.0);
    for (text, weight) in [("Hello World init(path)", 400), ("中英 Mixed 文字", 700)] {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="900" height="50"><text y="30" font-size="20" font-weight="{weight}" font-family="{}">{text}</text></svg>"#,
            crate::FONT
        );
        let tree = crate::raster::parse_svg(&svg).unwrap();
        let usvg::Node::Text(node) = &tree.root().children()[0] else {
            panic!("不是文字");
        };
        // 渲染器的文字框是字形外形的外缘，允许差不到半个字（字距微调和两侧留白）。
        let drawn = node.bounding_box().right();
        let measured = w(text, weight);
        assert!((drawn - measured).abs() < 6.0, "{text}: {drawn} {measured}");
    }
}

#[test]
fn line_breaks_add_height() {
    let h = |t: &str| FontMeasurer.measure(t, 10.0).h;
    assert!((h("a\nb") - 2.0 * h("a")).abs() < 0.01 && h("") > 0.0);
}
