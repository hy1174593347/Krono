// mm_export 的 lib 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/export/src/lib.rs (mod mixed_direction)

use super::*;
use mm_layout::{EstimateMeasurer, Metrics, layout_sheet};
use mm_model::{Sheet, Topic};

#[test]
fn arabic_sentence_stays_in_logical_order_with_rtl_boundaries() {
    let mut doc = Document::new();
    let title = "تقرير (Q3) جاهز.";
    let root = doc.alloc(Topic::new("r", Some(title.into()))).unwrap();
    doc.push_sheet(Sheet {
        id: "s".into(),
        title: None,
        root,
        extra: Default::default(),
    })
    .unwrap();
    let layout = layout_sheet(&doc, 0, &EstimateMeasurer, &Metrics::default()).unwrap();
    let svg = svg(&doc, &layout);
    assert!(svg.contains(&format!("&#x200F;{title}&#x200F;")));
    assert!(svg.contains(&format!("&#x2067;&#x200F;{title}&#x200F;&#x2069;")));
    assert_eq!(doc.topic(root).unwrap().title_str(), title);
}
