// Auto-moved from mindmap/layout/src/engine.rs (mod tests)

//! 用 docs/format/05 里的数值例子核对排位公式。

use super::*;

fn leaf(w: f32, h: f32) -> Kid {
    Kid {
        half: (w / 2.0, h / 2.0),
        bounds: Bounds {
            l: -w / 2.0,
            t: -h / 2.0,
            r: w / 2.0,
            b: h / 2.0,
        },
        rise: 0.0,
    }
}

fn params(primary: Side, secondary: Side, major: f32, minor: f32) -> Column {
    Column {
        primary,
        secondary,
        major,
        minor,
        min_baseline: 0.0,
        parent_rise: 0.0,
        snap: Some(15.0),
        branch_edge: false,
        outward: false,
        align: ChildAlign::Middle,
    }
}

#[test]
fn logic_column_matches_the_documented_example() {
    let kids = [leaf(80.0, 30.0); 3];
    let spots = column(
        (50.0, 20.0),
        &kids,
        &params(Side::Right, Side::Down, 26.0, 6.0),
    );
    assert_eq!(spots, [(116.0, -36.0), (116.0, 0.0), (116.0, 36.0)]);
}

#[test]
fn underlined_children_align_by_their_lines() {
    let line = Kid {
        rise: 15.0,
        ..leaf(80.0, 30.0)
    };
    let base = params(Side::Right, Side::Down, 26.0, 6.0);
    // 只有一个下划线子主题：底线和父主题的中线齐平，连线是直的。
    assert_eq!(column((50.0, 20.0), &[line], &base), [(116.0, -15.0)]);
    // 父子都是下划线式：底线连成一条。
    let same = Column {
        parent_rise: 15.0,
        ..base
    };
    assert_eq!(column((50.0, 15.0), &[line], &same), [(116.0, 0.0)]);
}

#[test]
fn org_row_matches_the_documented_example() {
    let kids = [leaf(80.0, 30.0); 3];
    let spots = column(
        (50.0, 20.0),
        &kids,
        &params(Side::Down, Side::Right, 50.0, 35.0),
    );
    assert_eq!(spots, [(-115.0, 85.0), (0.0, 85.0), (115.0, 85.0)]);
}

#[test]
fn mind_map_halves_match_the_documented_example() {
    let heights = [30.0; 3];
    assert_eq!(right_count(&heights, 35.0, &[false; 4]), 2);
    let mut right = params(Side::Right, Side::Down, 50.0, 35.0);
    right.min_baseline = 130.0;
    right.snap = Some(50.0);
    let spots = column((50.0, 20.0), &[leaf(80.0, 30.0); 2], &right);
    assert_eq!(spots, [(140.0, -65.0), (140.0, 65.0)]);
}

#[test]
fn brace_column_aligns_branch_edges_and_keeps_a_gap() {
    let mut brace = params(Side::Right, Side::Down, 50.0 + BRACE_GAP, 35.0);
    brace.branch_edge = true;
    brace.snap = None;
    let spots = column((50.0, 20.0), &[leaf(80.0, 30.0); 3], &brace);
    assert_eq!(spots, [(156.0, -65.0), (156.0, 0.0), (156.0, 65.0)]);
}

#[test]
fn a_child_near_the_parent_line_snaps_onto_it() {
    // 居中后三个锚点在 -21、5、21，只有第二个离父主题的中线不到 15，被拉平。
    let kids = [leaf(80.0, 30.0), leaf(80.0, 10.0), leaf(80.0, 10.0)];
    let spots = column(
        (50.0, 20.0),
        &kids,
        &params(Side::Right, Side::Down, 26.0, 6.0),
    );
    let ys: Vec<f32> = spots.iter().map(|s| s.1).collect();
    assert_eq!(ys, [-26.0, 0.0, 16.0]);
}
