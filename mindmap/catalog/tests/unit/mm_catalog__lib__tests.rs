// mm_catalog 的 lib 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/catalog/src/lib.rs (mod tests)

use super::*;
use std::collections::HashSet;

#[test]
fn every_inventory_row_is_read_and_ids_are_unique() {
    let rows = INVENTORY.lines().skip(1).filter(|l| !l.is_empty()).count();
    assert_eq!(items().len(), rows + ENGINE_ONLY.len(), "有行的列数不对");

    let mut seen = HashSet::new();
    for item in items() {
        assert!(seen.insert(item.id), "清单里有重复的 ID：{}", item.id);
        assert!(
            item.id.contains('.') && !item.id.contains(' ') && !item.title.is_empty(),
            "清单项不完整：{}",
            item.id
        );
    }
    for (key, _) in DROPPED {
        assert!(
            seen.iter()
                .any(|id| id == key || (key.ends_with('.') && id.starts_with(key))),
            "DROPPED 里的 {key} 不在清单里"
        );
    }
    for (from, _) in VIA {
        assert!(seen.contains(from), "VIA 里的 {from} 不在清单里");
    }
}
