// Auto-moved from krono-desktop/src/export_pdf.rs (mod tests)

use super::*;

#[test]
fn generates_valid_cyrillic_pdf_bytes() {
    let md = "## План проекта\n\nОчень длинный абзац на русском языке, который должен аккуратно переноситься по ширине страницы формата A4 без обрезания символов и без паник.\n\n- [x] Первый пункт\n- [ ] Второй пункт\n\n| Поле | Значение |\n|---|---|\n| Статус | Готово |\n";
    let bytes = render_markdown_to_pdf_bytes("Тестовый документ", md, |_| None, |_| None)
        .expect("pdf render");
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(bytes.len() > 1000);
}
