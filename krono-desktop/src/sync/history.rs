// 同步历史：同步记录与回滚。（AI 补充的中文注释）
use crate::i18n::Lang;
use crate::sync::git_host::parse_git_host;
use crate::sync::github::{build_agent, format_ureq_err, repository_input_error};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use krono_core::path::encode_url_path;
use serde::Deserialize;

#[derive(Clone, Debug)]
pub struct FileCommit {
    pub sha: String,
    pub short_sha: String,
    pub message: String,
    pub author: String,
    pub date_iso: String,
}

#[derive(Deserialize)]
struct GhCommitListItem {
    sha: String,
    commit: GhCommitDetail,
}

#[derive(Deserialize)]
struct GhCommitDetail {
    message: String,
    author: Option<GhCommitAuthor>,
}

#[derive(Deserialize)]
struct GhCommitAuthor {
    name: Option<String>,
    date: Option<String>,
}

/// GitLab returns flat commit entries in its v4 API.
#[derive(Deserialize)]
struct GitLabCommitListItem {
    id: String,
    #[serde(default)]
    short_id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    author_name: Option<String>,
    #[serde(default)]
    authored_date: Option<String>,
}

#[derive(Deserialize)]
struct GhContentsResp {
    content: Option<String>,
    encoding: Option<String>,
}

#[allow(clippy::result_large_err)]
fn authed_get(
    host: &crate::sync::git_host::GitHost,
    agent: &ureq::Agent,
    url: &str,
    token: &str,
) -> Result<ureq::Response, ureq::Error> {
    host.apply_auth(agent.get(url), token)
        .set("Accept", "application/json")
        .set(
            "User-Agent",
            concat!("Krono-Desktop/", env!("KRONO_APP_VERSION")),
        )
        .call()
}

pub fn fetch_file_commits(
    repo_input: &str,
    token: &str,
    rel_path: &str,
    limit: usize,
    lang: Lang,
) -> Result<Vec<FileCommit>, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err(match lang {
            Lang::Ru => "Укажите токен доступа в настройках синхронизации.".into(),
            Lang::En => "Configure an access token in Sync settings.".into(),
            Lang::Zh => "请在同步设置中配置访问令牌。".into(),
        });
    }
    let host = parse_git_host(repo_input).ok_or_else(|| repository_input_error(lang))?;
    let url = build_commits_url(&host, rel_path, limit, token);

    let agent = build_agent();
    let resp = authed_get(&host, &agent, &url, token).map_err(|e| format_ureq_err(e, lang))?;

    if host.commits_are_flat() {
        let items: Vec<GitLabCommitListItem> = resp.into_json().map_err(|e| match lang {
            Lang::Ru => format!("Ошибка разбора ответа GitLab: {e}"),
            Lang::En => format!("Failed to parse GitLab commits response: {e}"),
            Lang::Zh => format!("解析 GitLab 提交列表响应失败：{e}"),
        })?;
        Ok(parse_gitlab_commits(items))
    } else {
        let items: Vec<GhCommitListItem> = resp.into_json().map_err(|e| match lang {
            Lang::Ru => format!("Ошибка разбора ответа репозитория: {e}"),
            Lang::En => format!("Failed to parse commits response: {e}"),
            Lang::Zh => format!("解析提交列表响应失败：{e}"),
        })?;
        Ok(parse_gh_commits(items))
    }
}

fn build_commits_url(
    host: &crate::sync::git_host::GitHost,
    rel_path: &str,
    limit: usize,
    token: &str,
) -> String {
    let encoded_path = super::percent_encode_query_component(rel_path);
    let per_page = limit.clamp(1, 50);
    host.commits_url(&encoded_path, per_page, token)
}

fn parse_gh_commits(items: Vec<GhCommitListItem>) -> Vec<FileCommit> {
    items
        .into_iter()
        .map(|item| {
            let short_sha = item.sha.chars().take(7).collect();
            let first_line = item
                .commit
                .message
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            let author = item
                .commit
                .author
                .as_ref()
                .and_then(|a| a.name.clone())
                .unwrap_or_default();
            let date_iso = item
                .commit
                .author
                .as_ref()
                .and_then(|a| a.date.clone())
                .unwrap_or_default();
            FileCommit {
                sha: item.sha,
                short_sha,
                message: first_line,
                author,
                date_iso,
            }
        })
        .collect()
}

