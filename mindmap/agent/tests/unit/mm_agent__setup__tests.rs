// mm_agent 的 setup 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/agent/src/setup.rs (mod tests)

#![allow(clippy::unwrap_used)]
use super::*;

fn mm() -> PathBuf {
    PathBuf::from("/Applications/Ramo.app/Contents/MacOS/mm")
}

#[test]
fn json_merge_keeps_other_servers_and_settings() {
    let existing = r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#;
    let merged = merge(Client::Cursor, Some(existing), &mm(), true).unwrap();
    let value: Value = serde_json::from_str(&merged).unwrap();
    assert_eq!(value["theme"], "dark");
    assert_eq!(value["mcpServers"]["other"]["command"], "x");
    assert_eq!(
        value["mcpServers"]["mindmap"]["args"],
        json!(["mcp", "--attach"])
    );
    // 原有键的顺序不变，新项排在后面。
    let keys: Vec<&String> = value["mcpServers"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["other", "mindmap"]);
    // 再合并一次结果不变。
    assert_eq!(
        merge(Client::Cursor, Some(&merged), &mm(), true).unwrap(),
        merged
    );
}

#[test]
fn json_with_comments_or_wrong_shape_is_refused() {
    assert!(merge(Client::Gemini, Some("// c\n{}"), &mm(), false).is_err());
    assert!(merge(Client::Gemini, Some("[1]"), &mm(), false).is_err());
    assert!(merge(Client::Gemini, Some(r#"{"mcpServers":3}"#), &mm(), false).is_err());
}

#[test]
fn vscode_and_zed_use_their_own_keys() {
    let v: Value =
        serde_json::from_str(&merge(Client::VsCode, None, &mm(), false).unwrap()).unwrap();
    assert_eq!(v["servers"]["mindmap"]["type"], "stdio");
    let z: Value = serde_json::from_str(&snippet(Client::Zed, &mm(), false)).unwrap();
    assert_eq!(z["context_servers"]["mindmap"]["command"], json!(mm()));
}

#[test]
fn toml_merge_replaces_only_our_section() {
    let existing = "model = \"o3\"\n\n[mcp_servers.mindmap]\ncommand = \"old\"\nargs = []\n\n[mcp_servers.mindmap.env]\nA = \"1\"\n\n[mcp_servers.other]\ncommand = \"y\"\n";
    let merged = merge(Client::Codex, Some(existing), &mm(), true).unwrap();
    assert!(merged.starts_with("model = \"o3\"\n"));
    assert!(merged.contains("[mcp_servers.other]\ncommand = \"y\""));
    assert!(!merged.contains("old"));
    assert!(!merged.contains("A = \"1\""));
    assert_eq!(merged.matches("[mcp_servers.mindmap]").count(), 1);
    assert!(merged.contains("args = [\"mcp\", \"--attach\"]"));
    assert_eq!(
        merge(Client::Codex, Some(&merged), &mm(), true).unwrap(),
        merged
    );
    let commented = "[mcp_servers.mindmap] # 导图\ncommand = \"old\"\n";
    let merged = merge(Client::Codex, Some(commented), &mm(), true).unwrap();
    assert_eq!(merged.matches("[mcp_servers.mindmap]").count(), 1);
    assert!(!merged.contains("old"));
    let fresh = merge(Client::Codex, None, &mm(), false).unwrap();
    assert_eq!(
        fresh,
        "[mcp_servers.mindmap]\ncommand = \"/Applications/Ramo.app/Contents/MacOS/mm\"\nargs = [\"mcp\"]\n"
    );
}

#[test]
fn paths_follow_each_platform() {
    let mac = Env {
        home: Some("/Users/u".into()),
        appdata: None,
        macos: true,
        windows: false,
    };
    assert_eq!(
        Client::ClaudeDesktop.config_path(&mac).unwrap(),
        PathBuf::from("/Users/u/Library/Application Support/Claude/claude_desktop_config.json")
    );
    let win = Env {
        home: Some("C:/Users/u".into()),
        appdata: Some("C:/Users/u/AppData/Roaming".into()),
        macos: false,
        windows: true,
    };
    assert_eq!(
        Client::VsCode.config_path(&win).unwrap(),
        PathBuf::from("C:/Users/u/AppData/Roaming/Code/User/mcp.json")
    );
    assert!(Client::Zed.config_path(&mac).is_none());
}

#[test]
fn claude_code_snippet_quotes_paths_with_spaces() {
    let line = snippet(
        Client::ClaudeCode,
        Path::new("/Applications/My Apps/mm"),
        true,
    );
    assert_eq!(
        line,
        "claude mcp add --scope user mindmap -- '/Applications/My Apps/mm' mcp --attach"
    );
}

#[test]
fn write_backs_up_and_merges_into_a_real_file() {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).unwrap();
    let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let home = std::env::temp_dir().join(format!("mm-setup-{name}"));
    let env = Env {
        home: Some(home.clone()),
        appdata: None,
        macos: true,
        windows: false,
    };
    let path = Client::Cursor.config_path(&env).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"{"mcpServers":{"a":{"command":"b"}}}"#).unwrap();
    let written = write(Client::Cursor, &env, &mm(), false).unwrap();
    let backup = written.backup.unwrap();
    assert_eq!(
        std::fs::read_to_string(&backup).unwrap(),
        r#"{"mcpServers":{"a":{"command":"b"}}}"#
    );
    let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(value["mcpServers"]["a"]["command"], "b");
    assert_eq!(value["mcpServers"]["mindmap"]["args"], json!(["mcp"]));
    // 第二次没有变化，不再写备份。
    assert!(
        write(Client::Cursor, &env, &mm(), false)
            .unwrap()
            .backup
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn writing_keeps_links_and_private_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).unwrap();
    let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let home = std::env::temp_dir().join(format!("mm-setup-{name}"));
    let env = Env {
        home: Some(home.clone()),
        ..Env::default()
    };
    let path = Client::Cursor.config_path(&env).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let real = home.join("dotfiles.json");
    std::fs::write(&real, r#"{"token":"x"}"#).unwrap();
    std::fs::set_permissions(&real, PermissionsExt::from_mode(0o600)).unwrap();
    symlink(&real, &path).unwrap();
    let backup = write(Client::Cursor, &env, &mm(), false).unwrap().backup;
    assert!(path.symlink_metadata().unwrap().is_symlink());
    assert!(std::fs::read_to_string(&real).unwrap().contains("mindmap"));
    for file in [real, backup.unwrap()] {
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{}", file.display());
    }
    let _ = std::fs::remove_dir_all(&home);
}
