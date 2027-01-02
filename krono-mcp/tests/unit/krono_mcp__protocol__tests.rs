// krono_mcp 的 protocol 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-mcp/src/protocol.rs (mod tests)

use super::*;
use krono_core::mcp_policy::McpPolicy;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static PROTO_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_vault() -> PathBuf {
    let id = PROTO_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("krono_mcp_proto_{}_{}", std::process::id(), id));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("notes")).unwrap();
    fs::write(dir.join("notes/hello.md"), "# Hello\nWorld\n").unwrap();
    dir
}

#[test]
fn lifecycle_and_readonly_vs_write_tools_list() {
    let vault = temp_vault();
    let ro_sb = VaultSandbox::new(
        vault.clone(),
        McpPolicy::new(&["notes".to_string()], false, false).unwrap(),
    )
    .unwrap();

    let init_resp: Value = serde_json::from_str(
        &handle_json_line(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            &ro_sb,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(init_resp["result"]["serverInfo"]["name"], "krono-mcp");

    assert!(handle_json_line(
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        &ro_sb
    )
    .is_none());

    let list_ro: Value = serde_json::from_str(
        &handle_json_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#, &ro_sb).unwrap(),
    )
    .unwrap();
    let ro_names: Vec<&str> = list_ro["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(ro_names, vec!["list_files", "search", "read"]);

    let append_denied: Value = serde_json::from_str(
            &handle_json_line(
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"append","arguments":{"path":"notes/hello.md","content":"x"}}}"#,
                &ro_sb,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(append_denied["error"]["code"], -32601);

    let rw_sb = VaultSandbox::new(
        vault.clone(),
        McpPolicy::new(&["notes".to_string()], false, true).unwrap(),
    )
    .unwrap();
    let list_rw: Value = serde_json::from_str(
        &handle_json_line(r#"{"jsonrpc":"2.0","id":4,"method":"tools/list"}"#, &rw_sb).unwrap(),
    )
    .unwrap();
    let tools_rw = list_rw["result"]["tools"].as_array().unwrap();
    assert_eq!(tools_rw.len(), 4);
    assert_eq!(tools_rw[3]["name"], "append");
    assert_eq!(tools_rw[3]["annotations"]["readOnlyHint"], false);

    let bad_json: Value =
        serde_json::from_str(&handle_json_line("{not-json", &ro_sb).unwrap()).unwrap();
    assert_eq!(bad_json["error"]["code"], -32700);

    let _ = fs::remove_dir_all(&vault);
}
