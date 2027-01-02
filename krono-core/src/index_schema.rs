//! Shared contract for the `.krono/index.db` vault index.
//!
//! `krono-desktop` owns the database (WAL, writes) and `krono-mcp` opens it read-only.
//! Both sides use the DDL and query text below, so a schema change cannot silently
//! desynchronise them: MCP would otherwise fall back to walking the disk.
//!
//! No `rusqlite` here: this crate stays free of storage dependencies.
//! 索引数据库结构：SQLite 表结构定义与迁移。（AI 补充的中文注释）

/// Value stored in `meta('schema_rev')`; bump it together with a migration.
pub const SCHEMA_REV: &str = "3";

/// Wait this long for a WAL writer before returning `SQLITE_BUSY`.
pub const SQLITE_BUSY_TIMEOUT_MS: u64 = 5_000;

/// Notes table name (also used by MCP to build its stamp query).
pub const NOTES_TABLE: &str = "notes";

/// 常量：笔记 DDL。
pub const NOTES_DDL: &str = "CREATE TABLE IF NOT EXISTS notes (
                     path TEXT PRIMARY KEY,
                     title TEXT NOT NULL,
                     status TEXT NOT NULL,
                     tags TEXT NOT NULL,
                     excerpt TEXT NOT NULL,
                     modified INTEGER NOT NULL,
                     size INTEGER NOT NULL,
                     word_count INTEGER NOT NULL,
                     pinned INTEGER NOT NULL DEFAULT 0,
                     board_order INTEGER NOT NULL DEFAULT 0,
                     blob_sha TEXT NOT NULL DEFAULT '',
                     encrypted INTEGER NOT NULL DEFAULT 0
                 );";

/// 常量：笔记 FTS DDL。
pub const NOTES_FTS_DDL: &str = "CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
                     path UNINDEXED,
                     title,
                     tags,
                     body,
                     tokenize='unicode61'
                 );";

/// Encrypted notes keep metadata in `notes` (`encrypted = 1`) but never reach FTS5,
/// so this join is also the safety boundary for MCP search.
pub const NOTES_FTS_SELECT: &str = "SELECT n.path, n.title, n.status, n.tags, n.excerpt
                 FROM notes_fts
                 JOIN notes n ON n.path = notes_fts.path
                 WHERE n.encrypted = 0 AND notes_fts MATCH ?";

/// Lexicographic range scope over `n.path` for `--allow-dir` / `folder` filtering.
///
/// `dir/` .. `dir0` covers every descendant without matching the sibling prefix
/// (`notes-secret` for `notes`). No `LIKE`, so no wildcard escaping is involved;
/// directories are already validated by `mcp_policy::normalize_rel_dir`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirScope {
    pub clause: String,
    pub params: Vec<String>,
}

impl DirScope {
    /// No restriction (`--allow-all` without a folder filter).
    pub fn unrestricted() -> Self {
        Self::default()
    }

    /// Nothing is allowed (fail-closed policy / empty allow-list).
    pub fn deny_all() -> Self {
        Self {
            clause: " AND 1 = 0".to_string(),
            params: Vec::new(),
        }
    }

    /// Scope to one or more already-normalized directories. An empty slice denies everything.
    pub fn for_dirs(dirs: &[&str]) -> Self {
        if dirs.is_empty() {
            return Self::deny_all();
        }
        let mut params = Vec::with_capacity(dirs.len() * 2);
        let mut clauses = Vec::with_capacity(dirs.len());
        for dir in dirs {
            let dir = dir.trim_end_matches('/');
            debug_assert!(
                !dir.is_empty() && dir != ".",
                "allow-dir must be normalized before building a dir scope"
            );
            clauses.push("(n.path >= ? AND n.path < ?)");
            params.push(format!("{dir}/"));
            params.push(format!("{dir}0"));
        }
        Self {
            clause: format!(" AND ({})", clauses.join(" OR ")),
            params,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/krono_core__index_schema__tests.rs"]
mod tests;
