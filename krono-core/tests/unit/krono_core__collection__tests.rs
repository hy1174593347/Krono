// krono_core 的 collection 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from krono-core/src/collection.rs (mod tests)

use super::*;

#[test]
fn board_and_table_json_roundtrip_is_deterministic() {
    let mut board = CollectionDoc::new_board("Контент-план YouTube", true);
    let r1 = board.add_record("Выпуск 1: Rust GUI", Some(("stage", "opt_idea")), 100);
    let r2 = board.add_record("Выпуск 2: SQLite Sync", Some(("stage", "opt_work")), 200);
    board.records[0].description = "Опора на [[Architecture]].".into();
    board.records[0]
        .values
        .insert("note_link".into(), FieldValue::Text("Architecture".into()));
    board.records[1].checklist.push(ChecklistItem {
        text: "Снять интро".into(),
        done: true,
    });

    let json1 = board.serialize_pretty().unwrap();
    let parsed = CollectionDoc::parse(&json1, "Fallback", CollectionViewKind::Board).unwrap();
    let json2 = parsed.serialize_pretty().unwrap();
    assert_eq!(json1, json2);
    assert_eq!(parsed.records.len(), 2);
    assert_eq!(parsed.records[0].id, r1);
    assert_eq!(parsed.records[1].id, r2);
}

#[test]
fn move_record_reorders_cleanly_and_updates_links() {
    let mut board = CollectionDoc::new_board("Sprint", false);
    let a = board.add_record("Task A", Some(("stage", "opt_idea")), 10);
    let b = board.add_record("Task B", Some(("stage", "opt_work")), 20);
    let c = board.add_record("Task C", Some(("stage", "opt_work")), 30);

    board.move_record_to_group(&a, "stage", "opt_work", Some(&b));
    let mut work_cards: Vec<&RecordItem> = board
        .records
        .iter()
        .filter(|r| r.values.get("stage").map(FieldValue::as_text).as_deref() == Some("opt_work"))
        .collect();
    work_cards.sort_by_key(|r| r.order);
    let order_ids: Vec<&str> = work_cards.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(order_ids, vec![a.as_str(), b.as_str(), c.as_str()]);

    if let Some(rec) = board.records.iter_mut().find(|r| r.id == b) {
        rec.description = "See [[Old Spec]] and [[Old Spec|Spec]].".into();
        rec.values
            .insert("note_link".into(), FieldValue::Text("Old Spec".into()));
    }
    let links = board.extract_note_links();
    assert!(links.iter().any(|(t, _)| t == "Old Spec"));

    let rewritten = board.rewrite_note_links(&["Old Spec", "old-spec"], "New Spec");
    assert_eq!(rewritten, 3);
    let b_rec = board.records.iter().find(|r| r.id == b).unwrap();
    assert_eq!(b_rec.description, "See [[New Spec]] and [[New Spec|Spec]].");
    assert_eq!(b_rec.values.get("note_link").unwrap().as_text(), "New Spec");
}

#[test]
fn ensure_group_column_upgrades_selectless_table() {
    let mut table = CollectionDoc::new_table("Expenses", false);
    table.remove_column("status");
    assert!(table.effective_group_column_id().is_none());
    let rec_id = table.add_record("Rent", None, 50);
    let col_id = table.ensure_group_column(false);
    assert_eq!(table.effective_group_column_id(), Some(col_id.as_str()));
    let rec = table.records.iter().find(|r| r.id == rec_id).unwrap();
    assert!(rec.values.contains_key(&col_id));
}

#[test]
fn builds_curated_board_and_table_presets() {
    for pid in ["kanban", "content", "sprint", "blank"] {
        let b = CollectionDoc::new_board_preset("Board", pid, true);
        assert_eq!(b.default_view, CollectionViewKind::Board);
        assert!(b.effective_group_column_id().is_some());
        assert!(!b.serialize_pretty().unwrap().is_empty());
    }
    for pid in ["general", "subscriptions", "reading", "crm"] {
        let t = CollectionDoc::new_table_preset("Table", pid, false);
        assert_eq!(t.default_view, CollectionViewKind::Table);
        assert!(t.columns.len() >= 4);
        assert!(!t.serialize_pretty().unwrap().is_empty());
    }
}

