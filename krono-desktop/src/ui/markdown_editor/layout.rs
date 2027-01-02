//! 编辑器布局：文本排版与换行计算。（AI 补充的中文注释）
use crate::ui::motion::with_alpha;
use crate::ui::theme::{font_bold, font_medium, ThemePalette};
use eframe::egui;
use eframe::egui::{pos2, Color32, FontId, Rect, TextFormat};
use egui::text::LayoutJob;

/// fast 文本哈希。
pub(super) fn fast_text_hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// editor 调色板哈希。
pub(super) fn editor_palette_hash(p: &ThemePalette) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    p.is_dark.hash(&mut h);
    p.text_primary.to_array().hash(&mut h);
    p.text_secondary.to_array().hash(&mut h);
    p.text_muted.to_array().hash(&mut h);
    p.accent_text.to_array().hash(&mut h);
    p.bg_code.to_array().hash(&mut h);
    p.bg_elevated.to_array().hash(&mut h);
    p.border_subtle.to_array().hash(&mut h);
    h.finish()
}

/// 单词 galley rects。
pub(super) fn word_galley_rects(
    galley: &egui::Galley,
    galley_pos: egui::Pos2,
    start_char: usize,
    end_char: usize,
) -> Vec<Rect> {
    if start_char >= end_char {
        return Vec::new();
    }
    let p0 = galley.pos_from_cursor(egui::text::CCursor::new(start_char));
    let p1 = galley.pos_from_cursor(egui::text::CCursor::new(end_char));
    if (p0.min.y - p1.min.y).abs() < 2.0 {
        let min_x = galley_pos.x + p0.min.x.min(p1.min.x);
        let max_x = galley_pos.x + p0.min.x.max(p1.min.x);
        if max_x > min_x + 1.0 {
            return vec![Rect::from_min_max(
                pos2(min_x, galley_pos.y + p0.min.y),
                pos2(max_x, galley_pos.y + p0.max.y),
            )];
        }
    }
    Vec::new()
}

/// 检测标题。
pub(super) fn detect_heading(line: &str, base_size: f32) -> Option<(usize, f32, u8)> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if !(1..=3).contains(&hashes) {
        return None;
    }
    if !line[hashes..].starts_with(' ') {
        return None;
    }
    let delta = base_size - 15.0;
    match hashes {
        1 => Some((2, 23.0 + delta, 1)),
        2 => Some((3, 19.0 + delta, 2)),
        3 => Some((4, 16.5 + delta, 3)),
        _ => None,
    }
}

/// 检测任务行。
pub(super) fn detect_task_line(line: &str) -> Option<(&str, &str, bool)> {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    for pat in ["- [ ] ", "* [ ] "] {
        if let Some(after) = trimmed.strip_prefix(pat) {
            return Some((&line[..indent + pat.len()], after, false));
        }
    }
    for pat in ["- [x] ", "- [X] ", "* [x] ", "* [X] "] {
        if let Some(after) = trimmed.strip_prefix(pat) {
            return Some((&line[..indent + pat.len()], after, true));
        }
    }
    None
}

/// Byte length of a line's leading block-marker prefix, including partially
/// typed forms (bare hashes, an unfinished checkbox fragment). Used by the
/// WYSIWYG Backspace handler so one keystroke deletes the whole marker.
pub(super) fn wys_block_prefix_len(line: &str) -> Option<usize> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    if (1..=3).contains(&hashes) {
        let after = &rest[hashes..];
        if after.is_empty() {
            return Some(indent + hashes);
        }
        if after.starts_with(' ') {
            return Some(indent + hashes + 1);
        }
        return None; // "####" / "##x": not a heading marker
    }
    let first = rest.as_bytes().first().copied()?;
    if first == b'-' || first == b'*' {
        let after_dash = &rest[1..];
        if after_dash.is_empty() {
            return Some(indent + 1);
        }
        if !after_dash.starts_with(' ') {
            return None; // "-5" and friends
        }
        let frag = &after_dash[1..];
        if frag.is_empty() {
            return Some(indent + 2); // bullet "- "
        }
        if frag.starts_with('[') {
            let chars: Vec<char> = frag.chars().collect();
            let mut n = indent + 3; // "- ["
            let mut k = 1;
            if k < chars.len() && matches!(chars[k], 'x' | 'X' | ' ') {
                n += 1;
                k += 1;
            }
            if k < chars.len() && chars[k] == ']' {
                n += 1;
            }
            return Some(n);
        }
        return None; // "- some text": no checkbox
    }
    if first == b'>' {
        if rest.len() > 1 && rest.as_bytes()[1] == b' ' {
            Some(indent + 2)
        } else {
            Some(indent + 1)
        }
    } else {
        None
    }
}

/// True when the line consists solely of block syntax, possibly only
/// partially typed: bare heading hashes ("###") or a dash with an unfinished
/// checkbox fragment ("- [", "- []", "- [x"). The WYSIWYG view paints such
/// lines fully transparent so typing a marker never flashes raw syntax.
pub(super) fn wys_syntax_only_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=3).contains(&hashes) && hashes == trimmed.len() {
        return true;
    }
    // A bare bullet marker (`-` or `*` with nothing after it, or trailing
    // spaces) is also fully hidden so no raw marker ever flashes.
    if trimmed.starts_with('-') || trimmed.starts_with('*') {
        if trimmed[1..].trim().is_empty() {
            return true;
        }
        let rest = trimmed[1..].trim_start();
        if rest.starts_with('[')
            && rest
                .chars()
                .all(|c| matches!(c, '[' | ']' | 'x' | 'X' | ' '))
        {
            return true;
        }
    }
    false
}

