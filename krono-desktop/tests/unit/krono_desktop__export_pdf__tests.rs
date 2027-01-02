// krono_desktop 的 export_pdf 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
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
