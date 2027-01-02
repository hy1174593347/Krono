// krono_desktop 的 ui__graph_view 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/graph_view.rs (mod tests)

use super::*;

fn sample_note(path: &str, title: &str, status: NoteStatus, tags: &[&str]) -> NoteMeta {
    NoteMeta {
        path: path.into(),
        title: title.into(),
        status: Some(status),
        tags: tags.iter().map(|s| s.to_string()).collect(),
        excerpt: String::new(),
        modified: 100,
        word_count: 10,
        pinned: false,
        board_order: 0,
    }
}

#[test]
fn resolves_graph_edges_and_filters_orphans_and_tags() {
    let notes = vec![
        sample_note("a.md", "Alpha", NoteStatus::Done, &["rust"]),
        sample_note("b.md", "Beta", NoteStatus::Todo, &["ui"]),
        sample_note("orphan.md", "Lonely Note", NoteStatus::Todo, &["rust"]),
    ];
    let links = vec![RawLinkEdge {
        source_path: "a.md".into(),
        target_raw: "Beta".into(),
    }];
    let mut state = GraphState::default();
    state.rebuild(&notes, &[], &links);
    assert_eq!(state.nodes.len(), 3);
    assert_eq!(state.edges.len(), 1);
    assert_eq!(state.visible_mask(), vec![true, true, true]);

    state.show_orphans = false;
    assert_eq!(state.visible_mask(), vec![true, true, false]);

    state.show_orphans = true;
    state.tag_filter = Some("rust".into());
    assert_eq!(state.visible_mask(), vec![true, false, true]);
}

#[test]
fn extracts_local_graph_depth_1_and_2() {
    let notes = vec![
        sample_note("a.md", "A", NoteStatus::Todo, &[]),
        sample_note("b.md", "B", NoteStatus::Todo, &[]),
        sample_note("c.md", "C", NoteStatus::Todo, &[]),
        sample_note("d.md", "D", NoteStatus::Todo, &[]),
    ];
    let links = vec![
        RawLinkEdge {
            source_path: "a.md".into(),
            target_raw: "B".into(),
        },
        RawLinkEdge {
            source_path: "b.md".into(),
            target_raw: "C".into(),
        },
    ];
    let g1 = build_local_graph("a.md", &notes, &[], &links, 1);
    assert_eq!(g1.nodes.len(), 2); // A, B
    let g2 = build_local_graph("a.md", &notes, &[], &links, 2);
    assert_eq!(g2.nodes.len(), 3); // A, B, C
    assert!(!g2.nodes.iter().any(|n| n.path == "d.md"));
}

#[test]
fn force_simulation_separates_overlapping_nodes_and_cools_down() {
    let notes = vec![
        sample_note("a.md", "A", NoteStatus::Todo, &[]),
        sample_note("b.md", "B", NoteStatus::Todo, &[]),
    ];
    let mut state = GraphState::default();
    state.rebuild(&notes, &[], &[]);
    state.nodes[0].pos = Pos2::ZERO;
    state.nodes[1].pos = pos2(1.0, 0.0);
    state.energy = 1.0;

    for _ in 0..40 {
        state.step_physics(0.016);
    }
    assert!(state.nodes[0].pos.distance(state.nodes[1].pos) > 30.0);

    for _ in 0..400 {
        state.step_physics(0.016);
    }
    assert_eq!(state.energy, 0.0);
}

#[test]
fn local_graph_render_handles_narrow_card_and_long_titles() {
    let long_title = "Добро пожаловать в Krono — очень длинный заголовок заметки для проверки";
    let notes = vec![
        sample_note("welcome.md", long_title, NoteStatus::InProgress, &[]),
        sample_note("arch.md", "Architecture", NoteStatus::Done, &[]),
        sample_note("road.md", "Дорожная карта", NoteStatus::Todo, &[]),
    ];
    let links = vec![
        RawLinkEdge {
            source_path: "welcome.md".into(),
            target_raw: "Architecture".into(),
        },
        RawLinkEdge {
            source_path: "welcome.md".into(),
            target_raw: "Дорожная карта".into(),
        },
    ];
    let data = build_local_graph("welcome.md", &notes, &[], &links, 1);

    let ctx = egui::Context::default();
    crate::ui::theme::setup_fonts(&ctx);
    let p = crate::ui::theme::ThemePalette::for_preset(
        crate::config::ThemePreset::Graphite,
        crate::config::AccentPreset::SteelBlue,
    );
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        egui::Panel::right("test_narrow_insp")
            .exact_size(96.0)
            .show(ui, |ui| {
                let mut depth = 1;
                let mut actions = Vec::new();
                render_local_graph(ui, &p, Lang::Ru, &data, &mut depth, &mut actions);
            });
    });
    out.textures_delta.clear();
}

#[test]
fn physics_simulation_is_framerate_independent_between_60hz_and_144hz() {
    let notes = vec![
        sample_note("a.md", "A", NoteStatus::Todo, &[]),
        sample_note("b.md", "B", NoteStatus::Todo, &[]),
    ];
    let mut g60 = GraphState::default();
    g60.rebuild(&notes, &[], &[]);
    g60.nodes[0].pos = Pos2::ZERO;
    g60.nodes[1].pos = pos2(120.0, 40.0);
    g60.energy = 1.0;

    let mut g144 = GraphState::default();
    g144.rebuild(&notes, &[], &[]);
    g144.nodes[0].pos = Pos2::ZERO;
    g144.nodes[1].pos = pos2(120.0, 40.0);
    g144.energy = 1.0;

    for _ in 0..60 {
        g60.step_physics(1.0 / 60.0);
    }
    for _ in 0..144 {
        g144.step_physics(1.0 / 144.0);
    }

    let energy_rel_diff = (g60.energy - g144.energy).abs() / g60.energy.max(1e-5);
    assert!(
        energy_rel_diff < 0.02,
        "energy diverged: 60Hz={}, 144Hz={}, rel={}",
        g60.energy,
        g144.energy,
        energy_rel_diff
    );
    let d0 = g60.nodes[0].pos.distance(g144.nodes[0].pos);
    let d1 = g60.nodes[1].pos.distance(g144.nodes[1].pos);
    assert!(d0 < 2.0 && d1 < 2.0, "positions diverged: d0={d0}, d1={d1}");
}

#[test]
fn graph_folder_filter_dims_non_matching_nodes_without_hiding_layout() {
    let notes = vec![
        sample_note("work/spec.md", "Spec", NoteStatus::InProgress, &[]),
        sample_note("personal/diary.md", "Diary", NoteStatus::Done, &[]),
        sample_note("root.md", "Root", NoteStatus::Todo, &[]),
    ];
    let mut state = GraphState::default();
    state.rebuild(&notes, &[], &[]);

    assert_eq!(state.available_folders(), vec!["personal", "work"]);
    assert!(!state.has_live_filter());

    state.folder_filter = Some("work".into());
    assert!(state.has_live_filter());

    // Layout mask keeps all structurally visible nodes so layout never resets/jumps
    let layout_mask = state.layout_mask();
    assert_eq!(layout_mask, vec![true, true, true]);

    // Filter match mask highlights only nodes inside "work/"
    let match_mask = state.filter_match_mask(&layout_mask);
    assert_eq!(match_mask, vec![true, false, false]);
    assert_eq!(state.visible_mask(), vec![true, false, false]);
}
