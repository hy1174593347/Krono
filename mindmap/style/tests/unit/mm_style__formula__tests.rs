// mm_style 的 formula 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/style/src/formula.rs (mod tests)

use super::*;

struct Fixed;

impl run::World for Fixed {
    fn topic(&self, _: &str) -> Result<Worth, Fault> {
        Ok(Worth::Number(3.0))
    }
    fn field(&self, topic: Option<&str>, name: &str) -> Result<Worth, Fault> {
        Ok(match (topic, name) {
            (None, "到期") => Worth::Day(20_814.0),
            (None, _) => Worth::Number(5.0),
            _ => Worth::Number(7.0),
        })
    }
    fn children(&self) -> Result<Vec<Worth>, Fault> {
        Ok([1.0, 2.0, 6.0].map(Worth::Number).to_vec())
    }
    fn child_fields(&self, name: &str) -> Vec<Worth> {
        match name {
            "到期" => vec![Worth::Day(20_000.0), Worth::Day(20_100.0)],
            _ => vec![Worth::Number(10.0), Worth::Number(20.0)],
        }
    }
    fn sums(&self) -> Numbers {
        Numbers {
            cost: Some(200.0),
            hours: None,
        }
    }
}

fn worth(text: &str) -> Result<Worth, Fault> {
    Formula::parse(text)?.run(&Fixed)
}

fn calc(text: &str) -> Result<f64, Fault> {
    worth(text).map(Worth::number)
}

#[test]
fn fields_and_dates_join_in() {
    for (text, want) in [
        ("@单价 * 2", "10"),
        ("[A]@[含税 单价] + 1", "8"),
        ("合计(下级@单价)", "30"),
        ("max( children@到期 )", "2025-01-12"),
        ("日期(2026-12-27) + 7", "2027-01-03"),
        ("date(\"2027/1/3\") - date(2026, 12, 27)", "7"),
        ("@到期 - 1", "2026-12-26"),
        ("今天() - 今天()", "0"),
        ("个数(下级@到期)", "2"),
    ] {
        assert_eq!(worth(text).map(Worth::text).as_deref(), Ok(want), "{text}");
    }
    for text in [
        "@到期 + 今天()",
        "@到期 * 2",
        "-@到期",
        "合计(下级@到期)",
        "max(@到期, 3)",
    ] {
        assert_eq!(calc(text), Err(Fault::Dates), "{text}");
    }
    for text in [
        "下级@单价",
        "合计(下级@单价 + 1)",
        "合计(1, 下级@单价)",
        "@",
        "[A]@",
        "日期()",
        "今天(1)",
        "日期(2026-13-01)",
    ] {
        assert_eq!(calc(text), Err(Fault::Syntax), "{text}");
    }
}

#[test]
fn precedence_signs_functions_and_full_width_signs() {
    for (text, want) in [
        ("1+2*3", 7.0),
        ("=(1+2)*3", 9.0),
        ("10-4-3", 3.0),
        ("2*-3+1", -5.0),
        ("-2*3-1", -7.0),
        ("８", f64::NAN),
        ("花费×6％", 12.0),
        ("合计()+平均（）", 12.0),
        ("max([a],7,2)-min()", 6.0),
        ("round(10/3, 2)", 3.33),
        ("cost + hours", 200.0),
        ("count()", 3.0),
    ] {
        match calc(text) {
            Ok(got) => assert!((got - want).abs() < 1e-9, "{text} = {got}"),
            Err(_) => assert!(want.is_nan(), "{text}"),
        }
    }
    for bad in [
        "", "1+", "(1", "1)", "1 2", "foo()", "sum(,)", "[a", "1..2", "sum", "round()",
    ] {
        assert_eq!(calc(bad), Err(Fault::Syntax), "{bad}");
    }
    assert_eq!(calc("1/(2-2)"), Err(Fault::DivideByZero));
    assert!(calc(&"(".repeat(400)).is_err());
}

#[test]
fn numbers_are_read_from_titles() {
    for (title, want) in [
        ("单价：12.5 元", ("单价", Some(12.5))),
        ("预算 = 1,200,000", ("预算", Some(1_200_000.0))),
        ("3 个人", ("3 个人", Some(3.0))),
        ("折扣: 85%", ("折扣", Some(0.85))),
        ("温差：-4", ("温差", Some(-4.0))),
        ("用 2-3 天", ("用 2-3 天", Some(3.0))),
        ("随便", ("随便", None)),
    ] {
        assert_eq!(read_title(title), want);
    }
}
