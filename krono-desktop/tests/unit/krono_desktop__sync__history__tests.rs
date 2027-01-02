// krono_desktop 的 sync__history 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/history.rs (mod tests)

use super::*;

#[test]
fn decode_gh_contents_rejects_null_content_and_missing_encoding() {
    let null_body: GhContentsResp =
        serde_json::from_str(r#"{"encoding": null, "content": null}"#).unwrap();
    assert!(decode_gh_contents_response(null_body, Lang::En).is_err());

    let none_enc: GhContentsResp =
        serde_json::from_str(r#"{"encoding": "none", "content": ""}"#).unwrap();
    assert!(decode_gh_contents_response(none_enc, Lang::En).is_err());

    let valid: GhContentsResp =
        serde_json::from_str(r#"{"encoding": "base64", "content": "aGVsbG8=\n"}"#).unwrap();
    assert_eq!(
        decode_gh_contents_response(valid, Lang::En).unwrap(),
        b"hello"
    );
}

#[test]
fn fetch_file_commits_validates_token_and_repo() {
    for token in ["", "   \t\n "] {
        let err_ru = fetch_file_commits("owner/repo", token, "note.md", 10, Lang::Ru).unwrap_err();
        assert!(!err_ru.is_empty());
        let err_en = fetch_file_commits("owner/repo", token, "note.md", 10, Lang::En).unwrap_err();
        assert!(!err_en.is_empty());
    }
    assert!(fetch_file_commits("not-a-repo", "ghp_test", "note.md", 10, Lang::En).is_err());
    assert!(fetch_file_commits("not-a-repo", "ghp_test", "note.md", 10, Lang::Ru).is_err());
}

#[test]
fn fetch_file_at_ref_validates_token_and_repo() {
    for token in ["", "  \n"] {
        assert!(fetch_file_at_ref("owner/repo", token, "note.md", "abc1234", Lang::Ru).is_err());
        assert!(fetch_file_at_ref("owner/repo", token, "note.md", "abc1234", Lang::En).is_err());
    }
    assert!(fetch_file_at_ref("bad", "ghp_test", "note.md", "abc1234", Lang::En).is_err());
    assert!(fetch_file_at_ref("bad", "ghp_test", "note.md", "abc1234", Lang::Ru).is_err());
}

#[test]
fn build_commits_url_encodes_path_and_clamps_limit() {
    let host = parse_git_host("alice/vault").unwrap();
    let low = build_commits_url(&host, "папка/note #1&a=b?c.md", 0, "");
    assert!(low.ends_with("&per_page=1"));
    assert!(low.starts_with("https://api.github.com/repos/alice/vault/commits?path="));
    assert!(!low.contains(' '));
    assert!(!low.contains('#'));
    assert!(low.contains("%2F"));
    assert!(low.contains("%23"));
    assert!(low.contains("%26"));
    assert!(low.contains("%3F"));

    let high = build_commits_url(&host, "a.md", 100, "");
    assert_eq!(
        high,
        "https://api.github.com/repos/alice/vault/commits?path=a.md&per_page=50"
    );

    let mid = build_commits_url(&host, "a.md", 20, "");
    assert_eq!(
        mid,
        "https://api.github.com/repos/alice/vault/commits?path=a.md&per_page=20"
    );
}

#[test]
fn build_contents_url_preserves_slashes_and_encodes_ref() {
    let host = parse_git_host("alice/vault").unwrap();
    let url = build_contents_url(&host, "папка/my note.md", "feat/a+b#1", "");
    assert!(url.starts_with("https://api.github.com/repos/alice/vault/contents/"));
    assert!(url.contains("/my%20note.md?ref="));
    assert!(url.ends_with("feat%2Fa%2Bb%231"));
    assert!(!url.contains(' '));
}

#[test]
fn gitea_style_hosts_use_their_own_endpoints() {
    let gitee = parse_git_host("https://gitee.com/alice/vault").unwrap();
    let url = build_commits_url(&gitee, "a.md", 5, "tok");
    assert!(url.starts_with("https://gitee.com/api/v5/repos/alice/vault/commits?path=a.md"));
    assert!(url.contains("access_token=tok"));

    let gitlab = parse_git_host("https://gitlab.com/group/vault").unwrap();
    let c_url = build_contents_url(&gitlab, "dir/a.md", "abc", "tok");
    assert!(c_url.starts_with("https://gitlab.com/api/v4/projects/group%2Fvault/repository/files/"));
    assert!(c_url.contains("?ref=abc"));
    assert!(gitlab.commits_are_flat());
}

#[test]
fn parse_gh_commits_maps_fields_and_handles_missing_author_and_multiline_message() {
    let json = r#"[
            {
                "sha": "1234567890abcdef1234567890abcdef12345678",
                "commit": {
                    "message": "  First line  \n\nSecond line",
                    "author": { "name": "Alice", "date": "2026-12-01T10:00:00Z" }
                }
            },
            {
                "sha": "abc",
                "commit": {
                    "message": "",
                    "author": null
                }
            },
            {
                "sha": "fedcba987",
                "commit": {
                    "message": "Only line",
                    "author": { "name": null, "date": null }
                }
            }
        ]"#;
    let items: Vec<GhCommitListItem> = serde_json::from_str(json).unwrap();
    let commits = parse_gh_commits(items);
    assert_eq!(commits.len(), 3);

    assert_eq!(commits[0].sha, "1234567890abcdef1234567890abcdef12345678");
    assert_eq!(commits[0].short_sha, "1234567");
    assert_eq!(commits[0].message, "First line");
    assert_eq!(commits[0].author, "Alice");
    assert_eq!(commits[0].date_iso, "2026-12-01T10:00:00Z");

    assert_eq!(commits[1].short_sha, "abc");
    assert_eq!(commits[1].message, "");
    assert_eq!(commits[1].author, "");
    assert_eq!(commits[1].date_iso, "");

    assert_eq!(commits[2].short_sha, "fedcba9");
    assert_eq!(commits[2].message, "Only line");
    assert_eq!(commits[2].author, "");
    assert_eq!(commits[2].date_iso, "");
}

#[test]
fn parse_gitlab_commits_maps_flat_fields() {
    let json = r#"[
            {
                "id": "1234567890abcdef1234567890abcdef12345678",
                "short_id": "1234567",
                "title": "  First line  ",
                "message": "  First line  \n\nBody",
                "author_name": "Alice",
                "authored_date": "2026-12-01T10:00:00Z"
            }
        ]"#;
    let items: Vec<GitLabCommitListItem> = serde_json::from_str(json).unwrap();
    let commits = parse_gitlab_commits(items);
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0].short_sha, "1234567");
    assert_eq!(commits[0].message, "First line");
    assert_eq!(commits[0].author, "Alice");
    assert_eq!(commits[0].date_iso, "2026-12-01T10:00:00Z");
}

