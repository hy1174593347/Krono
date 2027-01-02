// krono_desktop 的 ui__canvas__state 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/canvas/state.rs (mod tests)

use super::*;

fn test_node(id: &str, x: f32, y: f32, width: f32, height: f32) -> CanvasNode {
    CanvasNode {
        id: id.into(),
        kind: CanvasNodeKind::Text,
        x,
        y,
        width,
        height,
        scroll_y: 0.0,
        color: None,
        text: Some(id.into()),
        file: None,
        subpath: None,
        url: None,
        label: None,
    }
}

#[test]
fn distribute_selected_evenly_spaces_three_or_more_nodes_and_ignores_two() {
    let mut state = CanvasEditorState {
        snap_to_grid: false,
        ..Default::default()
    };
    state.doc.nodes = vec![
        test_node("a", 0.0, 0.0, 100.0, 80.0),
        test_node("b", 110.0, 300.0, 100.0, 80.0),
        test_node("c", 500.0, 400.0, 100.0, 80.0),
    ];

    // 2 selected nodes -> ignored
    state.selected_node_ids = ["a".into(), "b".into()].into_iter().collect();
    assert!(!state.distribute_selected_horizontal());
    assert!(!state.distribute_selected_vertical());

    // 3 selected nodes -> horizontal distribution (0..600 total, 300 widths -> gap=150 -> b.x=250)
    state.selected_node_ids = ["a".into(), "b".into(), "c".into()].into_iter().collect();
    assert!(state.distribute_selected_horizontal());
    assert!((state.doc.nodes[1].x - 250.0).abs() < 0.01);
    assert_eq!(state.undo_stack.len(), 1);

    // Vertical distribution (0..480 total, 240 heights -> gap=120 -> b.y=200)
    assert!(state.distribute_selected_vertical());
    assert!((state.doc.nodes[1].y - 200.0).abs() < 0.01);
    assert_eq!(state.undo_stack.len(), 2);

    // Idempotent when already distributed
    assert!(!state.distribute_selected_horizontal());
    assert!(!state.distribute_selected_vertical());
}

#[test]
fn select_single_node_and_edge_clear_multi_selection() {
    let mut state = CanvasEditorState {
        selected_node_ids: ["a".into(), "b".into()].into_iter().collect(),
        ..Default::default()
    };

    state.select_single_node("c".into());
    assert_eq!(state.selected_node_ids.len(), 1);
    assert!(state.selected_node_ids.contains("c"));
    assert_eq!(state.selected_node_id.as_deref(), Some("c"));
    assert!(state.selected_edge_id.is_none());

    state.selected_node_ids = ["a".into(), "b".into()].into_iter().collect();
    state.select_single_edge("e1".into());
    assert!(state.selected_node_ids.is_empty());
    assert!(state.selected_node_id.is_none());
    assert_eq!(state.selected_edge_id.as_deref(), Some("e1"));
}
