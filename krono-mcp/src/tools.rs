//! MCP 工具：暴露给模型的工具实现。（AI 补充的中文注释）
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, UNIX_EPOCH};

use krono_core::index_schema::{DirScope, NOTES_FTS_SELECT, NOTES_TABLE, SQLITE_BUSY_TIMEOUT_MS};
use krono_core::mcp_policy::{
    append_to_markdown, extract_search_snippet, slice_markdown_for_read, McpPolicy,
};
use krono_core::note::{parse_tags_value, NoteDocument};
use krono_core::path::{path_in_dir, vault_file_stem};
use krono_core::search::{
    build_fts5_match_expr, matches_path_filters, matches_status_filters, matches_tag_filters,
    parse_search_query, ParsedSearchQuery,
};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::{json, Value};
use walkdir::WalkDir;

const MAX_READ_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_READ_RETURN_BYTES: usize = 64 * 1024;
const DEFAULT_SEARCH_LIMIT: usize = 15;
const HARD_SEARCH_LIMIT: usize = 50;
const STALE_SCAN_TTL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
struct DiskNoteStamp {
    path: String,
    modified_ms: i64,
    size: u64,
}

#[derive(Debug, Clone, Serialize)]
/// 结构体：文件 Entry。
pub struct FileEntry {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
/// 结构体：搜索结果 Item。
pub struct SearchResultItem {
    pub path: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub snippet: String,
}

struct StaleScanCache {
    checked_at: Instant,
    db_stamp: (u64, u64),
    folder_filter: Option<String>,
    stale_paths: Vec<String>,
}

/// 结构体：库 Sandbox。
pub struct VaultSandbox {
    canonical_vault: PathBuf,
    policy: McpPolicy,
    index_conn: Mutex<Option<Connection>>,
    dirty_written_paths: Mutex<HashSet<String>>,
    stale_scan_cache: Mutex<Option<StaleScanCache>>,
    #[cfg(test)]
    disk_walk_count: AtomicU64,
}

impl VaultSandbox {
    /// 新建。
    pub fn new(vault_root: PathBuf, policy: McpPolicy) -> Result<Self, String> {
        let canonical_vault = fs::canonicalize(&vault_root)
            .map_err(|e| format!("failed to resolve vault '{}': {e}", vault_root.display()))?;
        if !canonical_vault.is_dir() {
            return Err(format!(
                "vault path is not a directory: {}",
                canonical_vault.display()
            ));
        }
        Ok(Self {
            canonical_vault,
            policy,
            index_conn: Mutex::new(None),
            dirty_written_paths: Mutex::new(HashSet::new()),
            stale_scan_cache: Mutex::new(None),
            #[cfg(test)]
            disk_walk_count: AtomicU64::new(0),
        })
    }

    /// policy。
    pub fn policy(&self) -> &McpPolicy {
        &self.policy
    }

    fn verify_canonical_inside_allowed(&self, canonical_target: &Path) -> Result<(), String> {
        if !canonical_target.starts_with(&self.canonical_vault) {
            return Err("access denied: path escapes vault root via symlink".to_string());
        }
        if self.policy.allow_all() {
            return Ok(());
        }
        for dir in self.policy.allowed_dirs() {
            if let Ok(canon_dir) = fs::canonicalize(self.canonical_vault.join(dir)) {
                if canonical_target.starts_with(&canon_dir) {
                    return Ok(());
                }
            }
        }
        Err("access denied: resolved path is outside --allow-dir".to_string())
    }

    fn resolve_existing_read_path(&self, raw_rel: &str) -> Result<(String, PathBuf), String> {
        let rel = self.policy.check_read_path(raw_rel)?;
        let candidate = self.canonical_vault.join(&rel);
        let canonical = fs::canonicalize(&candidate)
            .map_err(|e| format!("note not found or unreadable '{rel}': {e}"))?;
        self.verify_canonical_inside_allowed(&canonical)?;
        if !canonical.is_file() {
            return Err(format!("not a regular file: {rel}"));
        }
        Ok((rel, canonical))
    }

    fn reject_symlinks_along_rel(&self, rel: &str) -> Result<(), String> {
        let mut cur = self.canonical_vault.clone();
        for seg in rel.split('/') {
            cur.push(seg);
            if let Ok(meta) = fs::symlink_metadata(&cur) {
                if meta.file_type().is_symlink() {
                    return Err(format!("symlinks are not allowed in write path: {rel}"));
                }
            }
        }
        Ok(())
    }

