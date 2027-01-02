// krono_desktop 的 sync__github 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/github.rs (mod repo_prefix_tests)

use super::{join_repo_path, strip_remote_tree, strip_repo_prefix, RemoteTree};
use std::collections::HashMap;

#[test]
fn empty_prefix_is_identity() {
    assert_eq!(join_repo_path("", "a/b.md"), "a/b.md");
    assert_eq!(
        strip_repo_prefix("", "LightNote/x.md"),
        Some("LightNote/x.md")
    );
    let tree = RemoteTree {
        hashes: HashMap::from([("a.md".to_string(), "s".to_string())]),
        sizes: HashMap::from([("a.md".to_string(), 1u64)]),
    };
    let stripped = strip_remote_tree("", tree);
    assert_eq!(stripped.hashes.get("a.md").map(String::as_str), Some("s"));
}

#[test]
fn prefix_maps_and_filters_remote_paths() {
    assert_eq!(join_repo_path("Krono", "note.md"), "Krono/note.md");
    assert_eq!(strip_repo_prefix("Krono", "Krono/note.md"), Some("note.md"));
    // A sibling directory entry must not be mistaken for the prefix.
    assert_eq!(strip_repo_prefix("Krono", "Kronofoo/x.md"), None);
    assert_eq!(strip_repo_prefix("Krono", "LightNote/tasks.ndjson"), None);

    let tree = RemoteTree {
        hashes: HashMap::from([
            ("Krono/note.md".to_string(), "s1".to_string()),
            ("Krono/assets/img.png".to_string(), "s2".to_string()),
            ("LightNote/tasks.ndjson".to_string(), "s3".to_string()),
        ]),
        sizes: HashMap::from([
            ("Krono/note.md".to_string(), 10u64),
            ("LightNote/tasks.ndjson".to_string(), 20u64),
        ]),
    };
    let stripped = strip_remote_tree("Krono", tree);
    assert_eq!(stripped.hashes.len(), 2);
    assert_eq!(
        stripped.hashes.get("note.md").map(String::as_str),
        Some("s1")
    );
    assert_eq!(
        stripped.hashes.get("assets/img.png").map(String::as_str),
        Some("s2")
    );
    assert_eq!(stripped.sizes.len(), 1);
    assert_eq!(stripped.sizes.get("note.md"), Some(&10u64));
}
