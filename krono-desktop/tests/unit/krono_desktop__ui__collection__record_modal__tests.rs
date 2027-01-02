// krono_desktop 的 ui__collection__record_modal 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/collection/record_modal.rs (mod tests)

use super::*;
use krono_core::collection::CollectionDoc;

#[test]
fn resolve_record_linked_note_path_finds_linked_note_and_ignores_empty() {
    let cols = vec![ColumnDef {
        id: "note".into(),
        name: "Заметка".into(),
        col_type: ColumnType::NoteLink,
        options: Vec::new(),
        width: 140.0,
    }];
    let mut doc = CollectionDoc::default();
    let id = doc.add_record("Прайм-тайм", None, 1);
    let notes = vec![NoteMeta {
        path: "кинотека/рецензии/прайм-тайм-рецензия.md".into(),
        title: "Прайм-тайм — рецензия".into(),
        status: None,
        tags: Vec::new(),
        excerpt: String::new(),
        modified: 0,
        word_count: 0,
        pinned: false,
        board_order: 0,
    }];

    assert_eq!(
        resolve_record_linked_note_path(&cols, &doc.records[0], &notes),
        None
    );

    let rec = doc.records.iter_mut().find(|r| r.id == id).unwrap();
    rec.values.insert(
        "note".into(),
        FieldValue::Text("[[кинотека/рецензии/прайм-тайм-рецензия.md]]".into()),
    );
    assert_eq!(
        resolve_record_linked_note_path(&cols, rec, &notes),
        Some("кинотека/рецензии/прайм-тайм-рецензия.md".to_string())
    );
}
