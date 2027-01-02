//! 库内路径处理：相对路径、隐藏段与合法性检查。（AI 补充的中文注释）
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// 枚举：库文件类别。
pub enum VaultFileKind {
    Markdown,
    EncryptedMarkdown,
    Board,
    Table,
    Canvas,
    Mindmap,
    Storyboard,
    EnglishVocab,
    Asset,
    /// The vault-level `.gitignore` file: synced with the vault like user
    /// content, but never indexed as a note/collection.
    Gitignore,
}

/// 常量：图片 EXTENSIONS。
pub const IMAGE_EXTENSIONS: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".gif"];

/// 判断是否图片 ext。
pub fn is_image_ext(path: &str) -> bool {
    let lower = path.trim().to_lowercase();
    IMAGE_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

impl VaultFileKind {
    /// 转换自路径。
    pub fn from_path(path: &str) -> Option<Self> {
        let lower = path.trim().to_lowercase();
        let last = norm_last_segment(&lower);
        // `.gitignore` itself and its conflict copies (`.gitignore.conflict-*`)
        // are all Gitignore-kind vault content.
        if last == ".gitignore" || last.starts_with(".gitignore.conflict-") {
            Some(Self::Gitignore)
        } else if lower.ends_with(".storyboard.json") {
            Some(Self::Storyboard)
        } else if lower.ends_with(".english.json") {
            Some(Self::EnglishVocab)
        } else if lower.ends_with(".board.json") {
            Some(Self::Board)
        } else if lower.ends_with(".table.json") {
            Some(Self::Table)
        } else if lower.ends_with(".canvas") {
            Some(Self::Canvas)
        } else if lower.ends_with(".xmind") {
            Some(Self::Mindmap)
        } else if lower.ends_with(".md.enc") {
            Some(Self::EncryptedMarkdown)
        } else if lower.ends_with(".md") {
            Some(Self::Markdown)
        } else if is_image_ext(&lower) {
            Some(Self::Asset)
        } else {
            None
        }
    }

    /// 判断是否 binary。
    pub fn is_binary(self) -> bool {
        matches!(self, Self::Asset | Self::Mindmap)
    }

    /// extension。
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => ".md",
            Self::EncryptedMarkdown => ".md.enc",
            Self::Board => ".board.json",
            Self::Table => ".table.json",
            Self::Canvas => ".canvas",
            Self::Mindmap => ".xmind",
            Self::Storyboard => ".storyboard.json",
            Self::EnglishVocab => ".english.json",
            Self::Asset => ".png",
            Self::Gitignore => ".gitignore",
        }
    }
}

const KNOWN_EXTENSIONS: &[&str] = &[
    ".storyboard.json",
    ".english.json",
    ".board.json",
    ".table.json",
    ".canvas",
    ".xmind",
    ".md.enc",
    ".md",
    ".jpeg",
    ".webp",
    ".png",
    ".jpg",
    ".gif",
];

fn norm_last_segment(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn strip_known_extension(s: &str) -> Option<(&str, &str)> {
    for ext in KNOWN_EXTENSIONS {
        if s.len() >= ext.len() {
            let split_at = s.len() - ext.len();
            if s.is_char_boundary(split_at) && s[split_at..].eq_ignore_ascii_case(ext) {
                return Some((&s[..split_at], &s[split_at..]));
            }
        }
    }
    None
}

/// Strips `.board.json`, `.table.json`, `.canvas`, `.md.enc`, `.md`, or image extensions from a path/filename stem.
pub fn vault_file_stem(path: &str) -> &str {
    let norm = path.trim().rsplit(['/', '\\']).next().unwrap_or(path);
    strip_known_extension(norm).map_or(norm, |(stem, _)| stem)
}

/// 判断是否库文件。
pub fn is_vault_file(path: &str) -> bool {
    VaultFileKind::from_path(path).is_some()
}

/// Directory names owned by Krono/Git internals rather than user content.
pub const SYSTEM_DIR_NAMES: [&str; 3] = [".krono", ".git", ".trash"];

/// A path segment/name is hidden when it starts with `.` (covers `.krono`, `.git`, `.trash`
/// and dotfiles). Walkdir entries never yield `.`/`..`, so no exceptions are needed here.
pub fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.')
}

