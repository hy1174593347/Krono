// mm_session 的 commands 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/commands/link_fetch.rs (mod tests)

use super::*;

#[test]
fn resolve_url_handles_absolute_and_relative() {
    let base = "http://example.com/dir/page.html";
    assert_eq!(resolve_url(base, "/a.png"), "http://example.com/a.png");
    assert_eq!(
        resolve_url(base, "img/b.png"),
        "http://example.com/dir/img/b.png"
    );
    assert_eq!(
        resolve_url(base, "//cdn.example.com/x.png"),
        "http://cdn.example.com/x.png"
    );
    assert_eq!(
        resolve_url(base, "https://other.com/y.png"),
        "https://other.com/y.png"
    );
}

#[test]
fn unusual_urls_are_requested_correctly_and_cannot_inject_headers() {
    let path = |url: &str| parse_url(url).unwrap().3;
    assert_eq!(path("http://a.com?q=1"), "/?q=1");
    assert_eq!(path("http://a.com/b#part"), "/b");
    assert_eq!(path("http://a.com/图 1"), "/%E5%9B%BE%201");
    assert_eq!(path("http://a.com/x\r\nEvil: 1"), "/x%0D%0AEvil:%201");
    assert!(parse_url("http://a.com\r\nEvil: 1/").is_err());
    assert_eq!(
        resolve_url("http://a.com/dir/p?from=/x/y", "?q=2"),
        "http://a.com/dir/p?q=2"
    );
    assert_eq!(
        resolve_url("http://a.com/dir/p?from=/x/y", "b.png"),
        "http://a.com/dir/b.png"
    );
}

#[test]
fn parse_metadata_extracts_og_and_icons() {
    let html = r#"<html><head>
            <title>页面标题 &amp; 副题</title>
            <meta property="og:title" content="OG 标题"/>
            <meta property="og:description" content="描述文本"/>
            <meta property="og:image" content="/img/cover.png"/>
            <meta property="og:video" content="https://player.example.com/embed/abc"/>
            <link rel="icon" href="/favicon.ico"/>
            <link rel="alternate" type="application/json+oembed" href="/oembed.json"/>
            </head><body><iframe src="https://player.example.com/embed/abc"></iframe></body></html>"#;
    let meta = parse_html_metadata(html, "http://example.com/watch/1");
    assert_eq!(meta["title"], "OG 标题");
    assert_eq!(meta["description"], "描述文本");
    assert_eq!(meta["imageUrl"], "http://example.com/img/cover.png");
    assert_eq!(meta["faviconUrl"], "http://example.com/favicon.ico");
    assert_eq!(meta["oembedEndpoint"], "http://example.com/oembed.json");
    assert_eq!(meta["embedUrl"], "https://player.example.com/embed/abc");
}

#[test]
fn entities_decode_named_and_numeric() {
    assert_eq!(decode_entities("a &amp; b &#65; &#x42;"), "a & b A B");
    assert_eq!(decode_entities("无实体"), "无实体");
}