#[test]
fn shifts_record_up_and_down_within_same_group() {
    let mut board = CollectionDoc::new_board("Sprint", false);
    let a = board.add_record("Task A", Some(("stage", "opt_idea")), 10);
    let b = board.add_record("Task B", Some(("stage", "opt_idea")), 20);
    let c = board.add_record("Task C", Some(("stage", "opt_idea")), 30);

    // Moving first item up or last item down is a no-op
    assert!(!board.shift_record_in_group(&a, "stage", -1));
    assert!(!board.shift_record_in_group(&c, "stage", 1));

    // Move C up once -> [A, C, B]
    assert!(board.shift_record_in_group(&c, "stage", -1));
    let ordered = |doc: &CollectionDoc| -> Vec<String> {
        let mut v: Vec<&RecordItem> = doc.records.iter().collect();
        v.sort_by_key(|r| (r.order, r.created_at));
        v.into_iter().map(|r| r.id.clone()).collect()
    };
    assert_eq!(ordered(&board), vec![a.clone(), c.clone(), b.clone()]);

    // Move A down once -> [C, A, B]
    assert!(board.shift_record_in_group(&a, "stage", 1));
    assert_eq!(ordered(&board), vec![c, a, b]);
}

#[test]
fn filters_records_by_date_presets_tags_and_saved_views() {
    let mut board = CollectionDoc::new_board("Sprint", true);
    let r_over = board.add_record("Overdue item", None, 1);
    let r_today = board.add_record("Today item", None, 2);
    let r_week = board.add_record("Week item", None, 3);
    let r_nodate = board.add_record("No date item", None, 4);

    let today = SimpleDate::from_ymd(2026, 11, 20).unwrap();
    for (rid, date_str, prio, tag) in [
        (&r_over, Some("2026-11-18"), "prio_high", "ops"),
        (&r_today, Some("2026-11-20"), "prio_med", "ui"),
        (&r_week, Some("2026-11-25"), "prio_low", "ui"),
        (&r_nodate, None, "prio_low", "ops"),
    ] {
        let rec = board.records.iter_mut().find(|r| r.id == *rid).unwrap();
        rec.values
            .insert("priority".into(), FieldValue::Text(prio.into()));
        rec.tags.push(tag.into());
        if let Some(ds) = date_str {
            rec.values.insert("due".into(), FieldValue::Text(ds.into()));
        }
    }
    board.saved_views.push(SavedCollectionView {
        id: "v1".into(),
        name: "Срочные UI".into(),
        view_kind: CollectionViewKind::Board,
        date_preset: DateFilterPreset::Next7Days,
        tag: Some("ui".into()),
        ..Default::default()
    });

    let json = board.serialize_pretty().unwrap();
    let reparsed = CollectionDoc::parse(&json, "Sprint", CollectionViewKind::Board).unwrap();
    assert_eq!(reparsed.saved_views.len(), 1);
    assert_eq!(reparsed.saved_views[0].name, "Срочные UI");

    let count_matching =
        |preset: DateFilterPreset, tag: Option<&str>, sel: Option<(&str, &str)>| {
            reparsed
                .records
                .iter()
                .filter(|r| {
                    record_matches_smart_filter(r, &reparsed.columns, "", preset, tag, sel, today)
                })
                .count()
        };
    assert_eq!(count_matching(DateFilterPreset::Overdue, None, None), 1);
    assert_eq!(count_matching(DateFilterPreset::Today, None, None), 1);
    assert_eq!(count_matching(DateFilterPreset::Next7Days, None, None), 2);
    assert_eq!(count_matching(DateFilterPreset::NoDate, None, None), 1);
    assert_eq!(
        count_matching(DateFilterPreset::Next7Days, Some("ui"), None),
        2
    );
    assert_eq!(
        count_matching(DateFilterPreset::All, None, Some(("priority", "prio_high"))),
        1
    );
}