    fn resolve_write_path(&self, raw_rel: &str) -> Result<(String, PathBuf), String> {
        let rel = self.policy.check_write_path(raw_rel)?;
        self.reject_symlinks_along_rel(&rel)?;
        let target = self.canonical_vault.join(&rel);
        if target.exists() {
            let canonical = fs::canonicalize(&target)
                .map_err(|e| format!("cannot resolve target '{rel}': {e}"))?;
            self.verify_canonical_inside_allowed(&canonical)?;
            if !canonical.is_file() {
                return Err(format!("target is not a regular file: {rel}"));
            }
            return Ok((rel, canonical));
        }

        // For new files, verify the nearest existing ancestor stays inside canonical_vault.
        let mut ancestor = target
            .parent()
            .unwrap_or(&self.canonical_vault)
            .to_path_buf();
        while !ancestor.exists() {
            let Some(parent) = ancestor.parent() else {
                break;
            };
            ancestor = parent.to_path_buf();
        }
        let canon_ancestor = fs::canonicalize(&ancestor)
            .map_err(|e| format!("cannot resolve parent directory for '{rel}': {e}"))?;
        if !canon_ancestor.starts_with(&self.canonical_vault) {
            return Err("access denied: target parent escapes vault root".to_string());
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create parent dir: {e}"))?;
            let canon_parent = fs::canonicalize(parent)
                .map_err(|e| format!("cannot resolve created parent '{rel}': {e}"))?;
            self.verify_canonical_inside_allowed(&canon_parent)?;
        }
        Ok((rel, target))
    }

    fn collect_allowed_file_stamps(
        &self,
        folder: Option<&str>,
    ) -> Result<Vec<DiskNoteStamp>, String> {
        if self.policy.is_fail_closed() {
            return Ok(Vec::new());
        }

        let roots: Vec<PathBuf> = if let Some(f) = folder {
            let clean = self.policy.is_rel_dir_allowed(f)?;
            vec![self.canonical_vault.join(clean)]
        } else if self.policy.allow_all() {
            vec![self.canonical_vault.clone()]
        } else {
            self.policy
                .allowed_dirs()
                .iter()
                .map(|d| self.canonical_vault.join(d))
                .collect()
        };

        let mut entries: BTreeMap<String, (i64, u64)> = BTreeMap::new();
        for root in roots {
            if !root.is_dir() {
                continue;
            }
            let walker = WalkDir::new(&root)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| {
                    if e.depth() == 0 {
                        return true;
                    }
                    let name = e.file_name().to_string_lossy();
                    !name.starts_with('.')
                });

            for entry in walker.flatten() {
                if !entry.file_type().is_file() {
                    continue;
                }
                let Ok(rel_os) = entry.path().strip_prefix(&self.canonical_vault) else {
                    continue;
                };
                let rel = rel_os.to_string_lossy().replace('\\', "/");
                if !self.policy.is_rel_path_allowed(&rel) {
                    continue;
                }
                let Ok(canonical) = fs::canonicalize(entry.path()) else {
                    continue;
                };
                if self.verify_canonical_inside_allowed(&canonical).is_err() {
                    continue;
                }
                let (modified_ms, size) = entry
                    .metadata()
                    .map(|m| {
                        let ms = m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0);
                        (ms, m.len())
                    })
                    .unwrap_or((0, 0));
                entries.insert(rel, (modified_ms, size));
            }
        }

