// mm_layout 的 figure 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/layout/src/figure.rs (mod tests)

use super::*;

fn area(points: &[P]) -> f32 {
    (0..points.len())
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            (a.0 * b.1 - b.0 * a.1) / 2.0
        })
        .sum::<f32>()
        .abs()
}

const BOX: Rect = Rect {
    x: 10.0,
    y: 20.0,
    w: 160.0,
    h: 48.0,
};

#[test]
fn every_glyph_stays_in_its_box_and_fills_completely() {
    for &kind in Glyph::ALL {
        let shape = glyph(kind, BOX);
        assert!(!shape.faces.is_empty() || !shape.lines.is_empty());
        let points = shape.faces.iter().chain(&shape.lines).flatten();
        for &(x, y) in points {
            assert!(
                x >= BOX.x - 1.0
                    && x <= BOX.right() + 1.0
                    && y >= BOX.y - 1.0
                    && y <= BOX.bottom() + 1.0,
                "{kind:?} 画到盒子外面 {x} {y}"
            );
        }
        for face in &shape.faces {
            let cut: f32 = triangulate(face)
                .iter()
                .map(|t| area(&t.map(|i| face[i])))
                .sum();
            assert!((cut - area(face)).abs() < 1.0, "{kind:?} 没有填满");
        }
    }
}

#[test]
fn hatching_stays_inside_and_sketching_is_repeatable() {
    let star = &glyph(Glyph::Star, BOX).faces[0];
    let lines = hatch(star, FillPattern::Crossing);
    assert!(lines.len() > 10);
    assert!(
        lines
            .iter()
            .flatten()
            .all(|p| p.0 >= BOX.x - 0.1 && p.0 <= BOX.right() + 0.1)
    );
    let line = [(0.0, 0.0), (300.0, 0.0)];
    let rough = sketch(&line, 3);
    assert_eq!(rough, sketch(&line, 3));
    assert_eq!(rough.len(), 2);
    assert!(rough.iter().flatten().all(|p| p.1.abs() < 1.4));
    assert_eq!(rough[0][0], (0.0, 0.0), "起点不动，线不会和主题脱开");
}

#[test]
fn boundary_shapes_hug_the_frame() {
    for shape in [
        "scallops",
        "waves",
        "polygon",
        "roundedPolygon",
        "tension",
        "cross",
        "focus",
    ] {
        let f = boundary(shape, BOX).unwrap();
        for p in f.faces.iter().chain(&f.lines).flatten() {
            assert!(p.0 > BOX.x - 7.0 && p.0 < BOX.right() + 7.0, "{shape}");
        }
    }
    assert!(boundary("roundedRect", BOX).is_none());
}
