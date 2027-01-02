// krono_core 的 search 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/search.rs (mod tests)

use super::*;

#[test]
fn parses_operators_quotes_and_terms() {
    let q = parse_search_query(r#"tag:#Work status:doing path:"proj/a b" дизайн архитектура"#);
    assert_eq!(q.tags, vec!["work"]);
    assert_eq!(q.statuses, vec!["in_progress"]);
    assert_eq!(q.paths, vec!["proj/a b"]);
    assert_eq!(q.terms, vec!["дизайн", "архитектура"]);
    assert!(q.has_filters());
    assert!(!q.is_empty());
}

#[test]
fn handles_empty_operators_and_unclosed_quotes() {
    let q = parse_search_query(r#"tag: status: path:"unclosed folder"#);
    assert!(q.tags.is_empty());
    assert!(q.statuses.is_empty());
    assert_eq!(q.paths, vec!["unclosed folder"]);
    assert!(q.terms.is_empty());
}

#[test]
fn highlights_cyrillic_and_merged_spans_safely() {
    let parts = highlight_snippet(
        "Быстрый Нативный редактор ЗАМЕТОК",
        &["натив".to_string(), "заметок".to_string()],
    );
    assert_eq!(
        parts,
        vec![
            SnippetPart {
                text: "Быстрый ".into(),
                highlighted: false,
            },
            SnippetPart {
                text: "Натив".into(),
                highlighted: true,
            },
            SnippetPart {
                text: "ный редактор ".into(),
                highlighted: false,
            },
            SnippetPart {
                text: "ЗАМЕТОК".into(),
                highlighted: true,
            },
        ]
    );
}

#[test]
fn highlights_unicode_case_expansion_without_panic() {
    // 'İ' (U+0130) lowercases to "i\u{307}" (different UTF-8 byte length)
    let parts = highlight_snippet("İstanbul note", &["note".to_string()]);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].text, "İstanbul ");
    assert!(!parts[0].highlighted);
    assert_eq!(parts[1].text, "note");
    assert!(parts[1].highlighted);
}

#[test]
fn parse_search_query_supports_hash_shorthand() {
    let q = parse_search_query("#Кино tag:Работа заметка");
    assert_eq!(q.tags, vec!["кино", "работа"]);
    assert_eq!(q.terms, vec!["заметка"]);
}

#[test]
fn suggest_tags_ranks_cyrillic_latin_empty_boundary_and_fuzzy() {
    let tags = vec![
        ("кинотека".to_string(), 5),
        ("Кино".to_string(), 12),
        ("архив-кино".to_string(), 9),
        ("микино".to_string(), 20),
        ("weekly-review".to_string(), 14),
        ("work".to_string(), 30),
        ("review-weekly".to_string(), 4),
    ];

    // Empty prefix -> sorted by count DESC
    let top = suggest_tags("", &tags, 3);
    assert_eq!(
        top.iter().map(|t| t.tag.as_str()).collect::<Vec<_>>(),
        vec!["work", "микино", "weekly-review"]
    );

    // Cyrillic mixed-case: exact -> prefix -> segment boundary -> substring
    let cyr = suggest_tags("КИНО", &tags, 10);
    assert_eq!(
        cyr.iter()
            .map(|t| (t.tag.as_str(), t.match_tier))
            .collect::<Vec<_>>(),
        vec![
            ("Кино", 0),
            ("кинотека", 1),
            ("архив-кино", 2),
            ("микино", 2),
        ]
    );

    // Fuzzy subsequence: wr -> weekly-review (work has higher count so check weekly-review ahead of review-weekly)
    let fuzzy = suggest_tags("wrev", &tags, 5);
    assert_eq!(fuzzy[0].tag, "weekly-review");
    assert_eq!(fuzzy[0].match_tier, 3);
    let fuzzy_wr = suggest_tags(
        "wr",
        &[
            ("weekly-review".to_string(), 14),
            ("review-weekly".to_string(), 20),
        ],
        5,
    );
    assert_eq!(fuzzy_wr.len(), 1);
    assert_eq!(fuzzy_wr[0].tag, "weekly-review");
}

#[test]
fn active_tag_token_detects_and_replaces_preserving_rest_of_query() {
    let input = "tag:кр фикс";
    let tok = find_active_tag_token(input, 6).expect("token at cursor");
    assert_eq!(tok.query, "кр");
    let (replaced, cursor) = replace_active_tag_token(input, &tok, "krono");
    assert_eq!(replaced, "tag:krono фикс");
    assert_eq!(cursor, "tag:krono".chars().count());

    let tail = "задача #нед";
    let tok2 = find_active_tag_token(tail, tail.chars().count()).expect("hash token");
    assert_eq!(tok2.query, "нед");
    let (replaced2, cursor2) = replace_active_tag_token(tail, &tok2, "неделя");
    assert_eq!(replaced2, "задача #неделя ");
    assert_eq!(cursor2, replaced2.chars().count());
}

#[test]
fn search_filters_match_paths_tags_and_status_aliases() {
    assert!(matches_path_filters(
        "Work/Дорожная карта.md",
        &["work".into(), "карта".into()]
    ));
    assert!(!matches_path_filters("daily/2026.md", &["work".into()]));

    let tags = vec!["Кино".to_string(), "weekly-review".to_string()];
    assert!(matches_tag_filters(&tags, &["кино".into()], true));
    assert!(!matches_tag_filters(&tags, &["weekly".into()], true));
    assert!(matches_tag_filters(&tags, &["weekly".into()], false));

    assert!(matches_status_filters(
        Some("in_progress"),
        &["в работе".into()]
    ));
    assert!(matches_status_filters(
        Some("doing"),
        &["in_progress".into()]
    ));
    assert!(!matches_status_filters(None, &["todo".into()]));
    assert!(matches_status_filters(None, &[]));
}

#[test]
fn build_fts5_match_expr_sanitizes_quotes_punctuation_and_cyrillic() {
    assert_eq!(
        build_fts5_match_expr(&["\"Привет\":".into(), "мир?".into()]).as_deref(),
        Some("\"Привет\"* AND \"мир\"*")
    );
    assert_eq!(build_fts5_match_expr(&["???".into(), "\"\"".into()]), None);
}
