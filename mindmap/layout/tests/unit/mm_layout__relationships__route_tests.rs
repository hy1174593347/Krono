// mm_layout 的 relationships 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/layout/src/relationships.rs (mod route_tests)

use super::*;
#[test]
fn route_detours_around_an_existing_line_at_the_exact_midpoint() {
    let a = around((-105., 0.), 10., 10.);
    let b = around((105., 0.), 10., 10.);
    let vertical = Relationship {
        id: "v".into(),
        points: [(0., -30.), (0., -10.), (0., 10.), (0., 30.)],
        centers: [(0., -30.), (0., 30.)],
        stroke: Color::rgb(0, 0, 0),
        width: 1.,
        pattern: LinePattern::Solid,
        bends: None,
        arrows: vec![],
        title: None,
        title_size: 13.,
        title_color: Color::rgb(60, 64, 67),
        bounds: around((0., 0.), 1., 60.),
        ends: [None, None],
        end_texts: vec![],
        note: None,
        pieces: vec![],
    };
    let points = route(a, b, &[], 0., false, &[vertical]);
    let mut prev = points[0];
    for i in 1..=99 {
        let next = cubic_point(points, i as f32 / 99.);
        assert!(!crosses(prev, next, (0., -30.), (0., 30.)), "{points:?}");
        prev = next;
    }
}

#[test]
fn opposite_exits_can_thread_staggered_obstacles() {
    let a = around((-150., 0.), 20., 20.);
    let b = around((150., 0.), 20., 20.);
    let blocks = [
        around((-90., 140.), 42., 320.),
        around((90., -140.), 42., 320.),
    ];
    let line = route(a, b, &blocks, 0., false, &[]);
    for i in 1..100 {
        let p = cubic_point(line, i as f32 / 100.);
        assert!(
            !blocks.iter().any(|r| r.intersects(&around(p, 1., 1.))),
            "{line:?}"
        );
    }
}

#[test]
fn exits_can_take_unequal_turns_in_a_narrow_gap() {
    let a = around((0., 0.), 20., 20.);
    let b = around((300., 0.), 20., 20.);
    let blocks = [
        around((35., 120.), 50., 140.),
        around((265., 60.), 50., 100.),
        around((150., -40.), 50., 220.),
        around((245., -140.), 50., 220.),
    ];
    let line = route(a, b, &blocks, 0., false, &[]);
    for i in 1..100 {
        let p = cubic_point(line, i as f32 / 100.);
        assert!(
            !blocks.iter().any(|r| r.intersects(&around(p, 1., 1.))),
            "{line:?}"
        );
    }
}
#[test]
fn crossing_excludes_shared_endpoints_and_collinear_edges() {
    let a = (0., 0.);
    let b = (10., 10.);
    assert!(crosses(a, b, (0., 10.), (10., 0.)));
    assert!(!crosses(a, b, b, (10., 0.)));
    assert!(!crosses(a, b, (2., 2.), (12., 12.)));
}