/// True when any `/`- or `\`-separated segment is hidden.
/// Allocation-free, so watchers can use it on every filesystem event.
pub fn has_hidden_segment(path: &str) -> bool {
    path.split(['/', '\\']).any(is_hidden_name)
}

/// True when the path is a vault file that may be mirrored into `.krono/index.db`.
/// Delegates to [`validate_vault_path`], so hidden/system dirs, traversal, drive prefixes
/// and unsupported extensions are rejected by the same rule as write paths.
pub fn is_indexable(path: &str) -> bool {
    validate_vault_path(path).is_ok()
}

/// True when the path may be pushed/pulled by GitHub sync. Encrypted notes and binary
/// assets are synced on purpose; hidden/system dirs are not.
pub fn is_syncable(path: &str) -> bool {
    is_indexable(path)
}

/// True when MCP tools may read/append this path: plain `.md` only, never `.md.enc`,
/// never hidden/system locations.
pub fn is_mcp_accessible(path: &str) -> bool {
    matches!(validate_vault_path(path), Ok((_, VaultFileKind::Markdown)))
}

/// True when `rel_path` sits directly under `dir` (`dir/...`), never a sibling prefix
/// such as `notes-secret` for `notes`. Equality is not included; callers that allow the
/// directory itself must check it separately.
pub fn path_in_dir(rel_path: &str, dir: &str) -> bool {
    rel_path.starts_with(dir) && rel_path.as_bytes().get(dir.len()) == Some(&b'/')
}

/// Validates and normalizes any vault-relative content file (`.md`, `.board.json`,
/// `.table.json`, `.canvas`), rejecting traversal, hidden `.krono`/`.git`/.trash dirs, and drive prefixes.
pub fn validate_vault_path(raw: &str) -> Result<(String, VaultFileKind), String> {
    let replaced = raw.trim().replace('\\', "/");
    if replaced.is_empty() {
        return Err("empty path".to_string());
    }
    if replaced.starts_with('/') || replaced.contains('\0') {
        return Err(format!("invalid leading slash or null byte: {raw}"));
    }
    // Reject Windows drive prefixes like `C:...`
    if replaced.as_bytes().get(1) == Some(&b':') {
        return Err(format!("absolute drive path not allowed: {raw}"));
    }

    let mut clean_segments = Vec::new();
    for seg in replaced.split('/') {
        // Dot segments are system/hidden, except the `.gitignore` family
        // (`.gitignore` and `.gitignore.conflict-*` copies), which is synced
        // as regular vault content.
        if seg.is_empty()
            || seg == "."
            || seg == ".."
            || (seg.starts_with('.') && seg != ".gitignore" && !seg.starts_with(".gitignore."))
        {
            return Err(format!("disallowed path segment '{seg}' in '{raw}'"));
        }
        clean_segments.push(seg);
    }

    let normalized = clean_segments.join("/");
    let kind = VaultFileKind::from_path(&normalized)
        .ok_or_else(|| format!("unsupported vault file type: {raw}"))?;
    Ok((normalized, kind))
}

/// 判断是否已加密笔记。
pub fn is_encrypted_note(path: &str) -> bool {
    VaultFileKind::from_path(path) == Some(VaultFileKind::EncryptedMarkdown)
}

/// Validates and normalizes a vault-relative markdown path (`/` separated).
pub fn validate_rel_path(raw: &str) -> Result<String, String> {
    let (normalized, kind) = validate_vault_path(raw)?;
    if !matches!(
        kind,
        VaultFileKind::Markdown | VaultFileKind::EncryptedMarkdown
    ) {
        return Err(format!("only .md / .md.enc notes are allowed: {raw}"));
    }
    Ok(normalized)
}

