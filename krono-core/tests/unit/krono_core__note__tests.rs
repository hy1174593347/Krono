// krono_core 的 note 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/note.rs (mod tests)

use super::*;

#[test]
fn lossless_frontmatter_roundtrip_and_crlf() {
    let raw = "---\r\ntitle: \"Roadmap 2026\"\r\nstatus: In Progress\r\ntags: [rust, ui, Rust]\r\nauthor: Alex\r\ncreated: 2026-01-10\r\n---\r\n\r\nHello **world**\r\nLine 2";
    let doc = NoteDocument::parse(raw, "fallback");
    assert_eq!(doc.frontmatter.title, "Roadmap 2026");
    assert_eq!(doc.frontmatter.status, Some(NoteStatus::InProgress));
    assert_eq!(doc.frontmatter.tags, vec!["rust", "ui"]);
    assert_eq!(
        doc.frontmatter.extra_lines,
        vec![
            ("author".to_string(), "Alex".to_string()),
            ("created".to_string(), "2026-01-10".to_string()),
        ]
    );
    assert_eq!(doc.body, "Hello **world**\nLine 2");

    let serialized = doc.serialize();
    assert!(!serialized.contains('\r'));
    let reparsed = NoteDocument::parse(&serialized, "fallback");
    assert_eq!(reparsed.frontmatter, doc.frontmatter);
    assert_eq!(reparsed.body.trim_end(), doc.body.trim_end());
}

#[test]
fn parses_yaml_multiline_tag_list_and_missing_frontmatter() {
    let raw = "---\ntitle: List Tags\ntags:\n  - alpha\n  - beta\n---\nBody text";
    let doc = NoteDocument::parse(raw, "fallback");
    assert_eq!(doc.frontmatter.tags, vec!["alpha", "beta"]);
    assert_eq!(doc.body, "Body text");

    let plain = "# Heading\nJust markdown.";
    let doc2 = NoteDocument::parse(plain, "My Fallback");
    assert_eq!(doc2.frontmatter.title, "My Fallback");
    assert_eq!(doc2.frontmatter.status, None);
    assert_eq!(doc2.body, plain);
    assert!(!doc2.serialize().contains("status:"));
}

#[test]
fn optional_status_parses_empty_and_none() {
    assert_eq!(NoteStatus::parse_optional(""), None);
    assert_eq!(NoteStatus::parse_optional("none"), None);
    assert_eq!(NoteStatus::parse_optional("Todo"), Some(NoteStatus::Todo));
    let raw = "---\ntitle: No Stage\nstatus:\ntags: a\n---\nText";
    let doc = NoteDocument::parse(raw, "fallback");
    assert_eq!(doc.frontmatter.status, None);
}

#[test]
fn pinned_frontmatter_roundtrip() {
    let raw = "---\ntitle: Pinned Note\nstatus: Todo\ntags: daily\npinned: true\n---\nHello";
    let doc = NoteDocument::parse(raw, "fallback");
    assert!(doc.frontmatter.pinned);
    assert!(doc.frontmatter.extra_lines.is_empty());
    let out = doc.serialize();
    assert!(out.contains("pinned: true\n"));
    let reparsed = NoteDocument::parse(&out, "fallback");
    assert!(reparsed.frontmatter.pinned);

    let mut unpinned = doc;
    unpinned.frontmatter.pinned = false;
    assert!(!unpinned.serialize().contains("pinned:"));
}

#[test]
fn board_order_frontmatter_roundtrip() {
    let raw = "---\ntitle: Board Task\nstatus: Todo\ntags: work\norder: 30\n---\nDetails";
    let doc = NoteDocument::parse(raw, "fallback");
    assert_eq!(doc.frontmatter.board_order, Some(30));
    assert!(doc.frontmatter.extra_lines.is_empty());
    let out = doc.serialize();
    assert!(out.contains("order: 30\n"));
    let reparsed = NoteDocument::parse(&out, "fallback");
    assert_eq!(reparsed.frontmatter.board_order, Some(30));

    let mut cleared = doc;
    cleared.frontmatter.board_order = None;
    assert!(!cleared.serialize().contains("order:"));
}

#[test]
fn lossless_yaml_preserves_comments_nested_blocks_and_quoting() {
    let raw = "---\n# project metadata\ntitle: \"Plan: v1 #draft\"\nstatus: Todo\ntags: [core]\nmeta:\n  owner: Alice\n  items:\n    - one\n    - two\n---\nBody\n";
    let doc = NoteDocument::parse(raw, "fallback");
    assert_eq!(doc.frontmatter.title, "Plan: v1 #draft");

    let out = doc.serialize();
    assert!(out.contains("# project metadata\n"));
    assert!(out.contains("title: \"Plan: v1 #draft\"\n"));
    assert!(out.contains("meta:\n  owner: Alice\n  items:\n    - one\n    - two\n"));

    let reparsed = NoteDocument::parse(&out, "fallback");
    assert_eq!(reparsed.frontmatter, doc.frontmatter);
}
