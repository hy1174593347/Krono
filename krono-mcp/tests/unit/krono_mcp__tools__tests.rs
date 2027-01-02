// krono_mcp 的 tools 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-mcp/src/tools.rs (mod tests)

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_vault() -> PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("krono_mcp_test_{}_{}", std::process::id(), id));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("notes")).unwrap();
    fs::create_dir_all(dir.join("notes-secret")).unwrap();
    fs::create_dir_all(dir.join(".krono")).unwrap();
    fs::create_dir_all(dir.join(".git")).unwrap();

    fs::write(
        dir.join("notes/plan.md"),
        "---\ntitle: План\nstatus: todo\ntags: [work, mcp]\n---\nЛокальный MCP сервер на stdio.\n",
    )
    .unwrap();
    fs::write(dir.join("notes/secret.md.enc"), "ENCRYPTED_BLOB").unwrap();
    fs::write(dir.join("notes-secret/private.md"), "Чужая папка").unwrap();
    fs::write(dir.join(".krono/internal.md"), "Internal").unwrap();
    fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    dir
}

#[test]
fn sandbox_enforces_fail_closed_allowlist_and_hides_secrets() {
    let vault = temp_vault();

    let closed_policy = McpPolicy::new(&[], false, false).unwrap();
    let closed = VaultSandbox::new(vault.clone(), closed_policy).unwrap();
    let list = closed.list_files(None).unwrap();
    assert_eq!(list["files"].as_array().unwrap().len(), 0);
    assert!(closed.read("notes/plan.md", None).is_err());

    let policy = McpPolicy::new(&["notes".to_string()], false, false).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();
    let list = sb.list_files(None).unwrap();
    let files = list["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["path"], "notes/plan.md");

    assert!(sb.read("notes/secret.md.enc", None).is_err());
    assert!(sb.read("notes-secret/private.md", None).is_err());
    assert!(sb.read("../outside.md", None).is_err());
    assert!(sb.read(".krono/internal.md", None).is_err());

    let read_res = sb.read("notes/plan.md", Some(2)).unwrap();
    assert_eq!(read_res["returned_lines"], 2);
    assert_eq!(read_res["truncated"], true);

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn search_uses_readonly_index_and_filters_encrypted_and_disallowed() {
    let vault = temp_vault();
    let db_path = vault.join(".krono").join("index.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(
            "CREATE TABLE notes (
                path TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                status TEXT NOT NULL,
                tags TEXT NOT NULL,
                excerpt TEXT NOT NULL,
                modified INTEGER NOT NULL,
                encrypted INTEGER NOT NULL DEFAULT 0
             );
             CREATE VIRTUAL TABLE notes_fts USING fts5(path UNINDEXED, title, tags, body, tokenize='unicode61');",
        )
        .unwrap();
    conn.execute(
        "INSERT INTO notes VALUES (?1, ?2, ?3, ?4, ?5, 100, 0)",
        rusqlite::params![
            "notes/plan.md",
            "План",
            "todo",
            "[\"work\",\"mcp\"]",
            "Локальный MCP"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO notes_fts VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            "notes/plan.md",
            "План",
            "work mcp",
            "Локальный MCP сервер на stdio"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO notes VALUES (?1, ?2, ?3, ?4, ?5, 100, 1)",
        rusqlite::params![
            "notes/secret.md.enc",
            "Secret",
            "todo",
            "[\"mcp\"]",
            "hidden"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO notes VALUES (?1, ?2, ?3, ?4, ?5, 100, 0)",
        rusqlite::params![
            "notes-secret/private.md",
            "Private",
            "todo",
            "[\"mcp\"]",
            "outside"
        ],
    )
    .unwrap();
    drop(conn);

    let policy = McpPolicy::new(&["notes".to_string()], false, false).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();
    let res = sb.search("tag:mcp протокол?", None, None).unwrap();
    assert_eq!(res["source"], "index.db");
    // "протокол?" is not in notes/plan.md, check matching query:
    let res2 = sb.search("tag:mcp stdio", None, None).unwrap();
    let hits = res2["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["path"], "notes/plan.md");
    assert!(res["hits"].as_array().unwrap().is_empty());

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn append_requires_allow_write_and_writes_atomically() {
    let vault = temp_vault();
    let ro_policy = McpPolicy::new(&["notes".to_string()], false, false).unwrap();
    let ro = VaultSandbox::new(vault.clone(), ro_policy).unwrap();
    assert!(ro.append("notes/plan.md", "test", None).is_err());

    let rw_policy = McpPolicy::new(&["notes".to_string()], false, true).unwrap();
    let rw = VaultSandbox::new(vault.clone(), rw_policy).unwrap();
    rw.append("notes/plan.md", "- [ ] Проверить", Some("## Итоги"))
        .unwrap();
    let content = fs::read_to_string(vault.join("notes/plan.md")).unwrap();
    assert!(content.contains("## Итоги\n- [ ] Проверить\n"));

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn search_finds_newly_appended_text_even_when_sqlite_index_is_stale() {
    let vault = temp_vault();
    let db_path = vault.join(".krono").join("index.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(
            "CREATE TABLE notes (
                path TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                status TEXT NOT NULL,
                tags TEXT NOT NULL,
                excerpt TEXT NOT NULL,
                modified INTEGER NOT NULL,
                encrypted INTEGER NOT NULL DEFAULT 0
             );
             CREATE VIRTUAL TABLE notes_fts USING fts5(path UNINDEXED, title, tags, body, tokenize='unicode61');",
        )
        .unwrap();
    conn.execute(
        "INSERT INTO notes VALUES (?1, ?2, ?3, ?4, ?5, 100, 0)",
        rusqlite::params![
            "notes/plan.md",
            "План",
            "todo",
            "[\"work\",\"mcp\"]",
            "Старый текст"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO notes_fts VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["notes/plan.md", "План", "work mcp", "Старый текст"],
    )
    .unwrap();
    drop(conn);

    let policy = McpPolicy::new(&["notes".to_string()], false, true).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();
    sb.append("notes/plan.md", "уникальный_токен_mcp", None)
        .unwrap();

    let res = sb.search("уникальный_токен_mcp", None, None).unwrap();
    assert_eq!(res["source"], "index.db");
    let hits = res["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["path"], "notes/plan.md");

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn search_with_allow_dir_is_not_starved_by_unrelated_recent_notes() {
    let vault = temp_vault();
    fs::create_dir_all(vault.join("work")).unwrap();
    fs::create_dir_all(vault.join("daily")).unwrap();
    fs::write(
        vault.join("work/roadmap.md"),
        "---\ntitle: Roadmap\nstatus: todo\ntags: [roadmap]\n---\nCore milestone\n",
    )
    .unwrap();

    let db_path = vault.join(".krono").join("index.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(
            "CREATE TABLE notes (
                path TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                status TEXT NOT NULL,
                tags TEXT NOT NULL,
                excerpt TEXT NOT NULL,
                modified INTEGER NOT NULL,
                encrypted INTEGER NOT NULL DEFAULT 0
             );
             CREATE VIRTUAL TABLE notes_fts USING fts5(path UNINDEXED, title, tags, body, tokenize='unicode61');",
        )
        .unwrap();

    // Insert work/roadmap.md with real file mtime so it isn't treated as stale,
    // and 200 newer daily notes that would starve a naive pre-filter LIMIT.
    let disk_mtime = fs::metadata(vault.join("work/roadmap.md"))
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    conn.execute(
        "INSERT INTO notes VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
        rusqlite::params![
            "work/roadmap.md",
            "Roadmap",
            "todo",
            "[\"roadmap\"]",
            "Core milestone",
            disk_mtime
        ],
    )
    .unwrap();
    for i in 0..200 {
        let p = format!("daily/2026-11-{i:03}.md");
        conn.execute(
            "INSERT INTO notes VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            rusqlite::params![
                p,
                format!("Daily {i}"),
                "todo",
                "[\"daily\"]",
                "Recent note",
                disk_mtime + 10_000 + i as i64
            ],
        )
        .unwrap();
    }
    drop(conn);

    let policy = McpPolicy::new(&["work".to_string()], false, false).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();
    let res = sb.search("tag:roadmap", Some(5), None).unwrap();
    let hits = res["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["path"], "work/roadmap.md");

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn reads_index_built_with_shared_contract_without_disk_fallback() {
    use krono_core::index_schema::{NOTES_DDL, NOTES_FTS_DDL};

    let vault = temp_vault();
    let db_path = vault.join(".krono").join("index.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(NOTES_DDL).unwrap();
    conn.execute_batch(NOTES_FTS_DDL).unwrap();

    // Fresh stamp (same mtime+size) so the hit must come from SQL, not the disk walk.
    let meta = fs::metadata(vault.join("notes/plan.md")).unwrap();
    let modified = meta
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    conn.execute(
            &format!(
                "INSERT INTO {NOTES_TABLE} (path, title, status, tags, excerpt, modified, size, word_count, pinned, board_order, blob_sha, encrypted)
                 VALUES (?1, ?2, 'todo', '[\"work\"]', '', ?3, ?4, 3, 0, 0, '', 0)"
            ),
            rusqlite::params!["notes/plan.md", "План", modified, meta.len() as i64],
        )
        .unwrap();
    conn.execute(
        "INSERT INTO notes_fts (path, title, tags, body) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            "notes/plan.md",
            "План",
            "work",
            "Локальный MCP сервер на stdio"
        ],
    )
    .unwrap();
    drop(conn);

    let policy = McpPolicy::new(&["notes".to_string()], false, false).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();

    let res = sb.search("stdio", None, None).unwrap();
    assert_eq!(res["source"], "index.db", "{res}");
    let hits = res["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["path"], "notes/plan.md");

    // Folder filter exercises the shared dir scope end-to-end.
    let filtered = sb.search("stdio", None, Some("notes")).unwrap();
    assert_eq!(filtered["source"], "index.db");
    assert_eq!(filtered["hits"].as_array().unwrap().len(), 1);

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn index_search_parses_csv_tags_from_krono_desktop_schema() {
    use krono_core::index_schema::{NOTES_DDL, NOTES_FTS_DDL};

    let vault = temp_vault();
    let db_path = vault.join(".krono").join("index.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(NOTES_DDL).unwrap();
    conn.execute_batch(NOTES_FTS_DDL).unwrap();

    let meta = fs::metadata(vault.join("notes/plan.md")).unwrap();
    let modified = meta
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    conn.execute(
            &format!(
                "INSERT INTO {NOTES_TABLE} (path, title, status, tags, excerpt, modified, size, word_count, pinned, board_order, blob_sha, encrypted)
                 VALUES (?1, ?2, 'todo', 'work, mcp', '', ?3, ?4, 3, 0, 0, '', 0)"
            ),
            rusqlite::params!["notes/plan.md", "План", modified, meta.len() as i64],
        )
        .unwrap();
    conn.execute(
        "INSERT INTO notes_fts (path, title, tags, body) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            "notes/plan.md",
            "План",
            "work, mcp",
            "Локальный MCP сервер на stdio"
        ],
    )
    .unwrap();
    drop(conn);

    let policy = McpPolicy::new(&["notes".to_string()], false, false).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();

    let res = sb.search("#work", None, None).unwrap();
    assert_eq!(res["source"], "index.db", "{res}");
    let hits = res["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "expected CSV tag 'work' to match: {res}");
    assert_eq!(hits[0]["path"], "notes/plan.md");

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn write_file_atomic_handles_concurrent_same_stem_and_overwrite() {
    let vault = temp_vault();
    let p_md = vault.join("notes/shared.md");
    let p_txt = vault.join("notes/shared.txt");
    write_file_atomic(&p_md, b"initial md").unwrap();
    write_file_atomic(&p_txt, b"initial txt").unwrap();

    let handles: Vec<_> = (0..8)
        .map(|i| {
            let target = if i % 2 == 0 {
                p_md.clone()
            } else {
                p_txt.clone()
            };
            std::thread::spawn(move || {
                for iter in 0..10 {
                    let data = format!("worker {i} iter {iter}");
                    write_file_atomic(&target, data.as_bytes()).unwrap();
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }

    let md_content = fs::read_to_string(&p_md).unwrap();
    let txt_content = fs::read_to_string(&p_txt).unwrap();
    assert!(md_content.starts_with("worker "));
    assert!(txt_content.starts_with("worker "));
    let leftover: Vec<_> = fs::read_dir(vault.join("notes"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
        .collect();
    assert!(leftover.is_empty(), "leftover tmp files: {leftover:?}");

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn index_search_skips_full_read_above_max_file_bytes() {
    use krono_core::index_schema::{NOTES_DDL, NOTES_FTS_DDL};

    let vault = temp_vault();
    let big_path = vault.join("notes/huge.md");
    let big_body = "x".repeat(MAX_READ_FILE_BYTES as usize + 64);
    fs::write(&big_path, big_body).unwrap();

    let db_path = vault.join(".krono").join("index.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(NOTES_DDL).unwrap();
    conn.execute_batch(NOTES_FTS_DDL).unwrap();

    let meta = fs::metadata(&big_path).unwrap();
    let modified = meta
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    conn.execute(
            &format!(
                "INSERT INTO {NOTES_TABLE} (path, title, status, tags, excerpt, modified, size, word_count, pinned, board_order, blob_sha, encrypted)
                 VALUES (?1, ?2, '', '[]', 'fallback excerpt for huge', ?3, ?4, 1, 0, 0, '', 0)"
            ),
            rusqlite::params!["notes/huge.md", "Huge", modified, meta.len() as i64],
        )
        .unwrap();
    conn.execute(
        "INSERT INTO notes_fts (path, title, tags, body) VALUES (?1, ?2, '', ?3)",
        rusqlite::params!["notes/huge.md", "Huge", "oversized needle"],
    )
    .unwrap();
    drop(conn);

    let policy = McpPolicy::new(&["notes".to_string()], false, false).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();

    let res = sb.search("needle", None, None).unwrap();
    let hits = res["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["snippet"], "fallback excerpt for huge");

    let _ = fs::remove_dir_all(&vault);
}

#[test]
fn repeated_search_reuses_freshness_cache_while_append_surfaces_immediately() {
    use krono_core::index_schema::{NOTES_DDL, NOTES_FTS_DDL};

    let vault = temp_vault();
    let note_path = vault.join("notes/alpha.md");
    fs::write(&note_path, "# Alpha\n\ninitial body").unwrap();

    let db_path = vault.join(".krono").join("index.db");
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch(NOTES_DDL).unwrap();
    conn.execute_batch(NOTES_FTS_DDL).unwrap();

    let meta = fs::metadata(&note_path).unwrap();
    let modified = meta
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    conn.execute(
            &format!(
                "INSERT INTO {NOTES_TABLE} (path, title, status, tags, excerpt, modified, size, word_count, pinned, board_order, blob_sha, encrypted)
                 VALUES (?1, 'Alpha', '', '[]', 'initial body', ?2, ?3, 2, 0, 0, '', 0)"
            ),
            rusqlite::params!["notes/alpha.md", modified, meta.len() as i64],
        )
        .unwrap();
    conn.execute(
            "INSERT INTO notes_fts (path, title, tags, body) VALUES ('notes/alpha.md', 'Alpha', '', 'initial body')",
            [],
        )
        .unwrap();
    drop(conn);

    let policy = McpPolicy::new(&["notes".to_string()], false, true).unwrap();
    let sb = VaultSandbox::new(vault.clone(), policy).unwrap();

    let r1 = sb.search("initial", None, None).unwrap();
    assert_eq!(r1["hits"].as_array().unwrap().len(), 1);
    assert_eq!(sb.disk_walk_count.load(Ordering::Relaxed), 1);

    let r2 = sb.search("initial", None, None).unwrap();
    assert_eq!(r2["hits"].as_array().unwrap().len(), 1);
    assert_eq!(
        sb.disk_walk_count.load(Ordering::Relaxed),
        1,
        "second search within TTL must reuse freshness scan cache"
    );

    sb.append("notes/alpha.md", "fresh_mcp_append_token", None)
        .unwrap();
    let r3 = sb.search("fresh_mcp_append_token", None, None).unwrap();
    assert_eq!(r3["hits"].as_array().unwrap().len(), 1);

    let _ = fs::remove_dir_all(&vault);
}
