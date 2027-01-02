// krono_desktop 的 ui__markdown_editor__doc_selection 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/markdown_editor/doc_selection.rs (mod tests)

use super::*;

#[test]
fn range_normalizes_direction() {
    assert_eq!(DocSelection::new(9, 3).range(), (3, 9));
    assert_eq!(DocSelection::new(3, 9).range(), (3, 9));
    assert!(DocSelection::new(4, 4).is_empty());
}

#[test]
fn covers_is_half_open() {
    let sel = DocSelection::new(5, 12);
    assert!(sel.covers(5, 6));
    assert!(sel.covers(11, 12));
    assert!(!sel.covers(0, 5));
    assert!(!sel.covers(12, 20));
    assert!(sel.covers(2, 30));
}

#[test]
fn cyrillic_char_offsets_are_not_bytes() {
    let body = "Привет, мир";
    assert_eq!(selection_text(body, 0, 6), "Привет");
    assert_eq!(char_span_bytes(body, 0, 6), Some((0, 12)));
}

#[test]
fn replace_span_cuts_text_and_image_markdown() {
    let mut body = "До ![кот](cat.png) после".to_string();
    // The whole image markdown spans chars 3..18 (2 + 3 + 10).
    let caret = replace_char_span(&mut body, 0, 18, "").unwrap();
    assert_eq!(body, " после");
    assert_eq!(caret, 0);
}

#[test]
fn replace_span_rejects_out_of_bounds() {
    let mut body = "abc".to_string();
    assert_eq!(replace_char_span(&mut body, 0, 4, "x"), None);
    assert_eq!(replace_char_span(&mut body, 3, 1, "x"), None);
    assert_eq!(body, "abc");
}

#[test]
fn spans_segments_detects_crossing_blocks() {
    let hits = vec![
        SegHit::Block {
            char_start: 0,
            char_end: 5,
            rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(10.0, 10.0)),
        },
        SegHit::Block {
            char_start: 5,
            char_end: 10,
            rect: Rect::from_min_max(Pos2::new(0.0, 20.0), Pos2::new(10.0, 30.0)),
        },
    ];
    assert!(!spans_segments(&hits, 0, 4));
    assert!(spans_segments(&hits, 4, 6));
    assert!(spans_segments(&hits, 0, 99));
}

#[test]
fn block_hit_picks_nearest_edge() {
    let hit = SegHit::Block {
        char_start: 3,
        char_end: 8,
        rect: Rect::from_min_max(Pos2::new(0.0, 10.0), Pos2::new(10.0, 30.0)),
    };
    assert_eq!(caret_in_hit(&hit, Pos2::new(5.0, 12.0)), 3);
    assert_eq!(caret_in_hit(&hit, Pos2::new(5.0, 28.0)), 8);
}

#[test]
fn selection_span_includes_image_markdown() {
    let body = "до\n\n![кот](cat.png)\n\nпосле";
    let total = body.chars().count();
    let text = selection_text(body, 0, total);
    assert!(text.contains("![кот](cat.png)"));
    let mut cut = body.to_string();
    assert_eq!(replace_char_span(&mut cut, 0, total, "").unwrap(), 0);
    assert_eq!(cut, "");
}

#[test]
fn clamped_limits_both_ends() {
    let sel = DocSelection::new(40, 2).clamped(10);
    assert_eq!(sel, DocSelection::new(10, 2));
}