#[test]
fn sorts_records_by_priority_date_and_title_with_empty_last() {
    let board = CollectionDoc::new_board("Test", true);
    let mut r_low = RecordItem {
        id: "rec_1".into(),
        title: "Beta".into(),
        ..Default::default()
    };
    r_low
        .values
        .insert("priority".into(), FieldValue::Text("prio_low".into()));
    r_low
        .values
        .insert("due".into(), FieldValue::Text("2026-11-30".into()));

    let mut r_high = RecordItem {
        id: "rec_2".into(),
        title: "Alpha".into(),
        ..Default::default()
    };
    r_high
        .values
        .insert("priority".into(), FieldValue::Text("prio_high".into()));

    let mut r_none = RecordItem {
        id: "rec_3".into(),
        title: "Gamma".into(),
        ..Default::default()
    };
    r_none
        .values
        .insert("due".into(), FieldValue::Text("2026-11-20".into()));

    let mut list = [r_low.clone(), r_none.clone(), r_high.clone()];
    list.sort_by(|a, b| compare_records(a, b, "priority", SortDirection::Asc, &board.columns));
    assert_eq!(
        list.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        vec!["rec_2", "rec_1", "rec_3"]
    );

    list.sort_by(|a, b| compare_records(a, b, "due", SortDirection::Asc, &board.columns));
    assert_eq!(
        list.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        vec!["rec_3", "rec_1", "rec_2"]
    );

    list.sort_by(|a, b| compare_records(a, b, "due", SortDirection::Desc, &board.columns));
    assert_eq!(
        list.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        vec!["rec_1", "rec_3", "rec_2"]
    );
}

#[test]
fn vocabulary_preset_and_dynamic_due_filter() {
    let mut doc = CollectionDoc::new_table_preset("English Vocab", "vocabulary", true);
    assert_eq!(doc.saved_views.len(), 2);
    assert_eq!(
        doc.saved_views[0].date_preset,
        DateFilterPreset::DueTodayOrOverdue
    );

    let r_due = doc.add_record("resilient", Some(("level", "lvl_review")), 2);
    if let Some(rec) = doc.records.iter_mut().find(|r| r.id == r_due) {
        rec.values
            .insert("next_review".into(), FieldValue::Text("2026-11-20".into()));
    }
    let r_today = doc.add_record("ephemeral", Some(("level", "lvl_new")), 3);
    if let Some(rec) = doc.records.iter_mut().find(|r| r.id == r_today) {
        rec.values
            .insert("next_review".into(), FieldValue::Text("2026-11-21".into()));
    }
    let r_future = doc.add_record("pragmatic", Some(("level", "lvl_done")), 4);
    if let Some(rec) = doc.records.iter_mut().find(|r| r.id == r_future) {
        rec.values
            .insert("next_review".into(), FieldValue::Text("2026-11-25".into()));
    }

    let today = SimpleDate::from_ymd(2026, 11, 21).unwrap();
    let due_titles: Vec<&str> = doc
        .records
        .iter()
        .filter(|r| {
            record_matches_smart_filter(
                r,
                &doc.columns,
                "",
                DateFilterPreset::DueTodayOrOverdue,
                None,
                None,
                today,
            )
        })
        .map(|r| r.title.as_str())
        .collect();
    assert_eq!(due_titles, vec!["resilient", "ephemeral"]);
}

#[test]
fn gallery_view_and_min_number_filter_roundtrip() {
    let legacy_json = r#"{"id":"v1","name":"Old","view_kind":"board"}"#;
    let legacy: SavedCollectionView = serde_json::from_str(legacy_json).unwrap();
    assert_eq!(legacy.view_kind, CollectionViewKind::Board);
    assert_eq!(legacy.min_number_col_id, None);
    assert_eq!(legacy.min_number, None);

    let fav = SavedCollectionView {
        id: "fav".into(),
        name: "8+".into(),
        view_kind: CollectionViewKind::Gallery,
        min_number_col_id: Some("rating".into()),
        min_number: Some(8),
        ..Default::default()
    };
    let encoded = serde_json::to_string(&fav).unwrap();
    assert!(encoded.contains("\"gallery\""));
    let decoded: SavedCollectionView = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, fav);

    let mut r_ok = RecordItem {
        id: "1".into(),
        title: "A".into(),
        ..Default::default()
    };
    r_ok.values.insert("rating".into(), FieldValue::Number(8.0));
    let mut r_low = RecordItem {
        id: "2".into(),
        title: "B".into(),
        ..Default::default()
    };
    r_low
        .values
        .insert("rating".into(), FieldValue::Number(7.9));
    let r_empty = RecordItem {
        id: "3".into(),
        title: "C".into(),
        ..Default::default()
    };

    assert!(record_matches_min_number(&r_ok, Some(("rating", 8))));
    assert!(!record_matches_min_number(&r_low, Some(("rating", 8))));
    assert!(!record_matches_min_number(&r_empty, Some(("rating", 8))));
    assert!(record_matches_min_number(&r_empty, None));
}

