// mm_layout 的 marker 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from mindmap/layout/src/marker.rs (mod link_symbols)

use super::*;
#[test]
fn link_icons_use_the_path_not_the_query_or_hostname() {
    for (href, symbol) in [
        ("https://sample.pdf?next=/dir/image.png", "mm-web"),
        ("HTTPS://example.org/1.XLSX?download", "mm-grid-file"),
        ("mailto:a@b.com", "mm-email"),
        ("file:///tmp/slides.pdf#page=1", "mm-document"),
        ("C:\\a\\b.PNG", "mm-photo"),
        ("../files/idea.xmind#topic", "mm-topic-link"),
        ("music.ogg", "mm-play"),
        ("custom:unknown", "mm-link"),
    ] {
        assert_eq!(link_symbol(href), symbol);
        assert!(info_art(symbol, Color::rgb(12, 34, 56)).is_some());
    }
}
