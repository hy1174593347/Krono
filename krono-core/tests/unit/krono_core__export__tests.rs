// krono_core 的 export 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/export.rs (mod tests)

use super::*;

#[test]
fn html_export_embeds_css_tables_images_and_transclusions() {
    let md = "## Раздел\n\n![[Child]]\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n- [x] Готово\n\n![pic](img.png)\n";
    let html = export_note_to_html(
        "Тест <Заметка>",
        md,
        |target| {
            if target == "Child" {
                Some("Вложенный текст".into())
            } else {
                None
            }
        },
        |path| {
            if path == "img.png" {
                Some(("image/png".into(), vec![1, 2, 3, 4]))
            } else {
                None
            }
        },
    );
    assert!(html.contains("<title>Тест &lt;Заметка&gt;</title>"));
    assert!(html.contains("<style>"));
    assert!(html.contains("Вложенный текст"));
    assert!(html.contains("<table>"));
    assert!(html.contains("checked"));
    assert!(html.contains("data:image/png;base64,AQIDBA=="));
}

#[test]
fn transclusion_cycle_guard_terminates() {
    let md = "![[SelfNote]]";
    let out = resolve_transclusions(md, 3, |_| Some("loop ![[SelfNote]]".into()));
    assert!(out.contains("loop"));
}

#[test]
fn wrap_text_chars_handles_long_cyrillic_safely() {
    let s = "ОченьДлинноеКириллическоеСловоБезПробелов и обычный текст для переноса";
    let wrapped = wrap_text_chars(s, 14);
    assert!(wrapped.len() >= 4);
    for line in &wrapped {
        assert!(line.chars().count() <= 14);
    }
}

#[test]
fn parses_blocks_for_pdf() {
    let md = "# Заголовок\n\nТекст\n\n- [ ] Задача\n\n| К1 | К2 |\n|---|---|\n| А | Б |\n";
    let blocks = parse_markdown_to_export_blocks(md);
    assert!(matches!(blocks[0], ExportBlock::Heading { level: 1, .. }));
    assert!(matches!(blocks[1], ExportBlock::Paragraph(_)));
    assert!(matches!(
        blocks[2],
        ExportBlock::ListItem {
            checked: Some(false),
            ..
        }
    ));
    assert!(matches!(blocks[3], ExportBlock::Table { .. }));
}

#[test]
fn html_export_escapes_raw_html_blocks_and_inline_html() {
    let md = "Text <script>alert(1)</script> and <img src=x onerror=alert(1)>";
    let html = export_note_to_html("XSS", md, |_| None, |_| None);
    assert!(!html.contains("<script>"), "{html}");
    assert!(!html.contains("<img src=x"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "{html}");
}

#[test]
fn pdf_blocks_preserve_paragraph_text_around_inline_image() {
    let md = "Текст до ![подпись](pic.png) и после";
    let blocks = parse_markdown_to_export_blocks(md);
    let has_image = blocks.iter().any(
        |b| matches!(b, ExportBlock::Image { path, alt } if path == "pic.png" && alt == "подпись"),
    );
    let has_text = blocks
            .iter()
            .any(|b| matches!(b, ExportBlock::Paragraph(t) if t.contains("Текст до") && t.contains("и после")));
    assert!(has_image, "{blocks:?}");
    assert!(has_text, "{blocks:?}");
}
