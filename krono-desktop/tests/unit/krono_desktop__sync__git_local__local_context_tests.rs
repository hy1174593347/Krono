// krono_desktop 的 sync__git_local 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/git_local.rs (mod local_context_tests)

use super::*;

fn write(path: &std::path::Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn parses_remote_urls_preferring_origin() {
    let config = "[core]\n\trepositoryformatversion = 0\n\
                      [remote \"other\"]\n\turl = https://example.com/a/b.git\n\
                      [remote \"origin\"]\n\turl = http://175.178.7.193:3456/hy/local_game_data.git\n\
                      [branch \"main\"]\n\tremote = origin\n";
    assert_eq!(
        parse_git_config_remote_url(config),
        "http://175.178.7.193:3456/hy/local_game_data.git"
    );
    let no_origin = "[remote \"upstream\"]\n\turl = git@gitlab.com:group/proj.git\n";
    assert_eq!(
        parse_git_config_remote_url(no_origin),
        "git@gitlab.com:group/proj.git"
    );
    assert_eq!(parse_git_config_remote_url("[core]\n\tpathed = 1\n"), "");
}

#[test]
fn detects_enclosing_repo_and_subdirectory_prefix() {
    let dir = std::env::temp_dir().join(format!("krono_git_ctx_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let vault = dir.join("local_game_data").join("Krono");
    write(
        &dir.join("local_game_data").join(".git").join("config"),
        "[remote \"origin\"]\n\turl = http://175.178.7.193:3456/hy/local_game_data.git\n",
    );
    write(
        &dir.join("local_game_data").join(".git").join("HEAD"),
        "ref: refs/heads/main\n",
    );
    write(&vault.join("note.md"), "# hi\n");

    let ctx = detect_local_git_context(&vault).expect("context");
    assert_eq!(ctx.prefix, "Krono");
    assert_eq!(ctx.branch.as_deref(), Some("main"));
    assert_eq!(
        ctx.remote_url,
        "http://175.178.7.193:3456/hy/local_game_data.git"
    );
    let root_ctx = detect_local_git_context(&dir.join("local_game_data")).unwrap();
    assert!(root_ctx.prefix.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn repo_prefix_requires_remote_match() {
    let dir = std::env::temp_dir().join(format!("krono_git_prefix_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let vault = dir.join("repo").join("vault");
    write(
        &dir.join("repo").join(".git").join("config"),
        "[remote \"origin\"]\n\turl = https://gitea.example.com/hy/data.git\n",
    );
    write(&vault.join("a.md"), "x\n");

    assert_eq!(
        resolve_repo_prefix(&vault, "https://gitea.example.com/hy/data.git"),
        "vault"
    );
    assert_eq!(
        resolve_repo_prefix(&vault, "gitea.example.com/hy/data"),
        "vault"
    );
    assert!(resolve_repo_prefix(&vault, "someone/else").is_empty());
    assert!(resolve_repo_prefix(&vault, "https://github.com/hy/other.git").is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gitignore_covers_matches_common_spellings() {
    assert!(gitignore_covers(".krono/\n", ".krono/"));
    assert!(gitignore_covers("/.krono\n", ".krono/"));
    assert!(gitignore_covers("# comment\n.kRONO/\n", ".krono/"));
    assert!(!gitignore_covers("*.log\nnotes/\n", ".krono/"));
    assert!(!gitignore_covers("", ".trash/"));
}

#[test]
fn ensure_gitignore_creates_completes_and_is_idempotent() {
    let dir = std::env::temp_dir().join(format!("krono_gitignore_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Creates the file with both entries.
    ensure_gitignore_in(&dir);
    let content = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
    assert!(gitignore_covers(&content, ".krono/"));
    assert!(gitignore_covers(&content, ".trash/"));

    // Idempotent: no duplicates on a second run.
    ensure_gitignore_in(&dir);
    let content2 = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
    assert_eq!(content, content2);

    // Completes a partial file, preserving existing lines.
    let dir2 = std::env::temp_dir().join(format!("krono_gitignore2_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir2);
    std::fs::create_dir_all(&dir2).unwrap();
    std::fs::write(dir2.join(".gitignore"), "*.log\n.trash").unwrap();
    ensure_gitignore_in(&dir2);
    let content3 = std::fs::read_to_string(dir2.join(".gitignore")).unwrap();
    assert!(content3.starts_with("*.log\n.trash\n"));
    assert!(gitignore_covers(&content3, ".krono/"));

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn repo_marker_root_accepts_github_dir_and_stops_at_none() {
    let dir = std::env::temp_dir().join(format!("krono_marker_root_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let vault = dir.join("a").join("b");
    std::fs::create_dir_all(vault.join(".github")).unwrap();

    // The vault itself has `.github` -> it is its own repo root.
    assert_eq!(
        find_repo_marker_root(&vault).as_deref(),
        Some(vault.as_path())
    );

    // An ancestor with `.git` wins over nothing; nothing above -> None.
    let dir2 = std::env::temp_dir().join(format!("krono_marker_root2_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir2);
    let vault2 = dir2.join("x").join("vault");
    std::fs::create_dir_all(vault2.join("sub")).unwrap();
    assert_eq!(find_repo_marker_root(&vault2), None);
    std::fs::create_dir_all(dir2.join("x").join(".git")).unwrap();
    assert_eq!(
        find_repo_marker_root(&vault2).as_deref(),
        Some(dir2.join("x").as_path())
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}
