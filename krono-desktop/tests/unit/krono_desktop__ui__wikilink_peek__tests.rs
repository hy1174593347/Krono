// krono_desktop 的 ui__wikilink_peek 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/wikilink_peek.rs (mod tests)

use super::*;
use krono_core::note::NoteStatus;
use std::fs;

fn sample_meta(path: &str, title: &str, modified: i64) -> NoteMeta {
    NoteMeta {
        path: path.to_string(),
        title: title.to_string(),
        status: Some(NoteStatus::InProgress),
        tags: vec!["rust".to_string()],
        excerpt: "Fallback excerpt".to_string(),
        modified,
        word_count: 10,
        pinned: false,
        board_order: 0,
    }
}

#[test]
fn wikilink_at_char_index_extracts_target_and_alias_and_ignores_outside() {
    let text = "См. [[Заметка Один|Алиас]] и [[work/Plan#Раздел]] дальше.";
    // Inside `[[Заметка Один|Алиас]]`
    assert_eq!(
        wikilink_at_char_index(text, 8),
        Some("Заметка Один".to_string())
    );
    // Inside `[[work/Plan#Раздел]]`
    assert_eq!(
        wikilink_at_char_index(text, 35),
        Some("work/Plan".to_string())
    );
    // Outside brackets
    assert_eq!(wikilink_at_char_index(text, 1), None);
    assert_eq!(wikilink_at_char_index(text, 27), None);
    // Newline inside broken brackets must be rejected
    assert_eq!(wikilink_at_char_index("[[broken\nlink]]", 4), None);
}

#[test]
fn resolve_peek_note_meta_matches_path_stem_and_title_case_insensitively() {
    let notes = vec![
        sample_meta("work/Roadmap.md", "План релиза", 10),
        sample_meta("vault/Secret.md.enc", "Секрет", 20),
    ];

    assert_eq!(
        resolve_peek_note_meta("WORK/roadmap", &notes).map(|m| m.path.as_str()),
        Some("work/Roadmap.md")
    );
    assert_eq!(
        resolve_peek_note_meta("План релиза|ссылка", &notes).map(|m| m.path.as_str()),
        Some("work/Roadmap.md")
    );
    assert_eq!(
        resolve_peek_note_meta("Secret", &notes).map(|m| m.path.as_str()),
        Some("vault/Secret.md.enc")
    );
    assert_eq!(resolve_peek_note_meta("missing", &notes), None);
}

#[test]
fn extract_peek_preview_lines_formats_markdown_and_caps_lines() {
    let md = "# Заголовок\n\n- [ ] Открытая задача\n- [x] Готовая задача\n- Пункт\n```rust\nlet x = 1;\n```\nСтрока 6\nСтрока 7\nСтрока 8\nСтрока 9\nСтрока 10";
    let (lines, truncated) = extract_peek_preview_lines(md, 9);
    assert!(truncated);
    assert_eq!(lines.len(), 9);
    assert_eq!(
        lines[0],
        PeekLine {
            kind: PeekLineKind::Heading,
            text: "Заголовок".into()
        }
    );
    assert_eq!(
        lines[1],
        PeekLine {
            kind: PeekLineKind::Task(false),
            text: "Открытая задача".into()
        }
    );
    assert_eq!(
        lines[2],
        PeekLine {
            kind: PeekLineKind::Task(true),
            text: "Готовая задача".into()
        }
    );
    assert_eq!(
        lines[3],
        PeekLine {
            kind: PeekLineKind::Bullet,
            text: "Пункт".into()
        }
    );
}

#[test]
fn load_peek_content_never_reads_encrypted_note_from_disk() {
    let tmp = std::env::temp_dir().join("krono_test_wikilink_peek_enc");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::write(tmp.join("secret.md.enc"), b"PLAINTEXT_SHOULD_NOT_BE_READ").unwrap();

    let meta = sample_meta("secret.md.enc", "Secret", 100);
    let mut cache = HashMap::new();
    let content = load_peek_content(&meta, &tmp, &mut cache);
    assert_eq!(content, PeekContent::Encrypted);
    assert!(cache.is_empty());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn peek_note_index_matches_linear_resolve_parity() {
    let notes = vec![
        sample_meta("projects/Alpha.md", "Alpha Project", 10),
        sample_meta("work/Roadmap.md", "План релиза", 20),
        sample_meta("vault/Secret.md.enc", "Secret", 30),
    ];
    let idx = PeekNoteIndex::build(1, &notes);
    for query in [
        "Alpha",
        "WORK/roadmap",
        "План релиза|ссылка",
        "Secret",
        "missing",
    ] {
        assert_eq!(
            idx.resolve(query, &notes).map(|m| m.path.as_str()),
            resolve_peek_note_meta(query, &notes).map(|m| m.path.as_str()),
            "mismatch for query {query:?}"
        );
    }
}
