// mm_export 的 fonts 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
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
    let installed = |names: &[&str]| {
        names
            .iter()
            .any(|n| system().query(&[n], 400, fontdb::Style::Normal).is_some())
    };
    let mut cases = vec![("Hello World init(path)", 400)];
    // 量字和 SVG 渲染各自按 family 列表挑字体，系统没装中文字体时两边会
    // 挑到不同的回退字体，宽度对不上。混排这条只在真的装了中文字体时
    // 才断言（CI 的裸 Linux 没有）。
    if installed(&[
        "Microsoft YaHei",
        "PingFang SC",
        "Hiragino Sans GB",
        "SimSun",
    ]) {
        cases.push(("中英 Mixed 文字", 700));
    }
    for (text, weight) in cases {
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
