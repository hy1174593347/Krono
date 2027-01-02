// krono_core 的 mcp_policy 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/mcp_policy.rs (mod tests)

use super::*;

#[test]
fn fail_closed_by_default_and_prefix_collision_blocked() {
    let closed = McpPolicy::new(&[], false, false).unwrap();
    assert!(closed.is_fail_closed());
    assert!(!closed.is_rel_path_allowed("notes/a.md"));
    assert!(closed.check_read_path("notes/a.md").is_err());

    let policy = McpPolicy::new(
        &["notes/".to_string(), "work\\sub".to_string()],
        false,
        false,
    )
    .unwrap();
    assert_eq!(policy.allowed_dirs(), &["notes", "work/sub"]);
    assert!(policy.is_rel_path_allowed("notes/a.md"));
    assert!(policy.is_rel_path_allowed("work/sub/plan.md"));
    assert!(!policy.is_rel_path_allowed("notes-secret/a.md"));
    assert!(!policy.is_rel_path_allowed("other/a.md"));
}

#[test]
fn rejects_traversal_hidden_and_encrypted_notes() {
    let policy = McpPolicy::new(&[], true, true).unwrap();
    for bad in [
        "../secret.md",
        "notes/../../secret.md",
        "/etc/passwd.md",
        "C:\\vault\\a.md",
        "notes/secret.md.enc",
        ".krono/index.md",
        ".git/HEAD.md",
        "notes/.hidden/a.md",
        "notes/board.board.json",
    ] {
        assert!(!policy.is_rel_path_allowed(bad), "expected reject: {bad}");
        assert!(policy.check_read_path(bad).is_err(), "expected err: {bad}");
    }
    assert!(policy.check_read_path("notes/ok.md").is_ok());
}

#[test]
fn read_only_blocks_write() {
    let ro = McpPolicy::new(&["notes".to_string()], false, false).unwrap();
    assert!(ro.check_read_path("notes/a.md").is_ok());
    assert!(ro.check_write_path("notes/a.md").is_err());

    let rw = McpPolicy::new(&["notes".to_string()], false, true).unwrap();
    assert!(rw.check_write_path("notes/a.md").is_ok());
}

#[test]
fn slices_lines_and_cyrillic_bytes_safely() {
    let text = "Строка 1\nСтрока 2\nСтрока 3";
    let by_lines = slice_markdown_for_read(text, Some(2), 4096);
    assert_eq!(by_lines.content, "Строка 1\nСтрока 2");
    assert_eq!(by_lines.total_lines, 3);
    assert_eq!(by_lines.returned_lines, 2);
    assert!(by_lines.truncated);

    let by_bytes = slice_markdown_for_read("Привет мир", Some(10), 7);
    assert_eq!(by_bytes.content, "При");
    assert!(by_bytes.truncated);
}

#[test]
fn appends_eof_and_under_heading() {
    assert_eq!(append_to_markdown("Hello", "World", None), "Hello\nWorld\n");

    let doc = "# Note\n\n## Задачи\n- [ ] Первая\n### Детали\nТекст\n\n## Итоги\nКонец\n";
    let updated = append_to_markdown(doc, "- [ ] Вторая", Some("## задачи"));
    assert_eq!(
        updated,
        "# Note\n\n## Задачи\n- [ ] Первая\n### Детали\nТекст\n- [ ] Вторая\n\n## Итоги\nКонец\n"
    );

    let created = append_to_markdown("# Note\n", "Новая запись", Some("Лог"));
    assert_eq!(created, "# Note\n\n## Лог\nНовая запись\n");
}

#[test]
fn append_matches_cyrillic_heading_case_insensitively() {
    let doc1 = "# Главная\n\n## Заметки\nПервая\n\n## Итоги\nКонец\n";
    let out1 = append_to_markdown(doc1, "Вторая", Some("ЗАМЕТКИ"));
    assert_eq!(
        out1,
        "# Главная\n\n## Заметки\nПервая\nВторая\n\n## Итоги\nКонец\n"
    );

    let doc2 = "# Главная\n\n## работа\nЗадача 1\n";
    let out2 = append_to_markdown(doc2, "Задача 2", Some("## Работа"));
    assert_eq!(out2, "# Главная\n\n## работа\nЗадача 1\nЗадача 2\n");
}

#[test]
fn append_ignores_headings_inside_fenced_code_blocks() {
    let doc = "# Note\n\n```markdown\n## Лог\nпример\n```\n";
    let updated = append_to_markdown(doc, "Реальная запись", Some("Лог"));
    assert_eq!(
        updated,
        "# Note\n\n```markdown\n## Лог\nпример\n```\n\n## Лог\nРеальная запись\n"
    );
}

#[test]
fn extracts_cyrillic_snippet() {
    let body = "Введение по архитектуре. ".repeat(5)
        + "Здесь описан локальный протокол MCP без сетевых портов и с песочницей.";
    let snippet = extract_search_snippet(&body, &["протокол".to_string()], 60);
    assert!(snippet.contains("протокол"));
    assert!(snippet.chars().count() <= 62);
}
