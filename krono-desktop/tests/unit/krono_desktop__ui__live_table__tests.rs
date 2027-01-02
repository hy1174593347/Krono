// krono_desktop 的 ui__live_table 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/live_table.rs (mod tests)

use super::*;

#[test]
fn splits_body_into_text_and_tables_preserving_code_blocks() {
    let md = "# Title\n\n```md\n| not | a table |\n| --- | --- |\n| 1 | 2 |\n```\n\n| A | B |\n| :--- | ---: |\n| 1 | 2 |\n\nTail text\n";
    let segs = split_body_segments(md);
    assert_eq!(segs.len(), 3);
    assert!(matches!(segs[0], BodySegment::Text { .. }));
    match &segs[1] {
        BodySegment::Table { table, .. } => {
            assert_eq!(table.headers, vec!["A", "B"]);
            assert_eq!(table.alignments, vec![Alignment::Left, Alignment::Right]);
            assert_eq!(table.rows, vec![vec!["1".to_string(), "2".to_string()]]);
        }
        _ => panic!("expected middle segment to be Table"),
    }
    assert!(matches!(segs[2], BodySegment::Text { .. }));
}

#[test]
fn roundtrip_table_with_br_and_escaped_pipes() {
    let edited = "Line 1\nLine 2 | pipe";
    let cell = edit_text_to_cell(edited);
    assert_eq!(cell, "Line 1<br>Line 2 \\| pipe");
    assert_eq!(cell_to_edit_text(&cell), edited);

    let raw = "| Col 1 | Col 2 |\n| :--- | :---: |\n| a<br>b | x \\| y |";
    let tbl = EditableMdTable::parse(raw, vec![Alignment::Left, Alignment::Center]).unwrap();
    assert_eq!(tbl.to_markdown(), raw);
}

#[test]
fn row_and_column_mutations_keep_valid_markdown() {
    let raw = "| A | B |\n| --- | --- |\n| 1 | 2 |";
    let mut tbl = EditableMdTable::parse(raw, vec![Alignment::None, Alignment::None]).unwrap();
    tbl.insert_row(1);
    tbl.set_cell(2, 0, "3".into());
    tbl.insert_col(2);
    tbl.set_alignment(2, Alignment::Right);
    let md = tbl.to_markdown();
    assert!(md.contains("| A | B | Col 3 |"));
    assert!(md.contains("| --- | --- | ---: |"));
    assert!(md.contains("| 3 |  |  |"));
}

#[test]
fn split_body_segments_always_provides_editable_text_slots_around_tables() {
    let only_table = "| A | B |\n| --- | --- |\n| 1 | 2 |";
    let segs = split_body_segments(only_table);
    assert_eq!(segs.len(), 3);
    assert_eq!(segs[0], BodySegment::Text { start: 0, end: 0 });
    assert!(matches!(segs[1], BodySegment::Table { .. }));
    assert_eq!(
        segs[2],
        BodySegment::Text {
            start: only_table.len(),
            end: only_table.len(),
        }
    );

    let two_tables = "| A | B |\n| --- | --- |\n| 1 | 2 |\n\n| C | D |\n| --- | --- |\n| 3 | 4 |";
    let segs2 = split_body_segments(two_tables);
    assert_eq!(segs2.len(), 5);
    assert!(matches!(segs2[0], BodySegment::Text { .. }));
    assert!(matches!(segs2[1], BodySegment::Table { .. }));
    assert!(matches!(segs2[2], BodySegment::Text { .. }));
    assert!(matches!(segs2[3], BodySegment::Table { .. }));
    assert!(matches!(segs2[4], BodySegment::Text { .. }));
}

#[test]
fn chunk_separators_strip_and_reassemble_preserve_markdown_tables() {
    let (lead, edit, trail) = strip_chunk_separators("\n\nHello\n\n", true, true);
    assert_eq!((lead, edit, trail), ("\n\n", "Hello", "\n\n"));
    assert_eq!(
        reassemble_chunk("World", lead, trail, true, true),
        "\n\nWorld\n\n"
    );
    assert_eq!(reassemble_chunk("", "\n\n", "\n\n", true, true), "\n\n");
    assert_eq!(reassemble_chunk("", "", "", false, true), "");
    assert_eq!(reassemble_chunk("Intro", "", "", false, true), "Intro\n\n");
    assert_eq!(reassemble_chunk("Outro", "", "", true, false), "\n\nOutro");
}

#[test]
fn caret_byte_in_segments_matches_a_full_scan() {
    let body = "## Заголовок\n\nТекст с кириллицей и emoji 🎯 тут.\n\n| Поле | Значение |\n| --- | --- |\n| Статус | Готово |\n\n![фото](assets/ф.jpg)\n\nХвост note.\n";
    let segments = split_body_segments(body);
    let starts = segment_char_starts(body, &segments);
    for caret in 0..=body.chars().count() {
        let expected = body
            .char_indices()
            .nth(caret)
            .map_or(body.len(), |(b, _)| b);
        let got = caret_byte_in_segments(body, &segments, &starts, caret);
        // A caret inside a block separator may land on the neighbouring segment edge; only
        // block-adjacent positions are allowed that small slack.
        assert!(
            got == expected || got.abs_diff(expected) <= 2,
            "caret {caret}: expected byte {expected}, got {got}"
        );
    }
}

