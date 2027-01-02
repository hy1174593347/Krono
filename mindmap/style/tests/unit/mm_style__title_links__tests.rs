// mm_style 的 title_links 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/style/src/title_links.rs (mod tests)

use super::*;
use serde_json::json;

#[test]
fn an_external_file_cannot_enable_local_launches_from_title_text() {
    let mut t = Topic::new("a", Some("local".into()));
    for url in [
        "file:///tmp/a",
        "custom:app",
        "https://bad\nhost",
        "mailto:",
    ] {
        t.extra.insert("extensions".into(), json!([{"provider":TITLE_LINKS, "content":{"links":[{"at":0,"text":"local","url":url}]}}]));
        assert!(title_links(&t).is_empty(), "{url}");
    }
}
