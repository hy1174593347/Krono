// krono_desktop 的 ui__code_highlight 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/code_highlight.rs (mod tests)

use super::*;

#[test]
fn tokenizes_rust_python_json_sql_and_handles_unclosed_literals() {
    let rust_toks = tokenize_code(
        "fn main() {\n  let x = 42; // hi\n  let s = \"ok\";\n}",
        CodeLang::Rust,
    );
    assert!(rust_toks
        .iter()
        .any(|(t, k)| *t == "fn" && *k == TokenKind::Keyword));
    assert!(rust_toks
        .iter()
        .any(|(t, k)| *t == "42" && *k == TokenKind::Number));
    assert!(rust_toks
        .iter()
        .any(|(t, k)| t.starts_with("//") && *k == TokenKind::Comment));
    assert!(rust_toks
        .iter()
        .any(|(t, k)| *t == "\"ok\"" && *k == TokenKind::String));

    let json_toks = tokenize_code(
        "{\"name\": \"krono\", \"v\": 1, \"ok\": true}",
        CodeLang::Json,
    );
    assert!(json_toks
        .iter()
        .any(|(t, k)| *t == "\"name\"" && *k == TokenKind::Key));
    assert!(json_toks
        .iter()
        .any(|(t, k)| *t == "\"krono\"" && *k == TokenKind::String));
    assert!(json_toks
        .iter()
        .any(|(t, k)| *t == "true" && *k == TokenKind::Keyword));

    let sql_toks = tokenize_code("select id from notes where id = 1 -- end", CodeLang::Sql);
    assert!(sql_toks
        .iter()
        .any(|(t, k)| *t == "select" && *k == TokenKind::Keyword));
    assert!(sql_toks
        .iter()
        .any(|(t, k)| t.starts_with("--") && *k == TokenKind::Comment));

    // Must never panic on unclosed strings/comments or UTF-8
    let unclosed = tokenize_code("/* незакрытый \"строка", CodeLang::Rust);
    assert!(!unclosed.is_empty());
}

#[test]
fn rust_lifetimes_are_not_highlighted_as_strings() {
    let toks = tokenize_code(
        "fn foo<'a>(s: &'static str) -> &'a str { let c = 'x'; \"ok\" }",
        CodeLang::Rust,
    );
    assert!(!toks
        .iter()
        .any(|(t, k)| t.contains("static") && *k == TokenKind::String));
    assert!(toks
        .iter()
        .any(|(t, k)| *t == "'a" && *k == TokenKind::Keyword));
    assert!(toks
        .iter()
        .any(|(t, k)| *t == "'static" && *k == TokenKind::Keyword));
    assert!(toks
        .iter()
        .any(|(t, k)| *t == "'x'" && *k == TokenKind::String));
    assert!(toks
        .iter()
        .any(|(t, k)| *t == "\"ok\"" && *k == TokenKind::String));
}
