// krono_core 的 index_schema 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/index_schema.rs (mod tests)

use super::*;

#[test]
fn dir_scope_covers_descendants_without_sibling_prefixes() {
    let scope = DirScope::for_dirs(&["notes"]);
    assert_eq!(scope.clause, " AND ((n.path >= ? AND n.path < ?))");
    assert_eq!(scope.params, vec!["notes/", "notes0"]);
    assert!(!scope.clause.contains("notes-secret"));

    assert_eq!(DirScope::unrestricted().clause, "");
    assert_eq!(DirScope::deny_all().clause, " AND 1 = 0");
    assert_eq!(DirScope::for_dirs(&[]), DirScope::deny_all());
}

#[test]
fn dir_scope_preserves_order_and_trims_trailing_slash() {
    let scope = DirScope::for_dirs(&["work/", "daily"]);
    assert_eq!(
        scope.clause,
        " AND ((n.path >= ? AND n.path < ?) OR (n.path >= ? AND n.path < ?))"
    );
    assert_eq!(scope.params, vec!["work/", "work0", "daily/", "daily0"]);
}

#[test]
fn ddl_and_select_share_the_same_contract() {
    assert!(NOTES_DDL.contains(NOTES_TABLE));
    assert!(NOTES_DDL.contains("encrypted"));
    assert!(NOTES_FTS_DDL.contains("notes_fts"));
    assert!(NOTES_FTS_SELECT.contains(NOTES_TABLE));
    assert!(NOTES_FTS_SELECT.contains("notes_fts"));
    assert!(NOTES_FTS_SELECT.contains("encrypted = 0"));
}
