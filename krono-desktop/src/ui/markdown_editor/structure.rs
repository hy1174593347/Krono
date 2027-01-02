//! Structural text operations ported from the Ferrite / Kotori Skrivr
//! feature set: line duplication and `<!-- TOC -->` generation.
//! Pure functions over `(body, selection)` so they stay unit-testable.

//! 编辑器结构：块级结构的识别与导航。（AI 补充的中文注释）
use crate::ui::markdown_assist::char_to_byte;

/// Duplicates the line (or lines) covered by the selection and returns
/// `(new_body, sel_start, sel_end)` with the selection moved onto the fresh
/// copy. Mirrors the line-boundary rules of `swap_selected_lines`: a
/// selection ending exactly at a line start does not include that empty line.
pub fn duplicate_selected_lines(
    body: &str,
    sel_start: usize,
    sel_end: usize,
) -> Option<(String, usize, usize)> {
    if body.is_empty() {
        return None;
    }
    let trailing_nl = body.ends_with('\n');
    let core = body.strip_suffix('\n').unwrap_or(body);
    let lines: Vec<&str> = core.split('\n').collect();

    let total_chars = body.chars().count();
    let a = sel_start.min(sel_end).min(total_chars);
    let b = sel_start.max(sel_end).min(total_chars);

    let mut line_starts = Vec::with_capacity(lines.len());
    let mut acc = 0usize;
    for l in &lines {
        line_starts.push(acc);
        acc += l.chars().count() + 1;
    }

    let first_line = line_starts
        .partition_point(|&s| s <= a)
        .saturating_sub(1)
        .min(lines.len() - 1);
    let mut last_line = line_starts
        .partition_point(|&s| s <= b)
        .saturating_sub(1)
        .min(lines.len() - 1);
    if b > a && last_line > first_line && b == line_starts[last_line] {
        last_line -= 1;
    }

    let gap = last_line - first_line + 1;
    let block_len: usize = lines[first_line..=last_line]
        .iter()
        .map(|l| l.chars().count())
        .sum::<usize>()
        + gap
        - 1;

    let mut out_lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    let copied: Vec<String> = out_lines[first_line..=last_line].to_vec();
    out_lines.splice(last_line + 1..last_line + 1, copied);
    let mut out = out_lines.join("\n");
    if trailing_nl {
        out.push('\n');
    }

    // The copy starts right after the newline that terminated the last
    // original line of the block.
    let new_first = line_starts[first_line] + block_len + 1;
    let new_end = new_first + block_len;
    let out_len = out.chars().count();
    Some((out, new_first.min(out_len), new_end.min(out_len)))
}

/// 常量：TOC 打开标记。
pub const TOC_OPEN_MARKER: &str = "<!-- TOC -->";
/// 常量：TOC 关闭标记。
pub const TOC_CLOSE_MARKER: &str = "<!-- /TOC -->";

/// GitHub-style anchor slug for a heading title. Keeps unicode letters and
/// digits, maps whitespace runs to a single `-`, drops everything else.
fn toc_slug(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    if out.ends_with('-') {
        out.pop();
    }
    out
}

/// Builds a complete `<!-- TOC -->` / `<!-- /TOC -->` block from the ATX
/// headings in `body`. Headings inside fenced code blocks are skipped.
pub fn build_toc_block(body: &str) -> String {
    let mut out = String::from(TOC_OPEN_MARKER);
    out.push('\n');
    let mut in_fence = false;
    let mut fence_ch = '`';
    for seg in body.split_inclusive('\n') {
        let line = seg.trim_end_matches('\n');
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let ch = if trimmed.starts_with("```") { '`' } else { '~' };
            if !in_fence {
                in_fence = true;
                fence_ch = ch;
            } else if fence_ch == ch {
                in_fence = false;
            }
            continue;
        }
        if in_fence {
            continue;
        }
        let hashes = trimmed.chars().take_while(|&c| c == '#').count();
        if hashes == 0 || hashes > 6 {
            continue;
        }
        let rest = &trimmed[hashes..];
        if !rest.starts_with(' ') {
            continue;
        }
        let title = rest.trim();
        if title.is_empty() {
            continue;
        }
        let indent = "  ".repeat(hashes - 1);
        out.push_str(&indent);
        out.push_str(&format!("- [{}]({})\n", title, toc_slug(title)));
    }
    // Drop the trailing newline: markers close on their own line.
    if out.ends_with('\n') {
        out.pop();
    }
    out.push('\n');
    out.push_str(TOC_CLOSE_MARKER);
    out
}

/// Inserts a TOC block at `cursor` (as a standalone block with blank-line
/// padding), or replaces an existing `<!-- TOC -->`…`<!-- /TOC -->` block.
/// Returns `(new_body, caret_char)` with the caret after the block.
pub fn insert_or_update_toc(body: &str, cursor: usize) -> Option<(String, usize)> {
    let block = build_toc_block(body);
    if let (Some(open), Some(close)) = (body.find(TOC_OPEN_MARKER), body.find(TOC_CLOSE_MARKER)) {
        if close > open {
            let open_c = body[..open].chars().count();
            let close_end_b = close + TOC_CLOSE_MARKER.len();
            let mut out = String::with_capacity(body.len() + block.len());
            out.push_str(&body[..open]);
            out.push_str(&block);
            out.push_str(&body[close_end_b..]);
            let caret = (open_c + block.chars().count()).min(out.chars().count());
            return Some((out, caret));
        }
    }

    let cursor_c = cursor.min(body.chars().count());
    let sb = char_to_byte(body, cursor_c);
    let lead = if sb == 0 || body[..sb].ends_with("\n\n") {
        ""
    } else if body[..sb].ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let trail = if sb >= body.len() || body[sb..].starts_with("\n\n") {
        ""
    } else if body[sb..].starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let mut out = String::with_capacity(body.len() + lead.len() + block.len() + trail.len());
    out.push_str(&body[..sb]);
    out.push_str(lead);
    out.push_str(&block);
    out.push_str(trail);
    out.push_str(&body[sb..]);
    let caret = body[..sb].chars().count() + lead.chars().count() + block.chars().count();
    Some((out, caret))
}
