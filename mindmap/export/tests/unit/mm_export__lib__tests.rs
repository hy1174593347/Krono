// mm_export 的 lib 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/export/src/lib.rs (mod tests)

use super::*;
use mm_layout::{EstimateMeasurer, Metrics, layout_sheet};
use mm_model::{Sheet, Slot, Topic};

#[test]
fn titles_are_escaped_and_every_node_is_drawn() {
    let mut doc = Document::new();
    let root = doc
        .alloc(Topic::new("r", Some("A & B <tag>".into())))
        .unwrap();
    let child = doc
        .alloc(Topic::new("c", Some("两行\n标题".into())))
        .unwrap();
    doc.link(root, Slot::Attached, child).unwrap();
    doc.push_sheet(Sheet {
        id: "s".into(),
        title: None,
        root,
        extra: Default::default(),
    })
    .unwrap();
    let layout = layout_sheet(&doc, 0, &EstimateMeasurer, &Metrics::default()).unwrap();
    let image = svg(&doc, &layout);

    assert!(image.contains("A &amp; B &lt;tag&gt;"));
    assert!(!image.contains("<tag>"));
    assert_eq!(image.matches("<tspan").count(), 3, "根 1 行 + 子主题 2 行");
    assert_eq!(image.matches("<path d=\"M").count(), 1, "一条连线");
    assert!(
        image.contains(&format!("fill=\"{}\"", layout.background.to_hex())),
        "背景用算出来的画布颜色"
    );
}

#[test]
fn drawing_in_parallel_keeps_the_order() {
    let items: Vec<usize> = (0..20_001).collect();
    let draw = |out: &mut String, i: &usize| {
        let _ = write!(out, "{i},");
    };
    let mut one_by_one = String::from("头");
    items.iter().for_each(|i| draw(&mut one_by_one, i));
    let mut together = String::from("头");
    draw_all(&mut together, &items, draw);
    assert!(one_by_one == together);
}

#[test]
fn markers_and_images_are_drawn_and_images_are_embedded() {
    let mut doc = Document::new();
    let mut topic = Topic::new("r", Some("带图".into()));
    topic.extra.insert(
        "markers".into(),
        serde_json::json!([{"markerId": "priority-1"}, {"markerId": "task-half"}]),
    );
    topic.extra.insert(
        "image".into(),
        serde_json::json!({"src": "xap:resources/a.png", "width": 40, "height": 30}),
    );
    let root = doc.alloc(topic).unwrap();
    doc.push_sheet(Sheet {
        id: "s".into(),
        title: None,
        root,
        extra: Default::default(),
    })
    .unwrap();
    let layout = layout_sheet(&doc, 0, &EstimateMeasurer, &Metrics::default()).unwrap();
    let node = &layout.nodes[0];
    assert_eq!(node.markers.len(), 2);
    let picture = node.image.as_ref().unwrap();
    assert!(picture.rect.bottom() <= node.text.y, "图片默认在标题上方");
    assert!(
        node.markers[1].x + node.markers[1].size <= node.text.x,
        "标记在标题左边"
    );

    let plain = svg(&doc, &layout);
    assert_eq!(
        plain.matches("<g transform=\"translate(").count(),
        3,
        "两个标记各一组"
    );
    assert!(
        plain.contains("stroke-dasharray"),
        "拿不到图片内容时画占位框"
    );

    let embedded = svg_with_images(&doc, &layout, &|entry| {
        (entry == "resources/a.png").then(|| b"Man".to_vec())
    });
    assert!(embedded.contains("data:image/png;base64,TWFu"));
}

#[test]
fn base64_pads_short_tails() {
    assert_eq!(base64(b"Ma"), "TWE=");
    assert_eq!(base64(b"M"), "TQ==");
    assert_eq!(base64(b""), "");
}