#[test]
fn media_library_preset_schema_and_views() {
    let mut doc = CollectionDoc::new_table_preset("Кинотека", "media_library", true);
    assert_eq!(doc.default_view, CollectionViewKind::Gallery);
    assert_eq!(doc.columns.len(), 11);
    assert_eq!(doc.saved_views.len(), 3);
    let fav = &doc.saved_views[2];
    assert_eq!(fav.min_number_col_id.as_deref(), Some("rating"));
    assert_eq!(fav.min_number, Some(8));

    let r_low = doc.add_record("Film Low", Some(("status", "watched")), 2);
    if let Some(rec) = doc.records.iter_mut().find(|r| r.id == r_low) {
        rec.values.insert("rating".into(), FieldValue::Number(7.0));
    }
    let matches: Vec<&str> = doc
        .records
        .iter()
        .filter(|r| record_matches_min_number(r, Some(("rating", 8))))
        .map(|r| r.title.as_str())
        .collect();
    assert_eq!(matches, vec!["Интерстеллар"]);
}

#[test]
fn normalizes_genres_and_localizes_media_library() {
    assert_eq!(normalize_genre_label("Drama", true), "Драма");
    assert_eq!(normalize_genre_label(" драма ", true), "Драма");
    assert_eq!(normalize_genre_label("Sci-Fi", true), "Фантастика");
    assert_eq!(normalize_genre_label("Драма", false), "Drama");

    let mut doc = CollectionDoc::new_table_preset("Media Library", "media_library", false);
    if let Some(rec) = doc.records.first_mut() {
        rec.values.insert(
            "genres".into(),
            FieldValue::Text("Drama, драма, Sci-Fi".into()),
        );
    }
    assert!(doc.localize_media_library_in_place(true, false));
    assert_eq!(doc.title, "Кинотека");
    assert_eq!(doc.saved_views[0].name, "Хочу посмотреть");
    assert_eq!(doc.saved_views[2].name, "Избранное (8+)");
    assert_eq!(
        doc.records[0]
            .values
            .get("genres")
            .map(FieldValue::as_text)
            .as_deref(),
        Some("Драма, Фантастика")
    );

    assert!(doc.localize_media_library_in_place(false, false));
    assert_eq!(doc.title, "Media Library");
    assert_eq!(doc.saved_views[0].name, "Watchlist");
    assert_eq!(doc.saved_views[2].name, "Favorites (8+)");
    assert_eq!(
        doc.records[0]
            .values
            .get("genres")
            .map(FieldValue::as_text)
            .as_deref(),
        Some("Drama, Sci-Fi")
    );

    assert!(doc.localize_media_library_in_place(false, true));
    assert_eq!(doc.title, "媒体库");
    assert_eq!(doc.saved_views[0].name, "想看");
    assert_eq!(doc.saved_views[2].name, "收藏（8+）");
    let mt_col = doc.columns.iter().find(|c| c.id == "media_type").unwrap();
    assert_eq!(mt_col.name, "类别");
    let movie_opt = mt_col.options.iter().find(|o| o.id == "movie").unwrap();
    assert_eq!(movie_opt.label, "电影");
    let status_col = doc.columns.iter().find(|c| c.id == "status").unwrap();
    assert_eq!(status_col.name, "状态");
    let watched_opt = status_col
        .options
        .iter()
        .find(|o| o.id == "watched")
        .unwrap();
    assert_eq!(watched_opt.label, "看过");
}

#[test]
fn parse_whitespace_only_returns_default_doc_with_fallback_view() {
    let doc = CollectionDoc::parse("   ", "My Board", CollectionViewKind::Board).unwrap();
    assert_eq!(doc.title, "My Board");
    assert_eq!(doc.default_view, CollectionViewKind::Board);
}

#[test]
fn record_matches_smart_filter_handles_cyrillic_tags_case_insensitively() {
    let rec = RecordItem {
        id: "r1".into(),
        title: "Задача".into(),
        tags: vec!["Работа".into()],
        ..Default::default()
    };
    let cols: Vec<ColumnDef> = Vec::new();
    let today = SimpleDate {
        year: 2026,
        month: 12,
        day: 6,
    };
    assert!(record_matches_smart_filter(
        &rec,
        &cols,
        "",
        DateFilterPreset::All,
        Some("работа"),
        None,
        today,
    ));
    assert!(record_matches_smart_filter(
        &rec,
        &cols,
        "",
        DateFilterPreset::All,
        Some("РАБОТА"),
        None,
        today,
    ));
    assert!(!record_matches_smart_filter(
        &rec,
        &cols,
        "",
        DateFilterPreset::All,
        Some("учёба"),
        None,
        today,
    ));
}