#[test]
fn decode_gh_contents_handles_multiline_base64_binary_and_errors() {
    let bin_b64 = BASE64.encode([0x00, 0x7f, 0x80, 0xff]);
    let wrapped = format!("{}\r\n{}\n", &bin_b64[..4], &bin_b64[4..]);
    let valid = GhContentsResp {
        content: Some(wrapped),
        encoding: Some("base64".into()),
    };
    assert_eq!(
        decode_gh_contents_response(valid, Lang::Ru).unwrap(),
        vec![0x00, 0x7f, 0x80, 0xff]
    );

    for lang in [Lang::Ru, Lang::En] {
        let missing_content = GhContentsResp {
            content: None,
            encoding: Some("base64".into()),
        };
        assert!(decode_gh_contents_response(missing_content, lang).is_err());

        let unsupported_enc = GhContentsResp {
            content: Some("abc".into()),
            encoding: Some("utf-8".into()),
        };
        assert!(decode_gh_contents_response(unsupported_enc, lang).is_err());

        let missing_enc = GhContentsResp {
            content: Some("abc".into()),
            encoding: None,
        };
        assert!(decode_gh_contents_response(missing_enc, lang).is_err());

        let bad_b64 = GhContentsResp {
            content: Some("!!!not-base64!!!".into()),
            encoding: Some("base64".into()),
        };
        assert!(decode_gh_contents_response(bad_b64, lang).is_err());
    }
}
