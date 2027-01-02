// mm_desktop 的 canvas 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/desktop/src/canvas.rs (mod guideline_tests)

use super::*;

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect {
        min: Pos2 { x: x0, y: y0 },
        max: Pos2 { x: x1, y: y1 },
    }
}

#[test]
fn no_targets_no_lines() {
    let m = rect(10.0, 10.0, 50.0, 50.0);
    let lines = guide_lines(m, std::iter::empty());
    assert!(lines.is_empty());
}

#[test]
fn vertical_alignment() {
    let m = rect(100.0, 50.0, 140.0, 90.0);
    let t = rect(100.0, 200.0, 160.0, 240.0);
    let lines = guide_lines(m, [t].into_iter());
    assert_eq!(lines.len(), 1);
    assert!((lines[0][0].x - 100.0).abs() < 0.01);
}

#[test]
fn horizontal_alignment() {
    let m = rect(50.0, 100.0, 90.0, 140.0);
    let t = rect(200.0, 100.0, 240.0, 160.0);
    let lines = guide_lines(m, [t].into_iter());
    assert_eq!(lines.len(), 1);
    assert!((lines[0][0].y - 100.0).abs() < 0.01);
}

#[test]
fn both_axes_two_lines() {
    let m = rect(100.0, 100.0, 140.0, 140.0);
    let t = rect(100.0, 200.0, 160.0, 240.0);
    let other = rect(300.0, 103.0, 380.0, 175.0);
    let lines = guide_lines(m, [t, other].into_iter());
    assert_eq!(lines.len(), 2);
}

#[test]
fn beyond_threshold_no_line() {
    let m = rect(100.0, 50.0, 140.0, 90.0);
    let t = rect(110.0, 200.0, 160.0, 240.0);
    let lines = guide_lines(m, [t].into_iter());
    assert!(lines.is_empty());
}

#[test]
fn center_alignment() {
    let m = rect(100.0, 50.0, 140.0, 90.0);
    let t = rect(80.0, 200.0, 160.0, 240.0);
    let lines = guide_lines(m, [t].into_iter());
    assert_eq!(lines.len(), 1);
    assert!((lines[0][0].x - 120.0).abs() < 0.01);
}
