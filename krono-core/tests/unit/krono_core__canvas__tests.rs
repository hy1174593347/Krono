// krono_core 的 canvas 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/canvas.rs (mod tests)

use super::*;

#[test]
fn json_canvas_roundtrip_and_obsidian_compat() {
    let external = r#"{
  "nodes": [
    { "id": "n1", "type": "text", "x": 10, "y": 20, "width": 240, "height": 120, "color": "4", "text": "Hook" },
    { "id": "f1", "type": "file", "x": 300, "y": 20, "width": 220, "height": 100, "file": "architecture.md" }
  ],
  "edges": [
    { "id": "e1", "fromNode": "n1", "fromSide": "right", "toNode": "f1", "toSide": "left", "label": "details" }
  ]
}"#;
    let parsed = CanvasDoc::parse(external, "Video Storyboard").unwrap();
    assert_eq!(parsed.title, "Video Storyboard");
    assert_eq!(parsed.nodes.len(), 2);
    assert_eq!(parsed.nodes[0].scroll_y, 0.0);
    assert_eq!(parsed.edges.len(), 1);
    assert_eq!(parsed.edges[0].from_side, Some(CanvasSide::Right));
    assert_eq!(parsed.edges[0].label.as_deref(), Some("details"));

    let saved = parsed.serialize_pretty().unwrap();
    assert!(!saved.contains("\r\n"));
    let reparsed = CanvasDoc::parse(&saved, "Ignored").unwrap();
    assert_eq!(parsed, reparsed);
}

#[test]
fn note_scroll_y_is_optional_and_roundtrips() {
    // Legacy file without the field reads as "top of the note".
    let legacy = r#"{ "nodes": [ { "id": "f1", "type": "file", "x": 0, "y": 0, "width": 220, "height": 100, "file": "a.md" } ] }"#;
    let parsed = CanvasDoc::parse(legacy, "C").unwrap();
    assert_eq!(parsed.nodes[0].scroll_y, 0.0);
    // Zero stays out of the JSON entirely.
    assert!(!parsed.serialize_pretty().unwrap().contains("scroll_y"));

    let mut doc = parsed;
    doc.nodes[0].scroll_y = 42.5;
    let saved = doc.serialize_pretty().unwrap();
    assert!(saved.contains("scroll_y"));
    assert_eq!(CanvasDoc::parse(&saved, "Ignored").unwrap(), doc);
}

#[test]
fn edge_style_roundtrips_and_defaults_to_curved() {
    // Legacy JSON without `style` reads as a curved line and stays byte-clean.
    let legacy = r#"{ "nodes": [ { "id": "a", "type": "text", "x": 0, "y": 0, "width": 240, "height": 120 }, { "id": "b", "type": "text", "x": 300, "y": 0, "width": 240, "height": 120 } ], "edges": [ { "id": "e1", "fromNode": "a", "toNode": "b" } ] }"#;
    let parsed = CanvasDoc::parse(legacy, "C").unwrap();
    assert_eq!(parsed.edges[0].style, CanvasEdgeStyle::Curved);
    assert!(!parsed.serialize_pretty().unwrap().contains("style"));

    for style in [
        CanvasEdgeStyle::Straight,
        CanvasEdgeStyle::Orthogonal,
        CanvasEdgeStyle::Curved,
    ] {
        let mut doc = parsed.clone();
        doc.edges[0].style = style;
        let saved = doc.serialize_pretty().unwrap();
        if style == CanvasEdgeStyle::Curved {
            assert!(!saved.contains("\"style\""));
        } else {
            assert!(saved.contains("style"));
        }
        let reparsed = CanvasDoc::parse(&saved, "Ignored").unwrap();
        assert_eq!(reparsed.edges[0].style, style);
        assert_eq!(reparsed, doc);
    }
}

#[test]
fn edges_can_target_groups() {
    let mut doc = CanvasDoc::default();
    let group = doc.add_group_node(0.0, 0.0, 320.0, 220.0, "Phase", Some("6"));
    let card = doc.add_text_node(40.0, 40.0, "Hook", Some("5"));
    let eid = doc
        .add_edge(
            &card,
            Some(CanvasSide::Right),
            &group,
            Some(CanvasSide::Left),
            Some("inside"),
        )
        .unwrap();
    doc.edges.iter_mut().find(|e| e.id == eid).unwrap().style = CanvasEdgeStyle::Orthogonal;

    let saved = doc.serialize_pretty().unwrap();
    let reparsed = CanvasDoc::parse(&saved, "Ignored").unwrap();
    assert_eq!(reparsed.nodes, doc.nodes);
    assert_eq!(reparsed.edges, doc.edges);
    let edge = &reparsed.edges[0];
    assert_eq!(edge.from_node, card);
    assert_eq!(edge.to_node, group);
    assert_eq!(edge.from_side, Some(CanvasSide::Right));
    assert_eq!(edge.to_side, Some(CanvasSide::Left));
    assert_eq!(edge.style, CanvasEdgeStyle::Orthogonal);
}

