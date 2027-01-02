// krono_desktop 的 sync__git_host 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/git_host.rs (mod tests)

use super::*;

#[test]
fn bare_owner_repo_defaults_to_github() {
    let host = parse_git_host("alice/krono-vault").unwrap();
    assert_eq!(host.kind, GitHostKind::GitHub);
    assert_eq!(
        host.api_base,
        "https://api.github.com/repos/alice/krono-vault"
    );
}

#[test]
fn known_urls_map_to_provider_apis() {
    let cases = [
        (
            "https://github.com/alice/vault.git/",
            GitHostKind::GitHub,
            "https://api.github.com/repos/alice/vault",
        ),
        (
            "https://gitee.com/alice/vault",
            GitHostKind::Gitee,
            "https://gitee.com/api/v5/repos/alice/vault",
        ),
        (
            "https://gitcode.com/alice/vault",
            GitHostKind::GitCode,
            "https://api.gitcode.com/api/v5/repos/alice/vault",
        ),
        (
            "https://gitlab.com/alice/vault",
            GitHostKind::GitLab,
            "gitlab.com/api/v4/projects/alice%2Fvault",
        ),
        (
            "git@gitee.com:alice/vault.git",
            GitHostKind::Gitee,
            "https://gitee.com/api/v5/repos/alice/vault",
        ),
    ];
    for (input, kind, expected) in cases {
        let host = parse_git_host(input).unwrap_or_else(|| panic!("parse {input}"));
        assert_eq!(host.kind, kind, "{input}");
        assert!(
            host.api_base.ends_with(&expected) || host.api_base == expected,
            "{input} -> {}",
            host.api_base
        );
    }
}

#[test]
fn gitlab_subgroups_keep_full_group_path() {
    let host = parse_git_host("https://gitlab.com/group/sub/vault").unwrap();
    assert_eq!(host.kind, GitHostKind::GitLab);
    assert_eq!(host.owner, "group/sub");
    assert_eq!(host.repo, "vault");
    assert!(host.api_base.ends_with("projects/group%2Fsub%2Fvault"));
}

#[test]
fn custom_domains_fall_back_to_gitea_style_api() {
    let host = parse_git_host("https://git.example.com/team/vault").unwrap();
    assert_eq!(host.kind, GitHostKind::Gitea);
    assert_eq!(
        host.api_base,
        "https://git.example.com/api/v1/repos/team/vault"
    );
    let gitlab = parse_git_host("https://gitlab.example.com/team/vault").unwrap();
    assert_eq!(gitlab.kind, GitHostKind::GitLab);
    let gitea = parse_git_host("https://gitea.example.com/team/vault").unwrap();
    assert_eq!(gitea.kind, GitHostKind::Gitea);
}

#[test]
fn invalid_inputs_rejected() {
    assert!(parse_git_host("   ").is_none());
    assert!(parse_git_host("only-one-segment").is_none());
    assert!(parse_git_host("https://gitee.com/alice").is_none());
    assert!(parse_git_host("a/b/c").is_none());
    let gitlab = parse_git_host("https://gitlab.example.com/a/b/c").unwrap();
    assert_eq!(gitlab.kind, GitHostKind::GitLab);
    assert_eq!(gitlab.owner, "a/b");
}

#[test]
fn token_query_only_appended_for_gitee_style() {
    let gitee = parse_git_host("https://gitee.com/a/b").unwrap();
    assert_eq!(
        gitee.with_token("https://x/y", "tok en"),
        "https://x/y?access_token=tok%20en"
    );
    let github = parse_git_host("a/b").unwrap();
    assert_eq!(
        github.with_token("https://x/y?z=1", "tok"),
        "https://x/y?z=1"
    );
}
