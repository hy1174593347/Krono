// Auto-moved from mindmap/session/src/commands/export_words.rs (mod tests)

use super::*;

/// 每个用到的词都要有 15 种写法，代码里用到的键都要在表里。
#[test]
fn every_exported_word_is_translated() {
    let rows: Vec<Vec<&str>> = TABLE.lines().map(|l| l.split('\t').collect()).collect();
    assert!(
        rows.iter()
            .all(|r| r.len() == 15 && r.iter().all(|c| !c.is_empty()))
    );
    let used = [
        include_str!("../../src/commands/office.rs"),
        include_str!("../../src/commands/export_words.rs"),
        include_str!("../../src/commands/export_helpers.rs"),
        include_str!("../../src/commands/task_ext.rs"),
    ];
    for source in used {
        for part in source.split("export_word(\"").skip(1) {
            let key = part.split('"').next().unwrap_or_default();
            assert!(
                key.contains("\\") || rows.iter().any(|r| r[0] == key),
                "表里没有 {key}"
            );
        }
    }
}
