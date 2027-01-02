// krono_core 的 markdown 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/markdown.rs (mod tests)

use super::*;

#[test]
fn extracts_wikilinks_with_aliases_and_skips_code_blocks() {
    let body = "See [[Architecture]] and [[Roadmap|Q4 Plan]].\n```rust\nlet x = \"[[Ignored]]\";\n```\nBack to [[Welcome]].";
    let links = extract_wikilinks(body);
    assert_eq!(links.len(), 3);
    assert_eq!(links[0].target, "Architecture");
    assert_eq!(links[0].alias, None);
    assert_eq!(links[1].target, "Roadmap");
    assert_eq!(links[1].alias.as_deref(), Some("Q4 Plan"));
    assert_eq!(links[2].target, "Welcome");
}

#[test]
fn extracts_headings_and_skips_code_comments() {
    let body = "# Title\n```python\n# not a heading\n```\n## Section\n### Sub ###";
    let headings = extract_headings(body);
    assert_eq!(
        headings,
        vec![
            Heading {
                level: 1,
                text: "Title".into(),
                line: 0
            },
            Heading {
                level: 2,
                text: "Section".into(),
                line: 4
            },
            Heading {
                level: 3,
                text: "Sub".into(),
                line: 5
            },
        ]
    );
}

#[test]
fn produces_clean_excerpt() {
    let body = "# Hello\n\nThis is **bold** and [[Linked Note]] with `code`.";
    assert_eq!(
        plain_excerpt(body, 100),
        "Hello This is bold and Linked Note with code."
    );
}

#[test]
fn rewrites_wikilinks_skipping_code_blocks_and_inline_code() {
    let body = "See [[Дорожная карта]] and [[дорожная карта|План]].\nKeep `[[Дорожная карта]]` in inline code.\n```md\n[[Дорожная карта]]\n```\nAlso [[old/road]] stays.";
    let (updated, count) =
        rewrite_wikilinks(body, &["Дорожная карта", "projects/roadmap"], "Карта v2");
    assert_eq!(count, 2);
    assert!(updated.contains("See [[Карта v2]] and [[Карта v2|План]]."));
    assert!(updated.contains("Keep `[[Дорожная карта]]` in inline code."));
    assert!(updated.contains("```md\n[[Дорожная карта]]\n```"));
    assert!(updated.contains("Also [[old/road]] stays."));
}

#[test]
fn extracts_embedded_boards_ignoring_code_and_images() {
    let body = "Text\n![[assets/a.png]]\n![[projects/tasks.board.json]]\n```md\n![[ignored/test.board.json]]\n```\n![[projects/tasks.board.json|Sprint]]\n";
    let boards = extract_embedded_boards(body);
    assert_eq!(boards, vec!["projects/tasks.board.json".to_string()]);
    let links = extract_wikilinks(body);
    assert!(links
        .iter()
        .any(|l| l.target == "projects/tasks.board.json"));
}

#[test]
fn parses_inline_task_meta_and_extracts_or_removes_nth_task() {
    let today = crate::daily::SimpleDate::from_ymd(2026, 11, 20).unwrap();
    let meta = parse_inline_task_meta("Сверстать Canvas #ui @tomorrow !high", today);
    assert_eq!(meta.due_date.as_deref(), Some("2026-11-21"));
    assert_eq!(meta.priority, Some(TaskPriority::High));
    assert_eq!(meta.tags, vec!["ui".to_string()]);
    assert_eq!(meta.clean_text, "Сверстать Canvas #ui");

    let meta_explicit = parse_inline_task_meta("Релиз @2026-12-01 !med", today);
    assert_eq!(meta_explicit.due_date.as_deref(), Some("2026-12-01"));
    assert_eq!(meta_explicit.priority, Some(TaskPriority::Medium));
    assert_eq!(meta_explicit.clean_text, "Релиз");

    let body = "## Plan\n```md\n- [ ] Fake inside fence\n```\n- [ ] First task @today !low\n- [x] Second task\n";
    assert_eq!(
        extract_nth_task_line(body, 0).as_deref(),
        Some("First task @today !low")
    );
    assert_eq!(
        extract_nth_task_line(body, 1).as_deref(),
        Some("Second task")
    );
    let stripped = remove_nth_task_line(body, 0).unwrap();
    assert!(!stripped.contains("First task"));
    assert!(stripped.contains("Fake inside fence"));
    assert!(stripped.contains("- [x] Second task"));
}

#[test]
fn card_preview_strips_frontmatter_headings_and_fences() {
    let md = "---\ntitle: Spec\ntags: ui\n---\n# Main Heading\n## Subheading\n```rust\nlet x = 1;\n```\nFirst **meaningful** line with [[Target|Alias]]\n- [ ] Second [link](https://example.com) line\nThird ignored line\n";
    assert_eq!(
        card_preview_excerpt(md, 2, 80),
        "First meaningful line with Alias\nSecond link line"
    );

    let only_headers = "---\ntitle: Empty\n---\n# Title\n## Section\n";
    assert_eq!(card_preview_excerpt(only_headers, 2, 80), "");
}

#[test]
fn transclusion_parses_embeds_and_guards_cycles_and_depth() {
    let md = "Intro\n\n![[Архитектура]]\n![[Folder/Spec|Спека]]\n![[assets/pic.png]]\n![[proj/b.board.json]]\n```\n![[Ignored]]\n```\n";
    let embeds = extract_note_transclusions(md);
    assert_eq!(
        embeds,
        vec![
            EmbedRef {
                target: "Архитектура".to_string(),
                alias: None,
            },
            EmbedRef {
                target: "Folder/Spec".to_string(),
                alias: Some("Спека".to_string()),
            },
        ]
    );

    let mut visited = std::collections::HashSet::new();
    visited.insert("notes/a.md".to_string());
    assert_eq!(
        check_transclusion_guard("notes/A.md", &visited, 1),
        TransclusionGuard::Cycle
    );
    assert_eq!(
        check_transclusion_guard("notes/b.md", &visited, 1),
        TransclusionGuard::Allowed
    );
    assert_eq!(
        check_transclusion_guard("notes/b.md", &visited, MAX_TRANSCLUSION_DEPTH),
        TransclusionGuard::MaxDepth
    );
}

#[test]
fn extract_wikilinks_skips_inline_code_spans() {
    let md = "Real [[Alpha]] and inline `[[CodeIgnored]]` and ``[[AlsoIgnored]]`` and [[Beta|B]].";
    let links = extract_wikilinks(md);
    let targets: Vec<_> = links.iter().map(|l| l.target.as_str()).collect();
    assert_eq!(targets, vec!["Alpha", "Beta"]);
}