        Ok(entries
            .into_iter()
            .map(|(path, (modified_ms, size))| DiskNoteStamp {
                path,
                modified_ms,
                size,
            })
            .collect())
    }

    fn collect_allowed_files(&self, folder: Option<&str>) -> Result<Vec<FileEntry>, String> {
        Ok(self
            .collect_allowed_file_stamps(folder)?
            .into_iter()
            .map(|s| FileEntry {
                path: s.path,
                size: s.size,
            })
            .collect())
    }

    /// 列出 files。
    pub fn list_files(&self, folder: Option<&str>) -> Result<Value, String> {
        if self.policy.is_fail_closed() {
            return Ok(json!({
                "files": [],
                "fail_closed": true,
                "note": "No directories allowed (pass --allow-dir or --allow-all)"
            }));
        }
        let files = self.collect_allowed_files(folder)?;
        Ok(json!({
            "count": files.len(),
            "files": files
        }))
    }

    /// 读取。
    pub fn read(&self, path: &str, max_lines: Option<usize>) -> Result<Value, String> {
        let (rel, canonical) = self.resolve_existing_read_path(path)?;
        let meta = fs::metadata(&canonical).map_err(|e| format!("stat '{rel}': {e}"))?;
        if meta.len() > MAX_READ_FILE_BYTES {
            return Err(format!(
                "file '{rel}' exceeds 2 MiB safety limit ({} bytes)",
                meta.len()
            ));
        }
        let raw = fs::read_to_string(&canonical)
            .map_err(|e| format!("failed to read '{rel}' as UTF-8: {e}"))?;
        let slice = slice_markdown_for_read(&raw, max_lines, MAX_READ_RETURN_BYTES);
        Ok(json!({
            "path": rel,
            "content": slice.content,
            "total_lines": slice.total_lines,
            "returned_lines": slice.returned_lines,
            "truncated": slice.truncated
        }))
    }

    /// 追加。
    pub fn append(
        &self,
        path: &str,
        content: &str,
        heading: Option<&str>,
    ) -> Result<Value, String> {
        let (rel, target) = self.resolve_write_path(path)?;
        let existing = if target.exists() {
            fs::read_to_string(&target)
                .map_err(|e| format!("failed to read '{rel}' before append: {e}"))?
        } else {
            String::new()
        };
        let updated = append_to_markdown(&existing, content, heading);
        write_file_atomic(&target, updated.as_bytes())?;
        if let Ok(mut dirty) = self.dirty_written_paths.lock() {
            dirty.insert(rel.clone());
        }
        Ok(json!({
            "path": rel,
            "bytes_written": updated.len(),
            "heading": heading
        }))
    }

    /// 搜索。
    pub fn search(
        &self,
        query: &str,
        limit: Option<usize>,
        folder: Option<&str>,
    ) -> Result<Value, String> {
        let limit = limit
            .unwrap_or(DEFAULT_SEARCH_LIMIT)
            .clamp(1, HARD_SEARCH_LIMIT);
        let folder_filter = match folder {
            Some(f) if !f.trim().is_empty() => Some(self.policy.is_rel_dir_allowed(f)?),
            _ => None,
        };
        if self.policy.is_fail_closed() {
            return Ok(json!({ "hits": [], "source": "fail_closed" }));
        }

        let parsed = parse_search_query(query);
        if let Some(hits) = self.search_via_index(&parsed, limit, folder_filter.as_deref()) {
            return Ok(json!({
                "count": hits.len(),
                "source": "index.db",
                "hits": hits
            }));
        }

        let hits = self.search_via_walk(&parsed, limit, folder_filter.as_deref())?;
        Ok(json!({
            "count": hits.len(),
            "source": "vault_walk",
            "hits": hits
        }))
    }

    fn match_disk_file(
        &self,
        rel_path: &str,
        parsed: &ParsedSearchQuery,
    ) -> Option<SearchResultItem> {
        let (rel, canonical) = self.resolve_existing_read_path(rel_path).ok()?;
        if !matches_path_filters(&rel, &parsed.paths) {
            return None;
        }
        let meta = fs::metadata(&canonical).ok()?;
        if meta.len() > MAX_READ_FILE_BYTES {
            return None;
        }
        let raw = fs::read_to_string(&canonical).ok()?;
        let doc = NoteDocument::parse(&raw, vault_file_stem(&rel));
        let tags = &doc.frontmatter.tags;
        if !matches_tag_filters(tags, &parsed.tags, true) {
            return None;
        }
        let status_str = doc.frontmatter.status.map(|s| s.as_yaml_str().to_string());
        if !matches_status_filters(status_str.as_deref(), &parsed.statuses) {
            return None;
        }
        if !parsed.terms.is_empty() {
            let haystack = format!(
                "{}\n{}\n{}",
                doc.frontmatter.title,
                tags.join(" "),
                doc.body
            )
            .to_lowercase();
            if !parsed
                .terms
                .iter()
                .all(|t| haystack.contains(&t.to_lowercase()))
            {
                return None;
            }
        }
        let snippet = extract_search_snippet(&doc.body, &parsed.terms, 180);
        Some(SearchResultItem {
            path: rel,
            title: doc.frontmatter.title,
            status: status_str,
            tags: tags.clone(),
            snippet,
        })
    }

    fn load_db_note_stamps(
        conn: &Connection,
        dir_clause: &str,
        dir_params: &[rusqlite::types::Value],
    ) -> HashMap<String, (i64, Option<u64>)> {
        let mut map = HashMap::new();
        let sql_with_size = format!(
            "SELECT n.path, n.modified, n.size FROM {NOTES_TABLE} n WHERE n.encrypted = 0{dir_clause}"
        );
        if let Ok(mut stmt) = conn.prepare(&sql_with_size) {
            if let Ok(mut rows) = stmt.query(rusqlite::params_from_iter(dir_params.iter())) {
                while let Ok(Some(row)) = rows.next() {
                    if let (Ok(p), Ok(m), Ok(sz)) = (
                        row.get::<_, String>(0),
                        row.get::<_, i64>(1),
                        row.get::<_, i64>(2),
                    ) {
                        map.insert(p, (m, Some(sz.max(0) as u64)));
                    }
                }
                return map;
            }
        }
        let sql_no_size = format!(
            "SELECT n.path, n.modified FROM {NOTES_TABLE} n WHERE n.encrypted = 0{dir_clause}"
        );
        if let Ok(mut stmt) = conn.prepare(&sql_no_size) {
            if let Ok(mut rows) = stmt.query(rusqlite::params_from_iter(dir_params.iter())) {
                while let Ok(Some(row)) = rows.next() {
                    if let (Ok(p), Ok(m)) = (row.get::<_, String>(0), row.get::<_, i64>(1)) {
                        map.insert(p, (m, None));
                    }
                }
            }
        }
        map
    }

    fn search_via_index(
        &self,
        parsed: &ParsedSearchQuery,
        limit: usize,
        folder_filter: Option<&str>,
    ) -> Option<Vec<SearchResultItem>> {
        let db_path = self.canonical_vault.join(".krono").join("index.db");
        let mut conn_guard = self.index_conn.lock().ok()?;
        if !db_path.is_file() {
            *conn_guard = None;
            return None;
        }
        if conn_guard.is_none() {
            let opened = Connection::open_with_flags(
                &db_path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .ok()?;
            let _ = opened.busy_timeout(Duration::from_millis(SQLITE_BUSY_TIMEOUT_MS));
            *conn_guard = Some(opened);
        }
        let res = {
            let conn = conn_guard.as_ref()?;
            self.run_index_query(conn, parsed, limit, folder_filter)
        };
        if res.is_none() {
            // Drop cached connection on SQL/schema failure so next call can reopen cleanly.
            *conn_guard = None;
        }
        res
    }

    fn index_db_stamp(&self) -> (u64, u64) {
        let krono_dir = self.canonical_vault.join(".krono");
        let file_stamp = |name: &str| -> (u64, u64) {
            let Ok(meta) = fs::metadata(krono_dir.join(name)) else {
                return (0, 0);
            };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64);
            (mtime, meta.len())
        };
        let (m1, s1) = file_stamp("index.db");
        let (m2, s2) = file_stamp("index.db-wal");
        (m1.max(m2), s1.wrapping_add(s2))
    }

    fn run_index_query(
        &self,
        conn: &Connection,
        parsed: &ParsedSearchQuery,
        limit: usize,
        folder_filter: Option<&str>,
    ) -> Option<Vec<SearchResultItem>> {
        let dir_scope = match folder_filter {
            Some(dir) => DirScope::for_dirs(&[dir]),
            None if self.policy.allow_all() => DirScope::unrestricted(),
            None => {
                let allowed: Vec<&str> = self
                    .policy
                    .allowed_dirs()
                    .iter()
                    .map(String::as_str)
                    .collect();
                DirScope::for_dirs(&allowed)
            }
        };
        let dir_params: Vec<rusqlite::types::Value> = dir_scope
            .params
            .iter()
            .cloned()
            .map(rusqlite::types::Value::Text)
            .collect();

        let db_stamp = self.index_db_stamp();
        let cached_stale: Option<Vec<String>> = self.stale_scan_cache.lock().ok().and_then(|g| {
            let c = g.as_ref()?;
            if c.db_stamp == db_stamp
                && c.folder_filter.as_deref() == folder_filter
                && c.checked_at.elapsed() < STALE_SCAN_TTL
            {
                Some(c.stale_paths.clone())
            } else {
                None
            }
        });

        let mut stale_paths = HashSet::new();
        let mut hits = Vec::new();
        let mut seen_paths = HashSet::new();

        if let Some(cached_list) = cached_stale {
            for p in cached_list {
                stale_paths.insert(p);
            }
            if let Ok(dirty) = self.dirty_written_paths.lock() {
                for p in dirty.iter() {
                    if folder_filter.is_none_or(|dir| path_in_dir(p, dir)) {
                        stale_paths.insert(p.clone());
                    }
                }
            }
            for path in &stale_paths {
                if hits.len() >= limit {
                    break;
                }
                if let Some(item) = self.match_disk_file(path, parsed) {
                    seen_paths.insert(item.path.clone());
                    hits.push(item);
                }
            }
        } else {
            #[cfg(test)]
            self.disk_walk_count.fetch_add(1, Ordering::Relaxed);
            let disk_stamps = self.collect_allowed_file_stamps(folder_filter).ok()?;
            let db_stamps = Self::load_db_note_stamps(conn, &dir_scope.clause, &dir_params);

            for f in &disk_stamps {
                let is_stale = match db_stamps.get(&f.path) {
                    None => true,
                    Some(&(db_mod, db_size)) => {
                        f.modified_ms > db_mod || db_size.is_some_and(|s| s != f.size)
                    }
                };
                if is_stale {
                    stale_paths.insert(f.path.clone());
                    if hits.len() < limit {
                        if let Some(item) = self.match_disk_file(&f.path, parsed) {
                            seen_paths.insert(item.path.clone());
                            hits.push(item);
                        }
                    }
                }
            }

            if let Ok(mut dirty) = self.dirty_written_paths.lock() {
                dirty.retain(|p| stale_paths.contains(p));
            }
            if let Ok(mut cache) = self.stale_scan_cache.lock() {
                *cache = Some(StaleScanCache {
                    checked_at: Instant::now(),
                    db_stamp,
                    folder_filter: folder_filter.map(str::to_string),
                    stale_paths: stale_paths.iter().cloned().collect(),
                });
            }
        }

        if hits.len() >= limit {
            return Some(hits);
        }

        let fts_expr = build_fts5_match_expr(&parsed.terms);
        let mut query_params: Vec<rusqlite::types::Value> = Vec::new();
        let mut sql = if let Some(expr) = fts_expr {
            query_params.push(rusqlite::types::Value::Text(expr));
            String::from(NOTES_FTS_SELECT)
        } else {
            format!(
                "SELECT n.path, n.title, n.status, n.tags, n.excerpt
                 FROM {NOTES_TABLE} n
                 WHERE n.encrypted = 0"
            )
        };

        sql.push_str(&dir_scope.clause);
        query_params.extend(
            dir_scope
                .params
                .iter()
                .cloned()
                .map(rusqlite::types::Value::Text),
        );

        if !parsed.statuses.is_empty() {
            let placeholders = vec!["?"; parsed.statuses.len()].join(", ");
            sql.push_str(&format!(" AND LOWER(TRIM(n.status)) IN ({placeholders})"));
            for st in &parsed.statuses {
                query_params.push(rusqlite::types::Value::Text(st.to_lowercase()));
            }
        }

        if !query_params.is_empty() && !parsed.terms.is_empty() {
            sql.push_str(" ORDER BY bm25(notes_fts) ASC, n.modified DESC");
        } else {
            sql.push_str(" ORDER BY n.modified DESC");
        }

        let mut stmt = conn.prepare(&sql).ok()?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(query_params.iter()))
            .ok()?;

        while let Ok(Some(row)) = rows.next() {
            let Ok(path) = row.get::<_, String>(0) else {
                continue;
            };
            if stale_paths.contains(&path) || seen_paths.contains(&path) {
                continue;
            }
            let title = row.get::<_, String>(1).unwrap_or_default();
            let status = row.get::<_, String>(2).unwrap_or_default();
            let tags_raw = row.get::<_, String>(3).unwrap_or_default();
            let excerpt = row.get::<_, String>(4).unwrap_or_default();

            if !self.policy.is_rel_path_allowed(&path) {
                continue;
            }
            if let Some(dir) = folder_filter {
                if !path_in_dir(&path, dir) {
                    continue;
                }
            }
            if !matches_path_filters(&path, &parsed.paths) {
                continue;
            }
            let tags = parse_tags_value(&tags_raw);
            if !matches_tag_filters(&tags, &parsed.tags, true) {
                continue;
            }
            let status_opt = (!status.trim().is_empty()).then_some(status);
            if !matches_status_filters(status_opt.as_deref(), &parsed.statuses) {
                continue;
            }
            // Defense in depth: confirm file exists and does not escape via symlink.
            let Ok((_, canonical)) = self.resolve_existing_read_path(&path) else {
                continue;
            };
            let snippet = if parsed.terms.is_empty() {
                extract_search_snippet(&excerpt, &[], 180)
            } else if fs::metadata(&canonical).is_ok_and(|m| m.len() <= MAX_READ_FILE_BYTES) {
                match fs::read_to_string(&canonical) {
                    Ok(raw) => {
                        let doc = NoteDocument::parse(&raw, vault_file_stem(&path));
                        extract_search_snippet(&doc.body, &parsed.terms, 180)
                    }
                    Err(_) => extract_search_snippet(&excerpt, &parsed.terms, 180),
                }
            } else {
                extract_search_snippet(&excerpt, &parsed.terms, 180)
            };
            seen_paths.insert(path.clone());
            hits.push(SearchResultItem {
                path,
                title,
                status: status_opt,
                tags,
                snippet,
            });
            if hits.len() >= limit {
                break;
            }
        }
        Some(hits)
    }

    fn search_via_walk(
        &self,
        parsed: &ParsedSearchQuery,
        limit: usize,
        folder_filter: Option<&str>,
    ) -> Result<Vec<SearchResultItem>, String> {
        let files = self.collect_allowed_file_stamps(folder_filter)?;
        let mut hits = Vec::new();

        for file in files {
            if let Some(item) = self.match_disk_file(&file.path, parsed) {
                hits.push(item);
                if hits.len() >= limit {
                    break;
                }
            }
        }

        Ok(hits)
    }
}

