//! Git hosting provider detection and per-provider API endpoint helpers.
//!
//! Supports GitHub, Gitee, GitCode, GitLab and Gitea (self-hosted included).
//! A bare `owner/repo` keeps the historical GitHub default; full URLs are
//! routed to the matching provider API. Unknown custom domains are treated as
//! Gitea-style (`/api/v1`) instances because that API is the most common
//! GitHub-compatible self-hosted one.

/// Which git hosting provider a repository lives on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitHostKind {
    GitHub,
    Gitee,
    GitCode,
    GitLab,
    Gitea,
}

/// A parsed repository target with all provider-specific endpoints precomputed.
#[derive(Clone, Debug)]
pub struct GitHost {
    pub kind: GitHostKind,
    /// Owner (or full group path for GitLab subgroups).
    pub owner: String,
    pub repo: String,
    /// `owner/repo` used as the stable checkpoint identity.
    pub canonical_repo: String,
    /// Repo-scoped API root without trailing slash, e.g.
    /// `https://api.github.com/repos/o/r` or `https://gitee.com/api/v5/repos/o/r`.
    pub api_base: String,
    /// GitLab only: `https://host/api/v4/projects/{urlencoded group%2Frepo}`.
    pub gitlab_project_url: Option<String>,
}

impl GitHost {
    /// Human-facing provider name (for messages and UI).
    pub fn provider_name(&self) -> &'static str {
        match self.kind {
            GitHostKind::GitHub => "GitHub",
            GitHostKind::Gitee => "Gitee",
            GitHostKind::GitCode => "GitCode",
            GitHostKind::GitLab => "GitLab",
            GitHostKind::Gitea => "Gitea",
        }
    }

    /// Applies the provider authentication header to a request.
    pub fn apply_auth(&self, req: ureq::Request, token: &str) -> ureq::Request {
        match self.kind {
            GitHostKind::GitLab => req.set("PRIVATE-TOKEN", token),
            // Gitee/GitCode authenticate through the `access_token` query
            // parameter (appended by `with_token`); an extra Bearer header
            // makes their gateway reject the request.
            GitHostKind::Gitee | GitHostKind::GitCode => req,
            _ => {
                let auth = zeroize::Zeroizing::new(format!("Bearer {}", token.trim()));
                req.set("Authorization", &auth)
            }
        }
    }

    /// Gitee-style APIs officially accept the token as an `access_token` query
    /// parameter; append it so header-less gateways still authenticate.
    pub fn with_token(&self, url: &str, token: &str) -> String {
        match self.kind {
            GitHostKind::Gitee | GitHostKind::GitCode => {
                let sep = if url.contains('?') { '&' } else { '?' };
                format!("{url}{sep}access_token={}", percent_encode_component(token))
            }
            _ => url.to_string(),
        }
    }

    /// `true` when `{api_base}/git/trees/{sha}?recursive=1` returns a flat tree.
    /// Gitee/Gitea/GitCode may ignore the flag, so the engine walks per-directory.
    pub fn supports_recursive_tree(&self) -> bool {
        matches!(self.kind, GitHostKind::GitHub)
    }

    /// Branch listing endpoint returning head commit info (all providers).
    pub fn branch_url(&self, encoded_branch: &str, token: &str) -> String {
        match self.kind {
            GitHostKind::GitLab => {
                let root = self
                    .gitlab_project_url
                    .as_deref()
                    .unwrap_or(self.api_base.as_str());
                self.with_token(
                    &format!("{root}/repository/branches/{encoded_branch}"),
                    token,
                )
            }
            GitHostKind::Gitee | GitHostKind::GitCode => self.with_token(
                &format!("{}/branches/{encoded_branch}", self.api_base),
                token,
            ),
            _ => self.with_token(
                &format!("{}/branches/{encoded_branch}", self.api_base),
                token,
            ),
        }
    }

    /// Fetch one file at a commit/branch ref via the Contents-style API.
    pub fn contents_at_ref_url(
        &self,
        encoded_path: &str,
        encoded_ref: &str,
        token: &str,
    ) -> String {
        match self.kind {
            GitHostKind::GitLab => {
                let root = self
                    .gitlab_project_url
                    .as_deref()
                    .unwrap_or(self.api_base.as_str());
                self.with_token(
                    &format!("{root}/repository/files/{encoded_path}?ref={encoded_ref}"),
                    token,
                )
            }
            _ => self.with_token(
                &format!(
                    "{}/contents/{encoded_path}?ref={encoded_ref}",
                    self.api_base
                ),
                token,
            ),
        }
    }

    /// Commit list endpoint filtered by path.
    pub fn commits_url(&self, encoded_path: &str, per_page: usize, token: &str) -> String {
        match self.kind {
            GitHostKind::GitLab => {
                let root = self
                    .gitlab_project_url
                    .as_deref()
                    .unwrap_or(self.api_base.as_str());
                self.with_token(
                    &format!("{root}/repository/commits?path={encoded_path}&per_page={per_page}"),
                    token,
                )
            }
            _ => self.with_token(
                &format!(
                    "{}/commits?path={encoded_path}&per_page={per_page}",
                    self.api_base
                ),
                token,
            ),
        }
    }

    /// True when the commit-list response uses the GitLab flat shape
    /// (`{id, message, author_name, authored_date}`) instead of the GitHub
    /// nested shape (`{sha, commit: {message, author: {name, date}}}`).
    pub fn commits_are_flat(&self) -> bool {
        matches!(self.kind, GitHostKind::GitLab)
    }
}

