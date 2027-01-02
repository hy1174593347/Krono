// mm_desktop 的 relzone_canvas 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/relzone_canvas.rs (mod tests)

use super::*;

fn zone(id: &str, x: f32, y: f32, w: f32, h: f32, order: usize) -> ZoneGeo {
    ZoneGeo {
        id: id.into(),
        body: Rect { x, y, w, h },
        fill: (Color::rgb(255, 255, 255), 0.2),
        stroke: Color::BLACK,
        stroke_width: 1.0,
        dashed: false,
        title: Some(id.into()),
        title_rect: Some(Rect {
            x: x + 1.0,
            y: y - ZONE_TITLE_HEIGHT,
            w: 80.0,
            h: ZONE_TITLE_HEIGHT,
        }),
        title_color: None,
        order,
        folded: false,
    }
}

#[test]
fn zone_hit_topmost_wins_and_title_counts() {
    // 两个重叠专区：z1 order 0（底层）、z2 order 1（上层）。
    let zones = vec![
        zone("z1", 0.0, 0.0, 100.0, 100.0, 0),
        zone("z2", 50.0, 50.0, 100.0, 100.0, 1),
    ];
    // 重叠区域命中上层 z2
    assert_eq!(zone_hit_at(&zones, 60.0, 60.0), Some(("z2".into(), 1)));
    // 只在 z1 的区域命中 z1
    assert_eq!(zone_hit_at(&zones, 10.0, 10.0), Some(("z1".into(), 0)));
    // 标题框命中（z1 标题在 y -34..0）
    assert_eq!(zone_hit_at(&zones, 5.0, -10.0), Some(("z1".into(), 0)));
    // 全部在外不命中
    assert_eq!(zone_hit_at(&zones, 500.0, 500.0), None);
    // 顺序探针：两个都命中时按层序排列
    assert_eq!(zone_hit_order_probe(&zones, 60.0, 60.0), vec!["z1", "z2"]);
}

#[test]
fn zone_arrange_semantics_change_hit_target() {
    // 模拟 arrangeBack：把上层的 z2 换到 order 0 后，同一位置命中 z1（现顶层）。
    let zones = vec![
        zone("z2", 50.0, 50.0, 100.0, 100.0, 0),
        zone("z1", 0.0, 0.0, 100.0, 100.0, 1),
    ];
    assert_eq!(zone_hit_at(&zones, 60.0, 60.0), Some(("z1".into(), 1)));
}

#[test]
fn zone_resize_free_and_locked() {
    let body = Rect {
        x: 10.0,
        y: 10.0,
        w: 100.0,
        h: 50.0,
    };
    // 自由拖右下角
    let (x, y, w, h) = zone_resize_geometry(body, ZoneHandle::BottomRight, (150.0, 90.0), false);
    assert_eq!((x, y), (10.0, 10.0));
    assert!((w - 140.0).abs() < 0.01 && (h - 80.0).abs() < 0.01);
    // 自由拖左上角
    let (x, y, w, h) = zone_resize_geometry(body, ZoneHandle::TopLeft, (0.0, 0.0), false);
    assert_eq!((x, y), (0.0, 0.0));
    assert!((w - 110.0).abs() < 0.01 && (h - 60.0).abs() < 0.01);
    // 锁比例拖右下角：2:1 保持（宽主导）
    let (_, _, w, h) = zone_resize_geometry(body, ZoneHandle::BottomRight, (210.0, 70.0), true);
    assert!((w / h - 2.0).abs() < 0.01, "锁比例应保持 2:1，得到 {w}x{h}");
    // 锁比例拖左边（宽度变化主导，垂直居中缩放）
    let (x, y, w, h) = zone_resize_geometry(body, ZoneHandle::Left, (-30.0, 35.0), true);
    assert!((w / h - 2.0).abs() < 0.01);
    assert!(
        (y + h / 2.0 - 35.0).abs() < 0.01,
        "垂直中心应保持，y={y} h={h}"
    );
    let _ = x;
    // 最小尺寸不塌缩
    let (_, _, w, h) = zone_resize_geometry(body, ZoneHandle::BottomRight, (11.0, 11.0), false);
    assert!(w >= 8.0 && h >= 8.0);
}

