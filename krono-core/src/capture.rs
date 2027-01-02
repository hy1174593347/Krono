//! 快速捕获：把剪贴板内容与命令行输入追加为带时间戳的笔记条目。（AI 补充的中文注释）
#[derive(Clone, Debug, PartialEq, Eq)]
/// 枚举：命令行 Command。
pub enum CliCommand {
    None,
    Help,
    Add(String),
}

/// Parses CLI arguments after the executable name.
/// Unknown flags return `Ok(CliCommand::None)` so OS/launcher flags do not block GUI startup.
pub fn parse_cli_args<I, S>(args: I) -> Result<CliCommand, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter();
    let Some(first) = iter.next() else {
        return Ok(CliCommand::None);
    };
    let cmd = first.as_ref().trim();
    match cmd {
        "-h" | "--help" | "help" => Ok(CliCommand::Help),
        "add" => {
            let parts: Vec<String> = iter
                .map(|s| s.as_ref().trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let text = parts.join(" ");
            if text.is_empty() {
                Err("empty text for `krono add`".to_string())
            } else {
                Ok(CliCommand::Add(text))
            }
        }
        _ => Ok(CliCommand::None),
    }
}

/// Appends a timestamped entry (`- **HH:MM** — text`) into the `## Заметки` or `## Notes` section
/// of a daily note if present, or at the end of the document otherwise.
pub fn append_timestamped_entry(markdown: &str, hh_mm: &str, text: &str) -> String {
    let normalized = markdown.replace("\r\n", "\n");
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return normalized;
    }

    let mut entry_lines = Vec::new();
    for (idx, line) in trimmed.lines().enumerate() {
        if idx == 0 {
            entry_lines.push(format!("- **{hh_mm}** — {line}"));
        } else {
            entry_lines.push(format!("  {line}"));
        }
    }
    let entry_block = entry_lines.join("\n");

    let lines: Vec<&str> = normalized.lines().collect();
    let notes_heading_idx = lines.iter().position(|line| {
        let tl = line.trim().to_lowercase();
        tl == "## заметки" || tl == "## notes"
    });

    if let Some(h_idx) = notes_heading_idx {
        let mut insert_at = lines.len();
        for (i, line) in lines.iter().enumerate().skip(h_idx + 1) {
            if line.trim_start().starts_with("## ") {
                insert_at = i;
                break;
            }
        }

        let mut before: Vec<&str> = lines[..insert_at].to_vec();
        while before.len() > h_idx + 1 && before.last().is_some_and(|l| l.trim().is_empty()) {
            before.pop();
        }

        let after = &lines[insert_at..];
        let mut out = Vec::with_capacity(lines.len() + entry_lines.len() + 2);
        out.extend(before.into_iter().map(str::to_string));
        out.extend(entry_lines);
        if !after.is_empty() {
            out.push(String::new());
            out.extend(after.iter().map(|s| (*s).to_string()));
        }
        let mut joined = out.join("\n");
        joined.push('\n');
        return joined;
    }

    let mut out = normalized.trim_end_matches('\n').to_string();
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&entry_block);
    out.push('\n');
    out
}

/// Splits raw scratchpad text into `(title, body)` where the first non-empty line
/// (stripped of leading `#` and whitespace) becomes the note title.
pub fn split_scratchpad_note(raw: &str, fallback_title: &str) -> (String, String) {
    let normalized = raw.replace("\r\n", "\n");
    let mut lines = normalized.lines();
    let mut title = String::new();
    let mut rest_lines: Vec<&str> = Vec::new();

    for line in &mut lines {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            title = trimmed.trim_start_matches('#').trim().to_string();
            break;
        }
    }
    for line in lines {
        rest_lines.push(line);
    }

    if title.is_empty() {
        title = fallback_title.trim().to_string();
    }

    while rest_lines.first().is_some_and(|l| l.trim().is_empty()) {
        rest_lines.remove(0);
    }
    while rest_lines.last().is_some_and(|l| l.trim().is_empty()) {
        rest_lines.pop();
    }

    let body = if rest_lines.is_empty() {
        format!("# {title}\n")
    } else {
        format!("# {title}\n\n{}\n", rest_lines.join("\n"))
    };
    (title, body)
}

#[cfg(test)]
#[path = "../tests/unit/krono_core__capture__tests.rs"]
mod tests;
