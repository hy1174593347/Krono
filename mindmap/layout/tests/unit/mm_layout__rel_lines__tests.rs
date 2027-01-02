// mm_layout 的 rel_lines 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/layout/src/rel_lines.rs (mod tests)

use super::*;
use crate::Color;

fn straight(a: Point, b: Point) -> Relationship {
    let third = |t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    Relationship {
        id: String::new(),
        points: [a, third(1.0 / 3.0), third(2.0 / 3.0), b],
        centers: [a, b],
        stroke: Color::BLACK,
        width: 2.0,
        pattern: LinePattern::Dash,
        bends: None,
        arrows: vec![],
        title: None,
        title_size: 13.0,
        title_color: Color::BLACK,
        bounds: around(third(0.5), 1.0, 1.0),
        ends: [None, None],
        end_texts: vec![],
        note: None,
        pieces: vec![],
    }
}

/// 三千条缠在一起的联系：前面的照样有跳线，到了上限就停，不会卡住。
#[test]
fn thousands_of_tangled_lines_stop_at_the_limit() {
    let list: Vec<Relationship> = (0..3000)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::PI / 3000.0;
            let (y, x) = angle.sin_cos();
            let shift = (i % 7) as f32 * 40.0;
            straight(
                (x * 900.0 + shift, y * 900.0),
                (shift - x * 900.0, -y * 900.0),
            )
        })
        .collect();
    let lines: Vec<&Relationship> = list.iter().collect();
    let start = std::time::Instant::now();
    let cuts = jump_pieces(&lines, Jump::Arc);
    let took = start.elapsed();
    assert!(took.as_secs_f32() < 2.0, "{took:?}");
    assert!(!cuts[1].is_empty() && !cuts[20].is_empty());
    assert!(cuts[2999].is_empty());
}

/// 不画线的联系没有可跨的东西。
#[test]
fn a_line_without_ink_is_not_jumped_over() {
    let mut under = straight((0.0, -100.0), (0.0, 100.0));
    let over = straight((-100.0, 0.0), (100.0, 0.0));
    assert_eq!(jump_pieces(&[&under, &over], Jump::Arc)[1].len(), 3);
    under.pattern = LinePattern::None;
    assert!(jump_pieces(&[&under, &over], Jump::Arc)[1].is_empty());
}