#[test]
fn zone_handle_positions_and_hit() {
    let z = vec![zone("z", 0.0, 0.0, 100.0, 100.0, 0)];
    assert_eq!(
        zone_handle_pos(z[0].body, ZoneHandle::BottomRight),
        (100.0, 100.0)
    );
    assert_eq!(zone_handle_pos(z[0].body, ZoneHandle::Top), (50.0, 0.0));
    let hit = zone_handle_at(&z, 99.0, 101.0);
    assert_eq!(hit, Some(("z".into(), ZoneHandle::BottomRight)));
    assert_eq!(zone_handle_at(&z, 50.0, 50.0), None, "体中心不是手柄");
}

#[test]
fn zone_drag_create_threshold_and_args() {
    // 小于阈值不产生命令
    assert!(zone_drag_create_args((0.0, 0.0), (3.0, 3.0)).is_none());
    let args = zone_drag_create_args((10.0, 20.0), (110.0, 120.0)).unwrap();
    assert_eq!(args["x1"], 10.0);
    assert_eq!(args["y2"], 120.0);
    // 反向拖拽同样生成（归一化由引擎做）
    let args = zone_drag_create_args((110.0, 120.0), (10.0, 20.0)).unwrap();
    assert_eq!(args["x1"], 110.0);
    let r = zone_drag_preview_rect((110.0, 120.0), (10.0, 20.0));
    assert_eq!((r.x, r.y, r.w, r.h), (10.0, 20.0, 100.0, 100.0));
}

#[test]
fn rel_geometry_bezier_and_control_offsets() {
    // 无控制点：默认三分点曲线
    let rel = serde_json::json!({"id": "r1"});
    let geo = relationship_geometry(&rel, (0.0, 0.0), (90.0, 0.0), Color::BLACK, 2.0);
    assert!((geo.ctrl1.0 - 30.0).abs() < 0.01);
    assert!((geo.ctrl2.0 - 60.0).abs() < 0.01);
    // t=0.5 中点在两端连线上
    let (mx, my) = geo.point_at(0.5);
    assert!((mx - 45.0).abs() < 0.01 && my.abs() < 0.01);
    // 命中：线上近处命中，远处不命中
    assert!(geo.hit((45.0, 2.0), 4.0));
    assert!(!geo.hit((45.0, 30.0), 4.0));

    // 相对偏移控制点：{x,y} 相对端点锚点
    let rel = serde_json::json!({"id": "r2", "controlPoints": {"0": {"x": 10.0, "y": -20.0}}});
    let geo = relationship_geometry(&rel, (0.0, 0.0), (90.0, 0.0), Color::BLACK, 2.0);
    assert!((geo.ctrl1.0 - 10.0).abs() < 0.01 && (geo.ctrl1.1 + 20.0).abs() < 0.01);
    // 控制点手柄命中与拖动换算
    let rels = vec![("r2".to_string(), geo)];
    assert_eq!(
        rel_control_handle_at(&rels, 10.5, -19.5),
        Some(("r2".into(), "0"))
    );
    // 拖到 (25, -35)：偏移 = 指针 - 锚点(0,0)
    let args = rel_drag_control_point_args("r2", "0", geo.end1, (25.0, -35.0));
    assert_eq!(args["x"], 25.0);
    assert_eq!(args["y"], -35.0);
    assert_eq!(args["point"], "0");
}

#[test]
fn boundary_range_parsing_and_args() {
    assert_eq!(parse_boundary_range("(0,2)"), Some((0, 2)));
    assert_eq!(parse_boundary_range("(2,1)"), None);
    assert_eq!(parse_boundary_range("master"), None);
    let args = boundary_resize_args("p", "b1", 1, 3);
    assert_eq!(args["topic"], "p");
    assert_eq!(args["start"], 1);
    assert_eq!(args["end"], 3);
}