/// Returns groups of paths that differ only by ASCII/Unicode case (dangerous on Windows/macOS).
pub fn detect_case_collisions<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<(String, Vec<String>)> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for p in paths {
        let norm = p.replace('\\', "/");
        let list = map.entry(norm.to_lowercase()).or_default();
        if !list.iter().any(|existing| existing == &norm) {
            list.push(norm);
        }
    }
    map.into_iter()
        .filter(|(_, variants)| variants.len() >= 2)
        .collect()
}

/// Converts an arbitrary title (Latin or Cyrillic) into a clean filename slug.
pub fn slugify_title(title: &str) -> String {
    let trimmed_input = title.trim();
    let stripped = strip_known_extension(trimmed_input).map_or(trimmed_input, |(stem, _)| stem);

    let mut slug = String::new();
    let mut prev_dash = false;

    for ch in stripped.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                slug.push(lc);
            }
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }

    let mut trimmed: String = slug
        .trim_matches('-')
        .chars()
        .take(80)
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    if trimmed.is_empty() {
        return "untitled".to_string();
    }
    let is_win_reserved = matches!(
        trimmed.as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    );
    if is_win_reserved {
        trimmed.push_str("-note");
    }
    trimmed
}

/// Generates a guaranteed-unique relative path with custom extension (`<slug><ext>`, `<slug>-2<ext>`, ...).
pub fn unique_vault_path(
    folder: Option<&str>,
    title: &str,
    ext: &str,
    existing: &HashSet<String>,
) -> String {
    let slug = slugify_title(title);
    let clean_ext = if ext.starts_with('.') {
        ext.to_string()
    } else {
        format!(".{ext}")
    };
    let prefix = folder
        .map(|f| f.trim().trim_matches('/').replace('\\', "/"))
        .filter(|f| !f.is_empty());

    let make_candidate = |suffix: Option<usize>| -> String {
        let filename = match suffix {
            None => format!("{slug}{clean_ext}"),
            Some(n) => format!("{slug}-{n}{clean_ext}"),
        };
        match &prefix {
            Some(dir) => format!("{dir}/{filename}"),
            None => filename,
        }
    };

    let first = make_candidate(None);
    let first_lower = first.to_lowercase();
    if !existing.iter().any(|p| p.to_lowercase() == first_lower) {
        return first;
    }
    let mut counter = 2usize;
    loop {
        let cand = make_candidate(Some(counter));
        let cand_lower = cand.to_lowercase();
        if !existing.iter().any(|p| p.to_lowercase() == cand_lower) {
            return cand;
        }
        counter += 1;
    }
}

/// Generates a guaranteed-unique relative path (`<slug>.md`, `<slug>-2.md`, ...).
pub fn unique_note_path(folder: Option<&str>, title: &str, existing: &HashSet<String>) -> String {
    unique_vault_path(folder, title, ".md", existing)
}

/// Percent-encodes each path segment per RFC 3986 while preserving `/` separators.
pub fn encode_url_path(rel_path: &str) -> String {
    rel_path
        .split('/')
        .map(percent_encode_segment)
        .collect::<Vec<_>>()
        .join("/")
}

fn percent_encode_segment(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    for &b in seg.as_bytes() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(&mut out, "%{b:02X}");
        }
    }
    out
}

/// Turns `dir/note.md` (or `.board.json` / `.table.json` / `.canvas`) into
/// `dir/note.conflict-YYYYMMDD-HHMM.ext`.
pub fn conflict_path(rel_path: &str, timestamp: &str) -> String {
    let norm = rel_path.replace('\\', "/");
    if let Some((stem, orig_ext)) = strip_known_extension(&norm) {
        return format!("{stem}.conflict-{timestamp}{orig_ext}");
    }
    format!("{norm}.conflict-{timestamp}")
}

#[cfg(test)]
#[path = "../tests/unit/krono_core__path__tests.rs"]
mod tests;
