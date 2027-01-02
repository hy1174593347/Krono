// mm_layout 的 growth 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/layout/src/growth.rs (mod tests)

use super::*;
use crate::{EstimateMeasurer, Metrics, layout_sheet};
use mm_model::{Document, Sheet, Slot, Topic, TopicKey};

fn map(branches: usize, leaves: usize) -> SheetLayout {
    let mut doc = Document::default();
    let mut n = 0;
    let mut add = |doc: &mut Document, parent: Option<TopicKey>| {
        n += 1;
        let key = doc
            .create(Topic::new(format!("t{n}"), Some(format!("主题 {n}"))))
            .unwrap();
        if let Some(parent) = parent {
            doc.link(parent, Slot::Attached, key).unwrap();
        }
        key
    };
    let root = add(&mut doc, None);
    for _ in 0..branches {
        let branch = add(&mut doc, Some(root));
        for _ in 0..leaves {
            add(&mut doc, Some(branch));
        }
    }
    doc.push_sheet(Sheet {
        id: "s".into(),
        title: None,
        root,
        extra: Default::default(),
    })
    .unwrap();
    layout_sheet(&doc, 0, &EstimateMeasurer, &Metrics::default()).unwrap()
}

#[test]
fn starts_with_the_root_and_ends_exactly_like_the_full_map() {
    let full = map(5, 4);
    let growth = Growth::new(full.clone(), 8.0);
    assert_eq!(growth.frame(0.0).nodes.len(), 1);
    assert!(growth.frame(0.0).links.is_empty());
    assert_eq!(
        growth.frame(growth.seconds()),
        SheetLayout {
            horizontal: Vec::new(),
            ..full
        }
    );
    let mut before = 0;
    for i in 0..=80 {
        let frame = growth.frame(i as f32 / 10.0);
        assert!(frame.nodes.len() >= before, "长出来的不会再消失");
        before = frame.nodes.len();
        assert!(frame.links.iter().all(|l| l.node < frame.nodes.len()));
    }
}

#[test]
fn camera_keeps_the_shape_follows_new_topics_and_ends_on_the_whole_map() {
    let full = map(30, 12);
    let bounds = full.bounds;
    let growth = Growth::new(full, 20.0);
    for aspect in [16.0 / 9.0, 9.0 / 16.0] {
        for i in 0..=200 {
            let t = i as f32 / 10.0;
            let view = growth.camera(t, aspect);
            assert!((view.w / view.h - aspect).abs() < 0.01);
            let shown = growth.shown(t);
            if (5.0..17.0).contains(&t) {
                let newest = &growth.full().nodes[shown - 1].rect;
                let y = newest.center_y();
                assert!(
                    y > view.y && y < view.bottom(),
                    "第 {t} 秒镜头没跟上：主题在 {y}，镜头 {view:?}"
                );
            }
        }
        let end = growth.camera(20.0, aspect);
        assert!(end.x <= bounds.x && end.right() >= bounds.right());
        assert!(end.y <= bounds.y && end.bottom() >= bounds.bottom());
    }
}

#[test]
fn cropping_keeps_what_is_in_view_and_every_index_valid() {
    let full = map(30, 12);
    let target = full.nodes[200].topic;
    let view = full.nodes[200].rect;
    let part = full.clone().cropped(&view);
    assert!(part.nodes.len() < full.nodes.len() / 2);
    assert!(part.nodes.iter().any(|n| n.topic == target));
    for (i, node) in part.nodes.iter().enumerate() {
        assert!(node.parent.is_none_or(|p| p < i));
    }
    for link in &part.links {
        let node = &part.nodes[link.node];
        let same = full
            .links
            .iter()
            .any(|l| full.nodes[l.node].topic == node.topic && l.shape == link.shape);
        assert!(same, "连线接错了主题");
    }
}
