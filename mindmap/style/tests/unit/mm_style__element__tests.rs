// mm_style 的 element 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/style/src/element.rs (mod tests)

#![allow(clippy::unwrap_used)]
use super::*;
use serde_json::json;

#[test]
fn reads_the_keys_original_files_use_and_the_legacy_ones() {
    let real = ElementStyle::of(&json!({"style": {"properties": {
        "line-color": "#FF0000", "line-width": "5pt", "line-pattern": "dash",
        "svg:fill": "#00FF00", "svg:opacity": "0.4", "fo:color": "#0000FF",
        "fo:font-size": "30pt", "fo:font-weight": "700", "shape-class": "org.xmind.boundaryShape.rect"
    }}}));
    assert_eq!(real.line_color, Color::parse("#FF0000"));
    assert_eq!(real.line_width, Some(5.0));
    assert!(real.dashed());
    assert_eq!(real.fill_opacity, Some(0.4));
    assert_eq!(real.text_color, Color::parse("#0000FF"));
    assert_eq!(real.font_size, Some(30.0));
    assert!(real.bold);
    assert_eq!(real.shape_name(), Some("rect"));

    let legacy = ElementStyle::of(&json!({"style": {"properties": {
        "lineColor": "#FF0000", "lineWidth": "3", "fillColor": "#00FF00", "fillOpacity": "0.5", "textColor": "#123456"
    }}}));
    assert_eq!(legacy.line_color, Color::parse("#FF0000"));
    assert_eq!(legacy.line_width, Some(3.0));
    assert_eq!(legacy.fill_opacity, Some(0.5));
    assert_eq!(legacy.text_color, Color::parse("#123456"));
    assert!(!legacy.dashed());
    assert_eq!(ElementStyle::of(&json!({})), ElementStyle::default());
}
