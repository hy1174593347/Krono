// mm_session 的 commands 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/commands/masking.rs (mod tests)

use super::*;
use serde_json::json;

fn masked(input: &str, words: &str) -> String {
    let args = json!({ "words": words });
    let rules = Rules::parse(args.as_object().unwrap()).unwrap();
    rules.mask(input)
}

#[test]
fn common_private_values_are_covered_and_the_rest_is_kept() {
    for (input, want) in [
        ("联系 alice@example.com", "联系 a***@example.com"),
        ("内部备注：hr@corp.com", "内部备注：h***@corp.com"),
        ("电话 138 0013 8000 转", "电话 *** **** 8000 转"),
        ("第 12 章  共 30 页", "第 12 章  共 30 页"),
        ("11010119900307123X", "*************7123X"),
        ("登录密码：hunter2，明天改", "登录密码：*******，明天改"),
        ("password = a b", "password = * *"),
        ("mytokens: 3 个", "mytokens: 3 个"),
        ("粤B·12345 停这", "粤B·***45 停这"),
        ("第一行\n第二行", "第一行\n第二行"),
        ("ghp_abcdEFGH1234567890zz", "ghp_********************"),
    ] {
        assert_eq!(masked(input, ""), want);
    }
}

#[test]
fn own_words_are_covered_in_any_case() {
    assert_eq!(
        masked("Apollo 计划，apollo", "APOLLO、计划"),
        "****** **，******"
    );
}