fn percent_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// GitLab project ids need every `/` inside `group/sub/repo` percent-encoded.
fn encode_gitlab_project_path(path: &str) -> String {
    path.split('/')
        .filter(|seg| !seg.is_empty())
        .map(percent_encode_component)
        .collect::<Vec<_>>()
        .join("%2F")
}

fn split_host_and_path(input: &str) -> Option<(String, &'static str, String)> {
    let trimmed = input.trim();
    let (body, scheme) = trimmed
        .strip_prefix("https://")
        .map(|rest| (rest, "https"))
        .or_else(|| trimmed.strip_prefix("http://").map(|rest| (rest, "http")))
        .unwrap_or((trimmed, "https"));
    if body != trimmed {
        let (host, path) = body.split_once('/')?;
        return Some((host.to_ascii_lowercase(), scheme, path.to_string()));
    }
    if let Some(rest) = body.strip_prefix("git@") {
        let (host, path) = rest.split_once(':')?;
        return Some((
            host.to_ascii_lowercase(),
            scheme,
            path.trim_start_matches('/').to_string(),
        ));
    }
    // Bare `owner/repo`: historical GitHub default. A first segment containing
    // a dot is treated as a custom host instead.
    let mut segments = body.split('/').filter(|seg| !seg.is_empty());
    let first = segments.next()?;
    if first.contains('.') {
        let path = segments.collect::<Vec<_>>().join("/");
        return Some((first.to_ascii_lowercase(), scheme, path));
    }
    Some(("github.com".to_string(), scheme, body.to_string()))
}

fn detect_kind(host: &str) -> Option<GitHostKind> {
    if host == "github.com" || host == "www.github.com" {
        return Some(GitHostKind::GitHub);
    }
    if host == "gitee.com" || host == "www.gitee.com" {
        return Some(GitHostKind::Gitee);
    }
    if host == "gitcode.com" || host == "gitcode.net" || host == "www.gitcode.com" {
        return Some(GitHostKind::GitCode);
    }
    if host == "gitlab.com" || host == "www.gitlab.com" {
        return Some(GitHostKind::GitLab);
    }
    if host.contains("gitlab") {
        return Some(GitHostKind::GitLab);
    }
    if host.contains("gitea") || host == "codeberg.org" {
        return Some(GitHostKind::Gitea);
    }
    // Unknown self-hosted domain: assume a Gitea-style GitHub-compatible API.
    Some(GitHostKind::Gitea)
}

/// Accepts `owner/repo` (GitHub by default) or a full repository URL on
/// GitHub/Gitee/GitCode/GitLab/Gitea or a self-hosted custom domain.
pub fn parse_git_host(input: &str) -> Option<GitHost> {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let (host, scheme, raw_path) = split_host_and_path(trimmed)?;
    let path = raw_path.strip_suffix(".git").unwrap_or(&raw_path);
    let segments: Vec<&str> = path.split('/').filter(|seg| !seg.is_empty()).collect();
    if segments.is_empty() || segments.iter().any(|seg| seg.contains(' ')) {
        return None;
    }
    let kind = detect_kind(&host)?;
    let (owner, repo) = match kind {
        GitHostKind::GitLab => {
            // GitLab supports nested groups: everything but the last segment.
            if segments.len() < 2 {
                return None;
            }
            let repo = segments.last().copied()?;
            let owner = segments[..segments.len() - 1].join("/");
            (owner, repo.to_string())
        }
        _ => {
            if segments.len() != 2 {
                return None;
            }
            (segments[0].to_string(), segments[1].to_string())
        }
    };
    let canonical_repo = format!("{owner}/{repo}");
    let api_base = match kind {
        GitHostKind::GitHub => format!("https://api.github.com/repos/{canonical_repo}"),
        GitHostKind::Gitee => format!("https://gitee.com/api/v5/repos/{canonical_repo}"),
        GitHostKind::GitCode => format!("https://api.gitcode.com/api/v5/repos/{canonical_repo}"),
        GitHostKind::GitLab => {
            let encoded = encode_gitlab_project_path(&canonical_repo);
            format!("{scheme}://{host}/api/v4/projects/{encoded}")
        }
        GitHostKind::Gitea => format!("{scheme}://{host}/api/v1/repos/{canonical_repo}"),
    };
    let gitlab_project_url = match kind {
        GitHostKind::GitLab => Some(api_base.clone()),
        _ => None,
    };
    Some(GitHost {
        kind,
        owner,
        repo,
        canonical_repo,
        api_base,
        gitlab_project_url,
    })
}

#[cfg(test)]
mod tests {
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
}
