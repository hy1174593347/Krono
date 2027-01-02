// krono_core 的 templates 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/templates.rs (mod tests)

use super::*;

#[test]
fn renders_template_placeholders_and_normalizes_crlf() {
    let raw = "# {{title}}\r\nДата: {{date}} ({{weekday}}), месяц: [[{{month}}]]\r\n";
    let vars = TemplateVars {
        title: "План",
        date: "2026-11-21",
        month: "Ноябрь 2026",
        weekday: "Суббота",
    };
    let out = render_template(raw, &vars);
    assert_eq!(
        out,
        "# План\nДата: 2026-11-21 (Суббота), месяц: [[Ноябрь 2026]]\n"
    );
}

#[test]
fn sanitizes_template_ids() {
    assert_eq!(sanitize_template_id("standup.md"), Some("standup".into()));
    assert_eq!(sanitize_template_id("../evil.md"), None);
    assert_eq!(sanitize_template_id("sub/a.md"), None);
    assert_eq!(sanitize_template_id("notes.txt"), None);
    assert_eq!(sanitize_template_id(".hidden.md"), None);
}

#[test]
fn builds_english_lesson_template() {
    let (tags_ru, body_ru) = english_lesson_template("Урок 1", true);
    assert_eq!(tags_ru, vec!["english", "lesson"]);
    assert!(body_ru.contains("## Новые слова"));
    assert!(body_ru.contains("## Конспект и грамматика"));
    assert!(body_ru.contains("## Практика"));

    let (tags_en, body_en) = english_lesson_template("Lesson 1", false);
    assert_eq!(tags_en, vec!["english", "lesson"]);
    assert!(body_en.contains("## New Vocabulary"));
    assert!(body_en.contains("## Notes & Grammar"));
    assert!(body_en.contains("## Practice"));
}

#[test]
fn builds_language_lesson_template_with_custom_language() {
    let (tags, body) = language_lesson_template("Урок 1", "Spanish", true);
    assert_eq!(tags, vec!["spanish", "lesson"]);
    assert!(body.contains("## Новые слова"));
    assert!(!body.contains("ubiquitous"));
}

#[test]
fn builds_media_review_template_with_tags_and_director_wikilink() {
    let (tags, body) = media_review_template(
        "Interstellar",
        "2014",
        "Christopher Nolan",
        &["Sci-Fi".into(), "Drama".into()],
        "9",
        "Мощный саундтрек и визуал.",
        true,
    );
    assert_eq!(tags, vec!["sci-fi", "drama", "review"]);
    assert!(body.contains("# Interstellar (2014)"));
    assert!(body.contains("[[Christopher Nolan]]"));
    assert!(body.contains("★ 9/10"));
    assert!(body.contains("> Мощный саундтрек и визуал."));
    assert!(body.contains("## Впечатления"));
}
