// mm_desktop 的 links 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/links.rs (mod tests)

use super::*;

#[test]
fn links_are_sorted_by_where_they_go() {
    let base = Path::new("/maps");
    let go = |href: &str| target(href, Some(base));
    assert_eq!(go("https://a.com/x"), Target::Web("https://a.com/x".into()));
    assert_eq!(go("www.a.com"), Target::Web("https://www.a.com".into()));
    assert_eq!(go("xmind:#abc"), Target::Topic("abc".into()));
    assert_eq!(
        go("file:///tmp/a%20b.pdf"),
        Target::File("/tmp/a b.pdf".into())
    );
    assert_eq!(go("file:图/a.pdf"), Target::File("/maps/图/a.pdf".into()));
    assert_eq!(go("./a.pdf"), Target::File("/maps/./a.pdf".into()));
    for bad in [
        "javascript:alert(1)",
        "vbscript:x",
        "file:////host/share",
        "\\\\host\\a",
    ] {
        assert_eq!(go(bad), Target::Refused, "{bad}");
    }
    assert_eq!(target("a.pdf", None), Target::Refused);
}

#[test]
fn programs_are_never_launched_directly() {
    for name in ["a.exe", "b.COMMAND", "c.app", "d.lnk"] {
        assert!(runs_when_opened(Path::new(name)), "{name}");
    }
    assert!(!runs_when_opened(Path::new("a.pdf")));
    // 标题不能把可执行附件伪装成文档，也不能逃出临时文件夹。
    assert_eq!(
        attachment_name("resources/x.exe", "报告.pdf").as_deref(),
        Some("x.exe")
    );
    assert_eq!(
        attachment_name("resources/x.pdf", "../报告.pdf").as_deref(),
        Some(".._报告.pdf")
    );
}
