//! 样式类命令共用的参数校验与样式对象写入，由 advanced_style / element_style /
//! style / rich_elements / gantt / map_format 共享。

use super::fields::unknown_shape;
use super::{Args, text};
use crate::CommandError;
use serde_json::{Map, Value};

pub(super) const LINE_PATTERNS: &[&str] = &[
    "none",
    "solid",
    "dash",
    "dot",
    "dash-dot",
    "dash-dot-dot",
    "round-dot",
    "handdrawn-solid",
    "handdrawn-dash",
];

pub(super) const FILL_PATTERNS: &[&str] = &[
    "none",
    "solid",
    "solid-hand-drawn",
    "hachure",
    "hachure-left-hand",
    "hachure-thin",
    "crossing",
    "crossing-thin",
];

pub(super) fn bad(what: &str, value: &str) -> CommandError {
    CommandError::BadArgs(format!("{value} 不是有效的{what}"))
}

pub(super) fn one_of(value: &str, choices: &[&str], what: &str) -> Result<String, CommandError> {
    if choices.contains(&value) {
        Ok(value.to_string())
    } else {
        Err(CommandError::BadArgs(format!(
            "{value} 不是有效的{what}，可用：{}",
            choices.join("、")
        )))
    }
}

/// `#RRGGBB`、`#RRGGBBAA` 或 `none`。
pub(super) fn color_or_none(value: &str) -> Result<String, CommandError> {
    let hex = value.strip_prefix('#').unwrap_or("");
    if value == "none"
        || ((hex.len() == 6 || hex.len() == 8) && hex.chars().all(|c| c.is_ascii_hexdigit()))
    {
        Ok(value.to_string())
    } else {
        Err(bad("颜色（#RRGGBB、#RRGGBBAA 或 none）", value))
    }
}

/// 只接受 `#RRGGBB`、`#RRGGBBAA`，没有「无」这个取值。
pub(super) fn hex_color(value: &str) -> Result<String, CommandError> {
    match color_or_none(value) {
        Ok(v) if v != "none" => Ok(v),
        _ => Err(bad("颜色（#RRGGBB 或 #RRGGBBAA）", value)),
    }
}

/// 长度：数字，可带 pt 单位，如 `2`、`1.5`、`14pt`。
pub(super) fn length_value(value: &str) -> Option<f64> {
    let number = value.strip_suffix("pt").unwrap_or(value);
    let well_formed = !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit() || c == '.')
        && number.matches('.').count() <= 1
        && !number.starts_with('.')
        && !number.ends_with('.');
    well_formed.then(|| number.parse().ok()).flatten()
}

pub(super) fn length(value: &str) -> Result<String, CommandError> {
    length_value(value)
        .map(|_| value.to_string())
        .ok_or_else(|| bad("长度（如 2、1.5、14pt）", value))
}

pub(super) fn positive_length(value: &str) -> Result<String, CommandError> {
    match length_value(value) {
        Some(n) if n > 0.0 => Ok(value.to_string()),
        _ => Err(bad("大于 0 的长度（如 14、14pt）", value)),
    }
}

pub(super) fn opacity(value: &str) -> Result<String, CommandError> {
    match value.parse::<f64>() {
        Ok(n) if n.is_finite() && (0.0..=1.0).contains(&n) => Ok(value.to_string()),
        _ => Err(bad("不透明度（0 到 1）", value)),
    }
}

/// `normal`、`bold` 或 1–1000 的数字。
pub(super) fn weight(value: &str) -> Result<String, CommandError> {
    let numeric = value.parse::<u32>().is_ok_and(|n| (1..=1000).contains(&n));
    if value == "normal" || value == "bold" || numeric {
        Ok(value.to_string())
    } else {
        Err(bad("字重（normal、bold 或 1–1000）", value))
    }
}

/// 解析可选样式参数：未传返回 None，空字符串表示清除 `Some(None)`，否则校验后返回 `Some(Some(val))`。
pub(super) fn opt_prop(
    args: &Args,
    name: &str,
    check: fn(&str) -> Result<String, CommandError>,
) -> Result<Option<Option<String>>, CommandError> {
    match text(args, name) {
        None => Ok(None),
        Some("") => Ok(Some(None)),
        Some(raw) => Ok(Some(Some(check(raw)?))),
    }
}

pub(super) fn opt_f64(args: &Args, name: &str) -> Result<Option<f64>, CommandError> {
    match args.get(name) {
        None => Ok(None),
        Some(v) => v
            .as_f64()
            .filter(|n| n.is_finite())
            .map(Some)
            .ok_or_else(|| CommandError::BadArgs(format!("{name} 必须是有限数字"))),
    }
}

/// 在现有样式对象上应用一组属性更新；没有任何变化时原样返回。
pub(super) fn update_style_object(
    existing: Option<&Value>,
    fresh_id: impl FnOnce() -> String,
    updates: &[(&str, Option<String>)],
) -> Result<(Option<Value>, bool), CommandError> {
    let mut style = match existing {
        None => {
            if updates.iter().all(|(_, v)| v.is_none()) {
                return Ok((None, false));
            }
            let mut m = Map::new();
            m.insert("id".into(), Value::String(fresh_id()));
            m
        }
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err(unknown_shape("style")),
    };
    let mut props = match style.get("properties") {
        None => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err(unknown_shape("style.properties")),
    };
    let mut changed = false;
    for (key, value) in updates {
        match value {
            Some(v) => {
                if props.get(*key).and_then(Value::as_str) != Some(v.as_str()) {
                    props.insert((*key).to_string(), Value::String(v.clone()));
                    changed = true;
                }
            }
            None => {
                if props.shift_remove(*key).is_some() {
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return Ok((existing.cloned(), false));
    }
    let only_bookkeeping = style.keys().all(|k| k == "id" || k == "properties");
    if props.is_empty() && only_bookkeeping {
        return Ok((None, true));
    }
    style.insert("properties".into(), Value::Object(props));
    Ok((Some(Value::Object(style)), true))
}

/// 分支线样式命令共用的 color/width/pattern 参数收集。
pub(super) fn collect_line_updates(
    args: &Args,
) -> Result<Vec<(&'static str, Option<String>)>, CommandError> {
    let mut updates = Vec::new();
    if let Some(v) = opt_prop(args, "color", color_or_none)? {
        updates.push(("line-color", v));
    }
    if let Some(v) = opt_prop(args, "width", length)? {
        updates.push(("line-width", v));
    }
    if let Some(v) = opt_prop(args, "pattern", |s| one_of(s, LINE_PATTERNS, "线型"))? {
        updates.push(("line-pattern", v));
    }
    if updates.is_empty() {
        return Err(CommandError::BadArgs(
            "color、width、pattern 至少提供一个".into(),
        ));
    }
    Ok(updates)
}
