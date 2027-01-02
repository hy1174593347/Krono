// krono_desktop 的 sync__github 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/github.rs (mod commit_resp_tests)

use super::GhCommitResp;

#[test]
fn accepts_github_and_gitea_commit_shapes() {
    let gh: GhCommitResp = serde_json::from_str(r#"{"sha":"a","tree":{"sha":"t1"}}"#).unwrap();
    assert_eq!(gh.tree_sha(), Some("t1"));

    let gitea: GhCommitResp = serde_json::from_str(
            r#"{"sha":"a","url":"u","commit":{"message":"m","tree":{"url":"tu","sha":"t2"}},"files":[]}"#,
        )
        .unwrap();
    assert_eq!(gitea.tree_sha(), Some("t2"));

    let broken: GhCommitResp = serde_json::from_str(r#"{"sha":"a"}"#).unwrap();
    assert_eq!(broken.tree_sha(), None);
}
