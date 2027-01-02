// mm_desktop 的 note_code 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/note_code.rs (mod tests)

use super::*;
use eframe::egui;

#[test]
fn fences_keep_positions_spacing_and_spelling_marks() {
    let text = "前言\n````rs\n    let abcd = 2;\n```\n````\n~~~\nx\n~~~\n结尾\n```\ny";
    let start = text.find("abcd").unwrap();
    let range = start..start + 4;
    let mut job = crate::spelling::job(
        text,
        std::slice::from_ref(&range),
        &egui::FontId::proportional(14.),
        egui::Color32::BLACK,
        300.,
    );
    format(&mut job);
    let mut joined = String::new();
    for section in &job.sections {
        joined.push_str(&job.text[section.byte_range.start.0..section.byte_range.end.0]);
        assert_eq!(
            section.format.underline.width > 0.,
            (section.byte_range.start.0..section.byte_range.end.0) == range
        );
    }
    assert_eq!(joined, text);
    for (word, mono) in [
        ("前言", false),
        ("    let", true),
        ("abcd", true),
        ("x", true),
        ("结尾", false),
        ("y", true),
    ] {
        let at = text.find(word).unwrap();
        let section = job
            .sections
            .iter()
            .find(|s| s.byte_range.contains(&ByteIndex(at)))
            .unwrap();
        assert_eq!(
            section.format.font_id.family == FontFamily::Monospace,
            mono,
            "{word}"
        );
    }
}
