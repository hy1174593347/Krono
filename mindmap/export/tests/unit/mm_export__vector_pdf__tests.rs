// mm_export 的 vector_pdf 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/export/src/vector_pdf.rs (mod tests)

use super::*;

fn readable(body: &str) -> Result<String, String> {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="0 0 200 100" font-family="sans-serif">{body}</svg>"#
    );
    let settings = SerializeSettings {
        compress_content_streams: false,
        ..settings(PdfVersion::Pdf14)
    };
    write(&[svg.into()], 2.0, settings, &PdfExtra::default())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

#[test]
fn text_stays_text_and_shapes_stay_vector() {
    let pdf = readable(
            r##"<defs><pattern id="p" width="4" height="4" patternUnits="userSpaceOnUse"><path d="M0 0L4 4" stroke="#000"/></pattern></defs>
            <rect width="200" height="100" fill="url(#p)"/><g opacity="0.5"><circle cx="20" cy="20" r="9" fill="#f00" stroke="#00f" stroke-dasharray="2 1"/></g>
            <text x="10" y="50" font-size="16">Az</text>"##,
        )
        .unwrap();
    assert!(!pdf.contains("/DCTDecode") && !pdf.contains("/Subtype /Image"));
    assert!(pdf.contains("/FontFile"), "字体要嵌进文件，换台机器也能看");
    // 字形到文字的对照表：A 是 0041，z 是 007A。有它才能搜索和复制。
    assert!(pdf.contains("beginbfchar") || pdf.contains("beginbfrange"));
    assert!(pdf.contains("<0041>") && pdf.contains("<007A>"));
    assert!(pdf.contains("400") && pdf.contains("200"), "页面按倍数放大");
}

#[test]
fn unsupported_content_is_an_error_not_a_silent_gap() {
    let blur = r##"<defs><filter id="f"><feGaussianBlur stdDeviation="2"/></filter></defs><rect width="50" height="50" filter="url(#f)"/>"##;
    assert!(readable(blur).is_err());
    assert!(vector_pdf(&[], 1.0, &PdfExtra::default()).is_err());
    let svg =
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">{blur}</svg>"#);
    let (bytes, reason) = crate::pdf_from_svgs(&[svg], 1).unwrap();
    assert!(reason.is_some() && bytes.starts_with(b"%PDF"));
}