static MCP_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn write_file_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "target path has no parent directory".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("create parent dir: {e}"))?;
    let fname = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("note");
    let seq = MCP_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{fname}.tmp.{}.{seq}", std::process::id()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(format!("write temp file: {e}"));
    }

    if let Err(e) = replace_file_atomic(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("rename temp file: {e}"));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn replace_file_atomic(tmp: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(
            lp_existing_file_name: *const u16,
            lp_new_file_name: *const u16,
            dw_flags: u32,
        ) -> i32;
    }

    let mut src_w: Vec<u16> = tmp.as_os_str().encode_wide().collect();
    let mut dst_w: Vec<u16> = target.as_os_str().encode_wide().collect();
    if src_w.contains(&0) || dst_w.contains(&0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "path contains interior NUL",
        ));
    }
    src_w.push(0);
    dst_w.push(0);

    const MAX_ATTEMPTS: u32 = 12;
    for attempt in 0..MAX_ATTEMPTS {
        // SAFETY: Both pointers refer to valid, NUL-terminated UTF-16 buffers with
        // no interior NULs that stay alive for the duration of `MoveFileExW`, and
        // Win32 `MoveFileExW` does not retain either pointer after returning.
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        let err = std::io::Error::last_os_error();
        let retryable = err.kind() == std::io::ErrorKind::PermissionDenied
            || matches!(err.raw_os_error(), Some(5 | 32));
        if retryable && attempt + 1 < MAX_ATTEMPTS {
            let backoff_ms = 5 * (attempt + 1).min(5) as u64;
            std::thread::sleep(std::time::Duration::from_millis(backoff_ms));
            continue;
        }
        return Err(err);
    }
    Err(std::io::Error::other("MoveFileExW retry exhausted"))
}

#[cfg(not(target_os = "windows"))]
fn replace_file_atomic(tmp: &Path, target: &Path) -> std::io::Result<()> {
    fs::rename(tmp, target)
}

#[cfg(test)]
#[path = "../tests/unit/krono_mcp__tools__tests.rs"]
mod tests;
