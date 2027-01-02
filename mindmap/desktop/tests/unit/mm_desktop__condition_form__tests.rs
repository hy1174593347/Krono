// mm_desktop 的 condition_form 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/condition_form.rs (mod tests)

use super::*;

#[test]
fn every_condition_has_its_own_name() {
    let mut names: Vec<&str> = CONDITIONS
        .iter()
        .map(|(id, _)| condition_name(id))
        .collect();
    assert!(!names.contains(&condition_name("更新版本的条件")));
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), CONDITIONS.len());
    for (id, wants) in CONDITIONS {
        let blank = condition_name(id).contains("{}");
        assert_eq!(blank, wants.value() != Wants::Nothing, "{id}");
    }
}

#[test]
fn rows_survive_writing_and_reading() {
    for rule in [
        json!({"when": "label", "value": "急"}),
        json!({"any": [
            {"when": "level", "value": 2.0},
            {"when": "fieldOver", "name": "预算", "value": 3.0, "not": true},
        ]}),
    ] {
        let form = ConditionForm::read(&rule).unwrap();
        assert_eq!(form.ready().unwrap(), rule);
    }
    assert!(ConditionForm::read(&json!({"all": [{"any": []}]})).is_none());
    assert!(ConditionForm::default().ready().is_none(), "没填完不算");
    let (a, b) = (
        json!({"when": "label", "value": "急"}),
        json!({"when": "done"}),
    );
    let mut form = ConditionForm::default();
    form.toggle(&a);
    assert_eq!(form.ready().unwrap(), a);
    form.toggle(&b);
    assert!(form.has(&a) && form.has(&b));
    form.toggle(&a);
    form.toggle(&b);
    assert!(form.ready().is_none(), "都去掉就没有条件了");
}
