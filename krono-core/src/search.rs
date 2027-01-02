//! 搜索：全文检索与结果排序。（AI 补充的中文注释）
use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// 结构体：Parsed 搜索 Query。
pub struct ParsedSearchQuery {
    pub tags: Vec<String>,
    pub statuses: Vec<String>,
    pub paths: Vec<String>,
    pub terms: Vec<String>,
}

impl ParsedSearchQuery {
    /// 判断是否空。
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.statuses.is_empty()
            && self.paths.is_empty()
            && self.terms.is_empty()
    }

    /// 判断是否含有 filters。
    pub fn has_filters(&self) -> bool {
        !self.tags.is_empty() || !self.statuses.is_empty() || !self.paths.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 结构体：片段 Part。
pub struct SnippetPart {
    pub text: String,
    pub highlighted: bool,
}

/// 规范化状态筛选。
pub fn normalize_status_filter(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    match lower.as_str() {
        "inbox" | "входящие" => "inbox".to_string(),
        "todo" | "к выполнению" | "сделать" => "todo".to_string(),
        "doing" | "in_progress" | "in-progress" | "in progress" | "inprogress" | "в работе" => {
            "in_progress".to_string()
        }
        "done" | "готово" => "done".to_string(),
        "idea" | "идея" => "idea".to_string(),
        _ => lower.replace([' ', '-'], "_"),
    }
}

fn tokenize_query(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in raw.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch.is_whitespace() && !in_quotes {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

/// 解析搜索 query。
pub fn parse_search_query(raw: &str) -> ParsedSearchQuery {
    let mut out = ParsedSearchQuery::default();

    for token in tokenize_query(raw) {
        let lower = token.to_lowercase();
        if let Some(rest) = lower.strip_prefix("tag:") {
            let val = rest.trim().trim_start_matches('#').to_string();
            if !val.is_empty() && !out.tags.contains(&val) {
                out.tags.push(val);
            }
        } else if let Some(rest) = lower.strip_prefix("status:") {
            let val = normalize_status_filter(rest);
            if !val.is_empty() && !out.statuses.contains(&val) {
                out.statuses.push(val);
            }
        } else if let Some(rest) = lower.strip_prefix("path:") {
            let val = rest.trim().replace('\\', "/").trim_matches('/').to_string();
            if !val.is_empty() && !out.paths.contains(&val) {
                out.paths.push(val);
            }
        } else if let Some(rest) = lower.strip_prefix('#') {
            let val = rest.trim().to_string();
            if !val.is_empty() && !out.tags.contains(&val) {
                out.tags.push(val);
            }
        } else {
            let clean = token.trim();
            if !clean.is_empty() {
                out.terms.push(clean.to_string());
            }
        }
    }

    out
}

/// matches 路径 filters。
pub fn matches_path_filters(rel_path: &str, path_filters: &[String]) -> bool {
    if path_filters.is_empty() {
        return true;
    }
    let lower = rel_path.to_lowercase();
    path_filters
        .iter()
        .all(|pf| lower.contains(&pf.to_lowercase()))
}

/// Checks whether `note_tags` satisfy all `tag_filters`.
/// `exact = true` requires exact case-insensitive tag equality (MCP);
/// `exact = false` allows substring match (live desktop UI filtering).
pub fn matches_tag_filters(note_tags: &[String], tag_filters: &[String], exact: bool) -> bool {
    if tag_filters.is_empty() {
        return true;
    }
    let lower_tags: Vec<String> = note_tags.iter().map(|t| t.to_lowercase()).collect();
    tag_filters.iter().all(|req| {
        let req_low = req.trim().to_lowercase();
        if exact {
            lower_tags.iter().any(|t| t == &req_low)
        } else {
            lower_tags.iter().any(|t| t.contains(req_low.as_str()))
        }
    })
}

/// matches 状态 filters。
pub fn matches_status_filters(status: Option<&str>, status_filters: &[String]) -> bool {
    if status_filters.is_empty() {
        return true;
    }
    let Some(raw) = status else {
        return false;
    };
    let norm = normalize_status_filter(raw);
    if norm.is_empty() {
        return false;
    }
    status_filters
        .iter()
        .any(|req| normalize_status_filter(req) == norm)
}

/// Safely builds an FTS5 `MATCH` expression from search terms (`"tok1"* AND "tok2"*`),
/// stripping punctuation that could trigger FTS5 syntax errors while keeping Unicode letters/digits.
pub fn build_fts5_match_expr(terms: &[String]) -> Option<String> {
    let mut parts = Vec::new();
    for term in terms {
        for word in term.split_whitespace() {
            let clean: String = word
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if clean.chars().any(|c| c.is_alphanumeric()) {
                parts.push(format!("\"{clean}\"*"));
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" AND "))
    }
}

/// UTF-8 / Cyrillic-safe case-insensitive snippet highlighting.
/// Maps each lowercased char back to the original string's byte range so slicing
/// never splits a multi-byte UTF-8 codepoint even if `to_lowercase()` expands chars.
pub fn highlight_snippet(snippet: &str, terms: &[String]) -> Vec<SnippetPart> {
    if snippet.is_empty() {
        return Vec::new();
    }

    let clean_terms: Vec<String> = terms
        .iter()
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .collect();

    if clean_terms.is_empty() {
        return vec![SnippetPart {
            text: snippet.to_string(),
            highlighted: false,
        }];
    }

    let (lower_buf, byte_map) = build_lower_byte_map(snippet);

    let mut raw_ranges: Vec<Range<usize>> = Vec::new();
    for term in &clean_terms {
        let mut search_from = 0usize;
        while search_from < lower_buf.len() {
            if let Some(rel) = lower_buf[search_from..].find(term.as_str()) {
                let l_start = search_from + rel;
                let l_end = l_start + term.len();
                if l_start < byte_map.len() && l_end > l_start && l_end <= byte_map.len() {
                    let orig_start = byte_map[l_start].0;
                    let orig_end = byte_map[l_end - 1].1;
                    if orig_start < orig_end {
                        raw_ranges.push(orig_start..orig_end);
                    }
                }
                search_from = l_end.max(search_from + 1);
                while search_from < lower_buf.len() && !lower_buf.is_char_boundary(search_from) {
                    search_from += 1;
                }
            } else {
                break;
            }
        }
    }

    if raw_ranges.is_empty() {
        return vec![SnippetPart {
            text: snippet.to_string(),
            highlighted: false,
        }];
    }

    raw_ranges.sort_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(raw_ranges.len());
    for r in raw_ranges {
        if let Some(last) = merged.last_mut() {
            if r.start <= last.end {
                if r.end > last.end {
                    last.end = r.end;
                }
                continue;
            }
        }
        merged.push(r);
    }

    let mut parts = Vec::new();
    let mut cursor = 0usize;
    for r in merged {
        if r.start > cursor {
            parts.push(SnippetPart {
                text: snippet[cursor..r.start].to_string(),
                highlighted: false,
            });
        }
        parts.push(SnippetPart {
            text: snippet[r.start..r.end].to_string(),
            highlighted: true,
        });
        cursor = r.end;
    }
    if cursor < snippet.len() {
        parts.push(SnippetPart {
            text: snippet[cursor..].to_string(),
            highlighted: false,
        });
    }
    parts
}

/// 构建 lower byte map。
pub(crate) fn build_lower_byte_map(input: &str) -> (String, Vec<(usize, usize)>) {
    let mut lower_buf = String::with_capacity(input.len());
    let mut byte_map: Vec<(usize, usize)> = Vec::with_capacity(input.len());
    for (orig_start, ch) in input.char_indices() {
        let orig_end = orig_start + ch.len_utf8();
        for lch in ch.to_lowercase() {
            let mut enc = [0u8; 4];
            let s = lch.encode_utf8(&mut enc);
            lower_buf.push_str(s);
            for _ in 0..s.len() {
                byte_map.push((orig_start, orig_end));
            }
        }
    }
    (lower_buf, byte_map)
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 结构体：标签 Suggestion。
pub struct TagSuggestion {
    pub tag: String,
    pub count: usize,
    pub match_tier: u8,
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut h_chars = haystack.chars();
    for nc in needle.chars() {
        if !h_chars.any(|hc| hc == nc) {
            return false;
        }
    }
    true
}

fn has_segment_boundary_match(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        if idx > 0 {
            if let Some(prev) = haystack[..idx].chars().next_back() {
                if matches!(prev, '-' | '_' | '/') {
                    return true;
                }
            }
        }
        start = idx + needle.chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Ranks vault tags against a prefix/query with full Unicode/Cyrillic support.
/// Tiers: 0 = exact, 1 = prefix, 2 = segment-boundary or substring, 3 = subsequence/fuzzy.
pub fn suggest_tags(
    prefix: &str,
    all_tags: &[(String, usize)],
    limit: usize,
) -> Vec<TagSuggestion> {
    if limit == 0 {
        return Vec::new();
    }
    let q = prefix.trim().trim_start_matches('#').to_lowercase();
    if q.is_empty() {
        let mut items: Vec<(String, usize, String)> = all_tags
            .iter()
            .map(|(tag, count)| (tag.clone(), *count, tag.to_lowercase()))
            .collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)));
        items.truncate(limit);
        return items
            .into_iter()
            .map(|(tag, count, _)| TagSuggestion {
                tag,
                count,
                match_tier: 0,
            })
            .collect();
    }

    let mut ranked: Vec<(u8, bool, usize, String, String)> = Vec::new();
    for (tag, count) in all_tags {
        let t_low = tag.to_lowercase();
        let (tier, boundary_hit) = if t_low == q {
            (0u8, true)
        } else if t_low.starts_with(&q) {
            (1u8, true)
        } else if t_low.contains(&q) {
            (2u8, has_segment_boundary_match(&t_low, &q))
        } else if is_subsequence(&q, &t_low) {
            (3u8, false)
        } else {
            continue;
        };
        ranked.push((tier, !boundary_hit, *count, t_low, tag.clone()));
    }

    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.3.cmp(&b.3))
    });
    ranked.truncate(limit);
    ranked
        .into_iter()
        .map(|(match_tier, _, count, _, tag)| TagSuggestion {
            tag,
            count,
            match_tier,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：标签令牌 Prefix。
pub enum TagTokenPrefix {
    TagColon,
    Hash,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 结构体：活动标签令牌。
pub struct ActiveTagToken {
    pub byte_start: usize,
    pub byte_end: usize,
    pub prefix: TagTokenPrefix,
    pub query: String,
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// 查找活动标签令牌。
pub fn find_active_tag_token(input: &str, cursor_char_idx: usize) -> Option<ActiveTagToken> {
    if input.is_empty() {
        return None;
    }
    let cursor_byte = char_to_byte_idx(input, cursor_char_idx);
    let byte_start = input[..cursor_byte]
        .char_indices()
        .rev()
        .find(|(_, ch)| ch.is_whitespace())
        .map(|(i, ch)| i + ch.len_utf8())
        .unwrap_or(0);
    let byte_end = input[cursor_byte..]
        .char_indices()
        .find(|(_, ch)| ch.is_whitespace())
        .map(|(i, _)| cursor_byte + i)
        .unwrap_or(input.len());

    let tok = &input[byte_start..byte_end];
    if tok.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("tag:")) {
        Some(ActiveTagToken {
            byte_start,
            byte_end,
            prefix: TagTokenPrefix::TagColon,
            query: tok[4..].trim_start_matches('#').to_string(),
        })
    } else {
        tok.strip_prefix('#').map(|rest| ActiveTagToken {
            byte_start,
            byte_end,
            prefix: TagTokenPrefix::Hash,
            query: rest.to_string(),
        })
    }
}

/// 替换活动标签令牌。
pub fn replace_active_tag_token(
    input: &str,
    tok: &ActiveTagToken,
    chosen_tag: &str,
) -> (String, usize) {
    let prefix = match tok.prefix {
        TagTokenPrefix::TagColon => "tag:",
        TagTokenPrefix::Hash => "#",
    };
    let clean_tag = chosen_tag.trim().trim_start_matches('#');
    let replacement = format!("{prefix}{clean_tag}");
    let after = &input[tok.byte_end..];
    let add_space = after.is_empty();
    let mut out = String::with_capacity(input.len() + replacement.len() + 1);
    out.push_str(&input[..tok.byte_start]);
    out.push_str(&replacement);
    if add_space {
        out.push(' ');
    }
    let cursor_bytes = out.len();
    out.push_str(after);
    let new_cursor_char = out[..cursor_bytes].chars().count();
    (out, new_cursor_char)
}

#[cfg(test)]
#[path = "../tests/unit/krono_core__search__tests.rs"]
mod tests;
