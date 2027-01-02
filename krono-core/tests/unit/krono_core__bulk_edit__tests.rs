// krono_core 的 bulk_edit 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/bulk_edit.rs (mod tests)

use super::*;
use crate::collection::RecordItem;

#[test]
fn find_replace_case_insensitive_cyrillic_and_utf8_safe() {
    let src = "Привет Мир, тихой заметки! İstanbul мир";
    let (out, count) = apply_find_replace(src, "мир", "свет", false);
    assert_eq!(count, 2);
    assert_eq!(out, "Привет свет, тихой заметки! İstanbul свет");

    let (out2, count2) = apply_find_replace("Мир и мирный путь", "мир", "дом", false);
    assert_eq!(count2, 2);
    assert_eq!(out2, "дом и домный путь");
}

#[test]
fn find_replace_preview_tracks_lines_and_counts() {
    let prev = preview_find_replace("a.md", "one\ntwo one\nthree", "one", "1", true).unwrap();
    assert_eq!(prev.match_count, 2);
    assert_eq!(prev.lines.len(), 2);
    assert_eq!(prev.lines[0].line_no, 1);
    assert_eq!(prev.lines[1].after, "two 1");
}

#[test]
fn tag_rename_respects_boundaries_frontmatter_and_code_blocks() {
    let md = "\
---
title: Test
tags: [work, extra]
---

План #work и #workout, а также `inline #work` и `#work`.

```rust
let s = \"#work\";
```

Ещё одна строка #Work.";

    let (updated, count) = rename_tag_in_markdown(md, "#work", "job");
    assert_eq!(count, 3);
    assert!(updated.contains("tags: [job, extra]"));
    assert!(updated.contains("План #job и #workout"));
    assert!(updated.contains("`inline #work`"));
    assert!(updated.contains("let s = \"#work\";"));
    assert!(updated.contains("Ещё одна строка #job."));
}

#[test]
fn tag_rename_deduplicates_multiline_frontmatter() {
    let md = "\
---
title: Dup
tags:
  - work
  - job
---

Body #work";
    let (updated, count) = rename_tag_in_markdown(md, "work", "job");
    assert_eq!(count, 2);
    assert!(!updated.contains("  - work"));
    assert_eq!(updated.matches("  - job").count(), 1);
    assert!(updated.contains("Body #job"));
}

#[test]
fn tag_rename_in_collection_updates_and_dedups() {
    let mut doc = CollectionDoc::default();
    doc.records.push(RecordItem {
        id: "1".into(),
        title: "Task".into(),
        tags: vec!["work".into(), "job".into()],
        ..Default::default()
    });
    let changed = rename_tag_in_collection(&mut doc, "work", "job");
    assert_eq!(changed, 1);
    assert_eq!(doc.records[0].tags, vec!["job"]);
}

#[test]
fn apply_find_replace_handles_combining_dot_and_turkish_i_without_panic() {
    let (out, count) = apply_find_replace("\u{0307}İi", "\u{0307}i", "X", false);
    assert_eq!((out, count), ("Xi".to_string(), 1));
}