fn parse_gitlab_commits(items: Vec<GitLabCommitListItem>) -> Vec<FileCommit> {
    items
        .into_iter()
        .map(|item| {
            let short_sha = item
                .short_id
                .clone()
                .unwrap_or_else(|| item.id.chars().take(7).collect());
            let message = item.message.or(item.title).unwrap_or_default();
            let first_line = message.lines().next().unwrap_or("").trim().to_string();
            FileCommit {
                sha: item.id,
                short_sha,
                message: first_line,
                author: item.author_name.unwrap_or_default(),
                date_iso: item.authored_date.unwrap_or_default(),
            }
        })
        .collect()
}

pub fn fetch_file_at_ref(
    repo_input: &str,
    token: &str,
    rel_path: &str,
    commit_sha: &str,
    lang: Lang,
) -> Result<Vec<u8>, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err(match lang {
            Lang::Ru => "Укажите токен доступа в настройках синхронизации.".into(),
            Lang::En => "Configure an access token in Sync settings.".into(),
            Lang::Zh => "请在同步设置中配置访问令牌。".into(),
        });
    }
    let host = parse_git_host(repo_input).ok_or_else(|| repository_input_error(lang))?;
    let url = build_contents_url(&host, rel_path, commit_sha, token);

    let agent = build_agent();
    let resp = authed_get(&host, &agent, &url, token).map_err(|e| format_ureq_err(e, lang))?;

    let body: GhContentsResp = resp.into_json().map_err(|e| match lang {
        Lang::Ru => format!("Ошибка разбора содержимого файла: {e}"),
        Lang::En => format!("Failed to parse file contents response: {e}"),
        Lang::Zh => format!("解析文件内容响应失败：{e}"),
    })?;

    decode_gh_contents_response(body, lang)
}

fn build_contents_url(
    host: &crate::sync::git_host::GitHost,
    rel_path: &str,
    commit_sha: &str,
    token: &str,
) -> String {
    let encoded_path = encode_url_path(rel_path);
    let encoded_ref = super::percent_encode_query_component(commit_sha);
    host.contents_at_ref_url(&encoded_path, &encoded_ref, token)
}

fn decode_gh_contents_response(body: GhContentsResp, lang: Lang) -> Result<Vec<u8>, String> {
    match body.encoding.as_deref() {
        Some("base64") => {}
        Some(enc) => {
            return Err(match lang {
                Lang::Ru => format!("Неподдерживаемая кодировка GitHub: {enc}"),
                Lang::En => format!("Unsupported GitHub encoding: {enc}"),
                Lang::Zh => format!("不支持的 GitHub 编码：{enc}"),
            });
        }
        None => {
            return Err(match lang {
                Lang::Ru => "Отсутствует кодировка содержимого файла GitHub.".into(),
                Lang::En => "Missing GitHub file content encoding.".into(),
                Lang::Zh => "GitHub 文件内容缺少编码信息。".into(),
            });
        }
    }

    let raw_b64 = body.content.ok_or_else(|| match lang {
        Lang::Ru => {
            "Содержимое файла GitHub отсутствует (возможно, файл превышает 1 МБ).".to_string()
        }
        Lang::En => "GitHub file content is missing (file may exceed 1 MiB).".to_string(),
        Lang::Zh => "GitHub 文件内容缺失（文件可能超过 1 MiB）。".to_string(),
    })?;
    let clean_b64 = raw_b64.replace(['\n', '\r'], "");
    BASE64.decode(clean_b64.as_bytes()).map_err(|e| match lang {
        Lang::Ru => format!("Ошибка декодирования base64: {e}"),
        Lang::En => format!("Base64 decode failed: {e}"),
        Lang::Zh => format!("Base64 解码失败：{e}"),
    })
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__sync__history__tests.rs"]
mod tests;
