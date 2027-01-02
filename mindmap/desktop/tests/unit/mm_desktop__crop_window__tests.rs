// mm_desktop 的 crop_window 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/crop_window.rs (mod tests)

use super::*;

#[test]
fn dragging_edges_corners_and_the_whole_frame_stays_inside_the_picture() {
    let frame = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 200.0));
    let corner = grabbed(frame, Pos2::new(98.0, 103.0));
    assert_eq!(corner, [true, true, false, false]);
    assert_eq!(grabbed(frame, Pos2::new(200.0, 150.0)), [true; 4]);
    assert_eq!(grabbed(frame, Pos2::new(20.0, 150.0)), [false; 4]);

    let start = [0.1, 0.2, 0.3, 0.0];
    let near = |a: [f64; 4], b: [f64; 4]| {
        assert!(
            a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9),
            "{a:?} {b:?}"
        );
    };
    near(dragged(start, corner, [0.1, -0.5]), [0.2, 0.0, 0.3, 0.0]);
    // 整个框往右下推，到边为止，大小不变。
    near(dragged(start, [true; 4], [0.9, 0.9]), [0.4, 0.2, 0.0, 0.0]);
    // 拖过头也留得下一条。
    let last = dragged(start, [true, false, false, false], [5.0, 0.0]);
    assert!(last[0] + last[2] <= 0.98 + 1e-9);
}
