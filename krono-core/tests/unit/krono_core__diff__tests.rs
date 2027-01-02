// krono_core 的 diff 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/diff.rs (mod tests)

use super::*;

#[test]
fn identical_texts_produce_no_changes() {
    let (lines, stats) = diff_lines("Привет\nМир", "Привет\r\nМир");
    assert_eq!(
        stats,
        DiffStats {
            added: 0,
            removed: 0
        }
    );
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| l.op == DiffOp::Equal));
}

#[test]
fn empty_old_and_empty_new() {
    let (lines_add, stats_add) = diff_lines("", "Первая\nВторая");
    assert_eq!(
        stats_add,
        DiffStats {
            added: 2,
            removed: 0
        }
    );
    assert!(lines_add.iter().all(|l| l.op == DiffOp::Insert));

    let (lines_del, stats_del) = diff_lines("Первая\nВторая", "");
    assert_eq!(
        stats_del,
        DiffStats {
            added: 0,
            removed: 2
        }
    );
    assert!(lines_del.iter().all(|l| l.op == DiffOp::Delete));
}

#[test]
fn cyrillic_additions_deletions_and_edits() {
    let old = "Заголовок\nСтарая строка\nОбщая строка";
    let new = "Заголовок\nНовая строка\nДобавлена ещё\nОбщая строка";
    let (lines, stats) = diff_lines(old, new);
    assert_eq!(
        stats,
        DiffStats {
            added: 2,
            removed: 1
        }
    );
    assert_eq!(lines[0].op, DiffOp::Equal);
    assert_eq!(lines[0].text, "Заголовок");
    assert!(lines
        .iter()
        .any(|l| l.op == DiffOp::Delete && l.text == "Старая строка"));
    assert!(lines
        .iter()
        .any(|l| l.op == DiffOp::Insert && l.text == "Новая строка"));
    assert!(lines
        .iter()
        .any(|l| l.op == DiffOp::Insert && l.text == "Добавлена ещё"));
    assert_eq!(lines.last().unwrap().op, DiffOp::Equal);
}