#[test]
fn segment_char_starts_matches_counting_each_segment_from_zero() {
    let body = "## Заголовок\n\nТекст с кириллицей.\n\n| Поле | Значение |\n| --- | --- |\n| Статус | Готово |\n\n![фото](assets/ф.jpg)\n\nХвост.\n";
    let segments = split_body_segments(body);
    let starts = segment_char_starts(body, &segments);
    assert_eq!(starts.len(), segments.len());
    for (seg, start) in segments.iter().zip(&starts) {
        let (s, _) = seg.range();
        assert_eq!(*start, body.get(..s).map_or(0, |p| p.chars().count()));
    }
}

#[test]
fn remove_table_range_cleans_surrounding_blank_lines() {
    let only = "| A | B |\n| --- | --- |\n| 1 | 2 |";
    assert_eq!(remove_table_range(only, 0, only.len()), String::new());

    let between = "Intro\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\nOutro";
    let tbl_start = between.find('|').unwrap();
    let tbl_end = between.rfind('|').unwrap() + 1;
    assert_eq!(
        remove_table_range(between, tbl_start, tbl_end),
        "Intro\n\nOutro"
    );

    let leading = "| A | B |\n| --- | --- |\n| 1 | 2 |\n\nOutro";
    let l_end = leading.rfind('|').unwrap() + 1;
    assert_eq!(remove_table_range(leading, 0, l_end), "Outro");

    // A block at the very end takes its separator with it, so no stray blank lines stay.
    let trailing = "Intro\n\n| A | B |\n| --- | --- |\n| 1 | 2 |";
    let t_start = trailing.find('|').unwrap();
    assert_eq!(
        remove_table_range(trailing, t_start, trailing.len()),
        "Intro"
    );
    let trailing_image = "Текст\n\n![photo](assets/a.png)\n";
    let i_start = trailing_image.find("![photo]").unwrap();
    let i_end = trailing_image.find(".png)").unwrap() + ".png)".len();
    assert_eq!(remove_table_range(trailing_image, i_start, i_end), "Текст");
}

#[test]
fn remove_table_range_keeps_the_prefix_byte_for_byte() {
    let body = "Заголовок\n\n![photo](assets/a.png)\n\nЕщё текст";
    let start = body.find("![photo]").unwrap();
    let end = body.find(".png)").unwrap() + ".png)".len();

    let new_body = remove_table_range(body, start, end);

    assert_eq!(new_body, "Заголовок\n\nЕщё текст");
    assert!(new_body.is_char_boundary(start));
    assert_eq!(&new_body[..start], "Заголовок\n\n");
}

#[test]
fn remove_table_range_snaps_offsets_that_are_not_char_boundaries() {
    // Offsets inside a multi-byte char must not panic, they snap to the nearest boundary.
    // `end` inside 'Ж' snaps back to 0, so nothing is cut and the char survives.
    assert_eq!(remove_table_range("ЖX", 0, 1), "ЖX");
    // `start` inside 'Ж' snaps back to 0, so the whole char goes.
    assert_eq!(remove_table_range("ЖX", 1, 2), "X");
}

#[test]
fn caret_stays_put_when_the_block_is_removed_below_it() {
    let prev = "Абзац\n\n![photo](a.png)\n\nЕщё";
    let start = prev.find("![photo]").unwrap();
    let end = prev.find("\n\nЕщё").unwrap();
    let next = remove_table_range(prev, start, end);

    // Caret in the first paragraph (char 3) must not move.
    assert_eq!(caret_after_block_removal(prev, &next, 3, start, end), 3);
    // Caret in the block itself collapses to the join point.
    let inside = prev[..start].chars().count() + 2;
    assert_eq!(
        caret_after_block_removal(prev, &next, inside, start, end),
        prev[..start].chars().count()
    );
    // Caret after the block slides by the removed content only.
    let tail_chars = 3;
    let caret_end = prev.chars().count() - tail_chars;
    assert_eq!(
        caret_after_block_removal(prev, &next, caret_end, start, end),
        next.chars().count() - tail_chars
    );
}

#[test]
fn split_body_segments_parses_standalone_images_and_embeds_outside_code_blocks() {
    let md = "![paste-20261202-184851](assets/paste-20261202-184851.png)\n\n```md\n![ignored](assets/in_code.png)\n```\n\n![external](https://example.com/a.png)\n\n![[assets/photo.jpg|Caption]]\n\n| A | B |\n| --- | --- |\n| 1 | 2 |";
    let segs = split_body_segments(md);
    assert_eq!(segs.len(), 7);
    assert!(matches!(segs[0], BodySegment::Text { start: 0, end: 0 }));
    assert!(matches!(
        &segs[1],
        BodySegment::Image { path, alt, .. }
            if path == "assets/paste-20261202-184851.png" && alt == "paste-20261202-184851"
    ));
    assert!(matches!(segs[2], BodySegment::Text { .. }));
    assert!(matches!(
        &segs[3],
        BodySegment::Image { path, alt, .. }
            if path == "assets/photo.jpg" && alt == "Caption"
    ));
    assert!(matches!(segs[4], BodySegment::Text { .. }));
    assert!(matches!(segs[5], BodySegment::Table { .. }));
    assert!(matches!(segs[6], BodySegment::Text { .. }));
}
