//! 同步模块入口：同步引擎的组合与调度。（AI 补充的中文注释）
/// 模块：Git 远端。
pub mod git_host;
/// 模块：Git 本地。
pub mod git_local;
/// 模块：github。
pub mod github;
/// 模块：历史。
pub mod history;
/// 模块：密钥。
pub mod secrets;
/// 模块：TMDB。
pub mod tmdb;
/// 模块：updater。
pub mod updater;
/// 模块：工作线程。
pub mod worker;

/// 百分比编码 query component。
pub(crate) fn percent_encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}
