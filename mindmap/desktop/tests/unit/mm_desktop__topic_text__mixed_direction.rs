// mm_desktop 的 topic_text 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/topic_text.rs (mod mixed_direction)

use super::*;

#[test]
fn arabic_with_numbers_and_latin_text_is_shaped_in_separate_runs() {
    let format = |text| Run {
        text,
        size: 16.0,
        family: egui::FontFamily::Proportional,
        faux_bold: true,
        color: Color32::WHITE,
        decor: Decor::default(),
    };
    let pieces = |input: &'static str, bold| {
        let output = job(&[format(input)], bold);
        output.debug_sanity_check();
        output
            .sections
            .iter()
            .map(|s| output.text[s.byte_range.start.0..s.byte_range.end.0].to_string())
            .collect::<Vec<_>>()
    };
    for bold in [false, true] {
        assert_eq!(pieces("العدد: 12", bold), ["12", "العدد: "]);
        assert_eq!(
            pieces("تقرير (Q3) جاهز.", bold),
            [") جاهز.", "Q3", "تقرير ("]
        );
        assert_eq!(pieces("中文 Q3 12", bold), ["中文 Q3 12"]);
    }
}
