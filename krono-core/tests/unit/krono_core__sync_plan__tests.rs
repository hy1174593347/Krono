// krono_core 的 sync_plan 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/sync_plan.rs (mod tests)

use super::*;

fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

#[test]
fn covers_all_three_way_merge_cases() {
    let base = map(&[
        ("same.md", "h1"),
        ("push.md", "h1"),
        ("pull.md", "h1"),
        ("conflict.md", "h1"),
        ("del_local.md", "h1"),
        ("edit_vs_del_remote.md", "h1"),
        ("del_remote.md", "h1"),
        ("del_local_vs_edit_remote.md", "h1"),
        ("both_deleted.md", "h1"),
    ]);
    let local = map(&[
        ("same.md", "h1"),
        ("push.md", "h2"),
        ("pull.md", "h1"),
        ("conflict.md", "h2"),
        ("del_local.md", "h1"),
        ("new_local.md", "h9"),
        ("edit_vs_del_remote.md", "h2"),
        ("new_both_same.md", "hs"),
        ("new_both_diff.md", "hl"),
    ]);
    let remote = map(&[
        ("same.md", "h1"),
        ("push.md", "h1"),
        ("pull.md", "h3"),
        ("conflict.md", "h3"),
        ("del_remote.md", "h1"),
        ("del_local_vs_edit_remote.md", "h3"),
        ("new_remote.md", "h8"),
        ("new_both_same.md", "hs"),
        ("new_both_diff.md", "hr"),
    ]);

    let plan = plan_sync(&base, &local, &remote);

    assert_eq!(
        plan.unchanged,
        map(&[("same.md", "h1"), ("new_both_same.md", "hs")])
    );
    assert_eq!(
        plan.ops,
        vec![
            SyncOp::Conflict {
                path: "conflict.md".into(),
                remote_sha: "h3".into(),
            },
            SyncOp::DeleteLocal("del_local.md".into()),
            SyncOp::Pull {
                path: "del_local_vs_edit_remote.md".into(),
                remote_sha: "h3".into(),
            },
            SyncOp::DeleteRemote("del_remote.md".into()),
            SyncOp::Push("edit_vs_del_remote.md".into()),
            SyncOp::Conflict {
                path: "new_both_diff.md".into(),
                remote_sha: "hr".into(),
            },
            SyncOp::Push("new_local.md".into()),
            SyncOp::Pull {
                path: "new_remote.md".into(),
                remote_sha: "h8".into(),
            },
            SyncOp::Pull {
                path: "pull.md".into(),
                remote_sha: "h3".into(),
            },
            SyncOp::Push("push.md".into()),
        ]
    );
}

#[test]
fn handles_empty_remote_rename_folder_delete_and_local_count() {
    // Initial push into empty remote
    let base_empty = map(&[]);
    let local_init = map(&[("welcome.md", "a1"), ("daily/2026-11-19.md", "b2")]);
    let remote_empty = map(&[]);
    assert_eq!(count_local_changes(&base_empty, &local_init), 2);
    let init_plan = plan_sync(&base_empty, &local_init, &remote_empty);
    assert_eq!(
        init_plan.ops,
        vec![
            SyncOp::Push("daily/2026-11-19.md".into()),
            SyncOp::Push("welcome.md".into()),
        ]
    );

    // Local rename + remote folder delete
    let base = map(&[
        ("old.md", "h1"),
        ("notes/a.md", "ha"),
        ("notes/b.md", "hb"),
        ("keep.md", "hk"),
    ]);
    let local = map(&[
        ("new.md", "h1"),
        ("notes/a.md", "ha"),
        ("notes/b.md", "hb"),
        ("keep.md", "hk2"),
    ]);
    let remote = map(&[("old.md", "h1"), ("keep.md", "hk")]);
    assert_eq!(count_local_changes(&base, &local), 3); // new.md added, old.md deleted, keep.md edited
    let plan = plan_sync(&base, &local, &remote);
    assert_eq!(
        plan.ops,
        vec![
            SyncOp::Push("keep.md".into()),
            SyncOp::Push("new.md".into()),
            SyncOp::DeleteLocal("notes/a.md".into()),
            SyncOp::DeleteLocal("notes/b.md".into()),
            SyncOp::DeleteRemote("old.md".into()),
        ]
    );
}

#[test]
fn optimizes_local_and_remote_renames_by_sha() {
    // Local rename: old.md -> new.md (same SHA h1); modified_rename.md changed SHA
    let base = map(&[("old.md", "h1"), ("remote_old.md", "hr")]);
    let local = map(&[
        ("new.md", "h1"),
        ("remote_old.md", "hr"),
        ("edited_move.md", "h_new"),
    ]);
    let remote = map(&[("old.md", "h1"), ("remote_new.md", "hr")]);

    let plan = plan_sync(&base, &local, &remote);
    let opt = optimize_plan_transfers(&plan, &local, &remote);

    assert_eq!(
        opt.reusable_push_shas.get("new.md").map(String::as_str),
        Some("h1")
    );
    assert!(!opt.reusable_push_shas.contains_key("edited_move.md"));
    assert_eq!(
        opt.local_copy_pulls
            .get("remote_new.md")
            .map(String::as_str),
        Some("remote_old.md")
    );
}