#[test]
fn extracts_and_rewrites_file_and_wikilinks() {
    let mut doc = CanvasDoc::new_storyboard("Demo", false, false);
    let n_file = doc.add_file_node(100.0, 200.0, "old-arch.md", Some("2"));
    let n_txt = doc.add_text_node(
        400.0,
        200.0,
        "See [[Old Arch]] and ```[[Old Arch]]```",
        None,
    );
    assert_ne!(n_file, n_txt);

    let links = doc.extract_note_links();
    assert!(links.iter().any(|(t, _)| t == "old-arch.md"));
    assert!(links.iter().any(|(t, _)| t == "Old Arch"));

    let changed = doc.rewrite_note_links(
        "old-arch.md",
        "architecture.md",
        &["Old Arch", "old-arch"],
        "Architecture",
    );
    assert_eq!(changed, 2);

    let file_node = doc.nodes.iter().find(|n| n.id == n_file).unwrap();
    assert_eq!(file_node.file.as_deref(), Some("architecture.md"));
    let txt_node = doc.nodes.iter().find(|n| n.id == n_txt).unwrap();
    assert_eq!(
        txt_node.text.as_deref(),
        Some("See [[Architecture]] and ```[[Old Arch]]```")
    );
}

#[test]
fn exports_connected_chain_and_groups_to_linear_markdown() {
    let mut doc = CanvasDoc {
        title: "Выпуск #12".into(),
        pinned: false,
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    doc.add_group_node(0.0, 0.0, 400.0, 300.0, "01. Хук", Some("1"));
    doc.add_group_node(500.0, 0.0, 400.0, 300.0, "02. Финал", Some("4"));
    let c1 = doc.add_text_node(40.0, 60.0, "Захват внимания зрителя.", None);
    let c2 = doc.add_file_node(540.0, 60.0, "architecture.md", None);
    doc.add_edge(
        &c1,
        Some(CanvasSide::Right),
        &c2,
        Some(CanvasSide::Left),
        Some("Переход"),
    );

    let md = doc.export_to_markdown(|path| {
        if path == "architecture.md" {
            Some((
                "Architecture".into(),
                "# Core\nOpenGL + SQLite FTS5.".into(),
            ))
        } else {
            None
        }
    });
    assert!(md.starts_with("# Выпуск #12\n\n## 01. Хук"));
    assert!(md.contains("Захват внимания зрителя."));
    assert!(md.contains("## 02. Финал"));
    assert!(md.contains("> *Переход*"));
    assert!(md.contains("### [[Architecture]]"));
    assert!(md.contains("Core OpenGL + SQLite FTS5."));

    let idx1 = md.find("Захват внимания").unwrap();
    let idx2 = md.find("### [[Architecture]]").unwrap();
    assert!(idx1 < idx2);
}

#[test]
fn builds_curated_canvas_presets() {
    let blank = CanvasDoc::new_preset("Blank", "blank", false, false);
    assert!(blank.nodes.is_empty());

    let mind = CanvasDoc::new_preset("Brainstorm", "mindmap", true, false);
    assert_eq!(mind.nodes.len(), 5);
    assert_eq!(mind.edges.len(), 4);

    let arch = CanvasDoc::new_preset("System", "architecture", false, false);
    assert_eq!(arch.nodes.len(), 6);
    assert_eq!(arch.edges.len(), 2);

    let story = CanvasDoc::new_preset("Video", "storyboard", true, false);
    assert_eq!(story.nodes.len(), 6);
    assert_eq!(story.edges.len(), 2);
}

#[test]
fn canvas_folder_title_and_text_to_file_conversion() {
    assert_eq!(canvas_folder_for_path("Архитектура.canvas"), "Архитектура");
    assert_eq!(
        canvas_folder_for_path("Projects/System.canvas"),
        "Projects/System"
    );
    assert_eq!(
        suggest_note_title_from_card("## **Модуль Auth**\nДетали", "Card"),
        "Модуль Auth"
    );
    assert_eq!(suggest_note_title_from_card("   \n", "Card"), "Card");

    let mut doc = CanvasDoc::new_preset("Test", "blank", false, false);
    let tid = doc.add_text_node(40.0, 60.0, "# Заголовок\nТело", None);
    let fid = doc.add_file_node(100.0, 100.0, "other.md", None);
    assert!(convert_text_node_to_file(
        &mut doc,
        &tid,
        "Test/Заголовок.md"
    ));
    assert!(!convert_text_node_to_file(&mut doc, &fid, "x.md"));

    let converted = doc.nodes.iter().find(|n| n.id == tid).unwrap();
    assert_eq!(converted.kind, CanvasNodeKind::File);
    assert_eq!(converted.file.as_deref(), Some("Test/Заголовок.md"));
    assert!(converted.text.is_none());
    assert!(converted.width >= 320.0 && converted.height >= 220.0);
}