/// 检测 bullet 行。
pub(super) fn detect_bullet_line(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
        return Some((&line[..indent + 2], &trimmed[2..]));
    }
    None
}

/// Replaces every character of `s` with a zero-width space. egui 0.37's
/// TextEdit repaints selected glyphs with the selection text color, which
/// defeated fully-transparent markers (selecting text flashed the raw
/// syntax). Zero-width spaces keep the exact character count — caret and
/// selection mapping is untouched — while producing no visible glyph.
pub(super) fn hidden_text(s: &str) -> String {
    s.chars().map(|_| '\u{200B}').collect()
}

/// `hide_markers` implements the Typora-style WYSIWYG mode: inline syntax
/// markers (**, *, `, [[ ]]) are replaced with zero-width spaces so the user
/// only sees the rendered effect, even inside a selection highlight.
pub(super) fn append_inline_markdown(
    job: &mut LayoutJob,
    line: &str,
    base: &TextFormat,
    p: &ThemePalette,
    hide_markers: bool,
) {
    let marker_fmt = |p: &ThemePalette| {
        let mut f = base.clone();
        if hide_markers {
            f.color = Color32::TRANSPARENT;
        } else {
            f.color = p.text_muted;
        }
        f
    };
    let mut i = 0usize;
    let mut plain_start = 0usize;

    while i < line.len() {
        let rest = &line[i..];

        if let Some(end_rel) = rest
            .strip_prefix("[[")
            .and_then(|s| s.find("]]"))
            .filter(|&e| !rest[2..2 + e].contains('\n'))
        {
            if i > plain_start {
                job.append(&line[plain_start..i], 0.0, base.clone());
            }
            let span_len = 2 + end_rel + 2;
            let link_fmt = TextFormat {
                font_id: font_medium(base.font_id.size),
                color: p.accent_text,
                background: with_alpha(p.accent_soft, 0.45),
                line_height: base.line_height,
                ..Default::default()
            };
            if hide_markers {
                let open = hidden_text(&line[i..i + 2]);
                let close = hidden_text(&line[i + span_len - 2..i + span_len]);
                job.append(&open, 0.0, link_fmt.clone());
                job.append(&line[i + 2..i + span_len - 2], 0.0, link_fmt.clone());
                job.append(&close, 0.0, link_fmt);
            } else {
                job.append(&line[i..i + span_len], 0.0, link_fmt);
            }
            i += span_len;
            plain_start = i;
            continue;
        }

        if let Some(end_rel) = (!rest.starts_with("``"))
            .then(|| rest.strip_prefix('`'))
            .flatten()
            .and_then(|s| s.find('`'))
        {
            if i > plain_start {
                job.append(&line[plain_start..i], 0.0, base.clone());
            }
            let span_len = 1 + end_rel + 1;
            if hide_markers {
                let code_fmt = TextFormat {
                    font_id: FontId::monospace((base.font_id.size - 1.5).max(12.0)),
                    color: p.accent_text,
                    background: with_alpha(p.bg_code, 0.55),
                    line_height: base.line_height,
                    ..Default::default()
                };
                let open = hidden_text(&line[i..i + 1]);
                let close = hidden_text(&line[i + span_len - 1..i + span_len]);
                job.append(&open, 0.0, code_fmt.clone());
                job.append(&line[i + 1..i + span_len - 1], 0.0, code_fmt.clone());
                job.append(&close, 0.0, code_fmt);
            } else {
                job.append(
                    &line[i..i + span_len],
                    0.0,
                    TextFormat {
                        font_id: FontId::monospace((base.font_id.size - 1.5).max(12.0)),
                        color: p.accent_text,
                        background: with_alpha(p.bg_code, 0.55),
                        line_height: base.line_height,
                        ..Default::default()
                    },
                );
            }
            i += span_len;
            plain_start = i;
            continue;
        }

        if let Some(end_rel) = rest
            .strip_prefix("**")
            .and_then(|s| s.find("**"))
            .filter(|&e| e > 0)
        {
            if i > plain_start {
                job.append(&line[plain_start..i], 0.0, base.clone());
            }
            let span_len = 2 + end_rel + 2;
            let mut bold_fmt = base.clone();
            bold_fmt.font_id = font_bold(base.font_id.size);
            let mf = marker_fmt(p);
            let open = hidden_text(&line[i..i + 2]);
            let close = hidden_text(&line[i + 2 + end_rel..i + span_len]);
            job.append(&open, 0.0, mf.clone());
            job.append(&line[i + 2..i + 2 + end_rel], 0.0, bold_fmt);
            job.append(&close, 0.0, mf);
            i += span_len;
            plain_start = i;
            continue;
        }

        if let Some(end_rel) = (!rest.starts_with("**"))
            .then(|| rest.strip_prefix('*'))
            .flatten()
            .and_then(|s| s.find('*'))
            .filter(|&e| e > 0)
        {
            if i > plain_start {
                job.append(&line[plain_start..i], 0.0, base.clone());
            }
            let span_len = 1 + end_rel + 1;
            let mut it_fmt = base.clone();
            it_fmt.italics = true;
            let mf = marker_fmt(p);
            let open = hidden_text(&line[i..i + 1]);
            let close = hidden_text(&line[i + 1 + end_rel..i + span_len]);
            job.append(&open, 0.0, mf.clone());
            job.append(&line[i + 1..i + 1 + end_rel], 0.0, it_fmt);
            job.append(&close, 0.0, mf);
            i += span_len;
            plain_start = i;
            continue;
        }

        let ch_len = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        i += ch_len;
    }

    if plain_start < line.len() {
        job.append(&line[plain_start..], 0.0, base.clone());
    }
}
