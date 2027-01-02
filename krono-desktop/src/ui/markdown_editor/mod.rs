//! Markdown 编辑器入口：所见即所得编辑。（AI 补充的中文注释）
use crate::config::CustomSlashSnippet;
use crate::i18n::Lang;
use crate::spellcheck::SpellChecker;
use crate::ui::motion::with_alpha;
use crate::ui::theme::{
    font_body, font_bold, font_mono, font_semibold, font_serif_bold, font_serif_semibold,
    ThemePalette,
};
use crate::ui::{EditorPrefs, UiAction};
use eframe::egui;
use eframe::egui::{Color32, Stroke, TextFormat, Ui};
use egui::text::LayoutJob;
use krono_core::daily::SimpleDate;
use krono_core::note::NoteMeta;
use layout::{
    append_inline_markdown, detect_bullet_line, detect_heading, detect_task_line, hidden_text,
    wys_syntax_only_line,
};
use std::collections::HashSet;

mod caret;
mod doc_selection;
mod layout;
mod render;
mod render_chunk;
mod selection;
mod structure;
mod toolbar;
mod undo;
mod unicode;

pub use caret::paint_smooth_caret;
pub use doc_selection::{
    clear_doc_selection, doc_selection, hit_char_at, replace_char_span, selection_text,
    set_doc_selection, spans_segments, DocSelection, SegHit,
};
pub use render::render_markdown_editor;
pub use render_chunk::render_markdown_editor_chunk_ex;
pub use structure::{duplicate_selected_lines, insert_or_update_toc};
pub use undo::get_global_cursor_char;
pub use undo::has_doc_undo_history;
pub use undo::record_doc_typing;
pub use undo::record_doc_undo_checkpoint;
pub use undo::set_global_cursor_char;
pub use undo::sync_doc_undo_after_mutation;
pub use undo::sync_doc_undo_external_for_path;
pub use undo::try_doc_undo_redo;
pub use unicode::finish_unicode_text_shortcuts;
pub use unicode::handle_unicode_text_shortcuts;

#[derive(Clone, Copy)]
/// 结构体：分块 Context。
pub struct ChunkContext {
    pub doc_editor_id: egui::Id,
    pub chunk_char_offset: usize,
    pub doc_char_len: usize,
    pub is_chunked: bool,
    pub chunk_idx: usize,
    pub chunk_count: usize,
}

#[allow(clippy::too_many_arguments)]
/// 渲染 markdown editor 分块。
pub fn render_markdown_editor_chunk(
    ui: &mut Ui,
    p: &ThemePalette,
    lang: Lang,
    today: SimpleDate,
    body: &mut String,
    editor_id: egui::Id,
    prefs: EditorPrefs,
    custom_snippets: &[CustomSlashSnippet],
    all_notes: &[NoteMeta],
    resolved_titles: &HashSet<String>,
    focus_body: bool,
    spellchecker: &mut SpellChecker,
    show_tail: bool,
    desired_rows: usize,
) -> (bool, Option<UiAction>) {
    render_markdown_editor_chunk_ex(
        ui,
        p,
        lang,
        today,
        body,
        editor_id,
        prefs,
        custom_snippets,
        all_notes,
        resolved_titles,
        focus_body,
        spellchecker,
        show_tail,
        desired_rows,
        None,
    )
}

/// Swaps the selected line(s) one line up or down, returning `(new_body, new_sel_start, new_sel_end)`.
pub fn swap_selected_lines(
    body: &str,
    sel_start: usize,
    sel_end: usize,
    move_up: bool,
) -> Option<(String, usize, usize)> {
    if body.is_empty() {
        return None;
    }
    let trailing_nl = body.ends_with('\n');
    let core = body.strip_suffix('\n').unwrap_or(body);
    let mut lines: Vec<&str> = core.split('\n').collect();
    if lines.len() < 2 {
        return None;
    }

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

    let (new_a, new_b) = if move_up {
        if first_line == 0 {
            return None;
        }
        let moved_chars = lines[first_line - 1].chars().count() + 1;
        lines[first_line - 1..=last_line].rotate_left(1);
        (a.saturating_sub(moved_chars), b.saturating_sub(moved_chars))
    } else {
        if last_line + 1 >= lines.len() {
            return None;
        }
        let moved_chars = lines[last_line + 1].chars().count() + 1;
        lines[first_line..=last_line + 1].rotate_right(1);
        (a + moved_chars, b + moved_chars)
    };

    let mut out = lines.join("\n");
    if trailing_nl {
        out.push('\n');
    }
    let out_len = out.chars().count();
    Some((out, new_a.min(out_len), new_b.min(out_len)))
}

/// WYSIWYG task toggling: when the click lands on a task line's checkbox
/// region (we approximate "the first 24 pixels of the line" — enough for the
/// glyph but never reaching the text), flip the task's `x`. Returns the new
/// body. Coordinates are relative to the galley origin and must come from
/// the same TextEdit galley the click was hit-tested against.
pub fn wys_toggle_task_at(
    body: &str,
    galley: &egui::Galley,
    galley_pos: egui::Pos2,
    click: egui::Pos2,
) -> Option<String> {
    let rel = click - galley_pos;
    if rel.x < 0.0 || rel.y < 0.0 {
        return None;
    }
    let char_idx = galley.cursor_from_pos(rel).index.0;
    // Map the click position to the source line whose text covers it.
    let mut offset = 0usize;
    let mut row_line_start = None;
    for (idx, segment) in body.split_inclusive('\n').enumerate() {
        let line = segment.trim_end_matches('\n');
        let line_start = offset;
        let line_end = line_start + line.chars().count();
        if char_idx >= line_start && char_idx <= line_end {
            row_line_start = Some((idx, line));
            break;
        }
        offset = line_end + 1;
    }
    let (row_idx, line) = row_line_start?;
    let placed = galley.rows.get(row_idx)?;
    let row_h = placed.row.size.y;
    // Click zone: the leading part of the line covering the checkbox glyph.
    let zone_w = row_h.max(14.0) * 1.7;
    if rel.x > zone_w {
        return None;
    }
    let indent_len = line.len() - line.trim_start().len();
    let head = &line[indent_len..];
    // Guard short lines: `head[..1]` / `head[6..]` panic when the line is
    // empty or shorter than the task prefix.
    if head.len() < 6 {
        return None;
    }
    let bullet = &head[..1]; // '-' or '*'
    let rest = &head[6..];
    let updated = if head.starts_with("- [ ] ") || head.starts_with("* [ ] ") {
        format!("{bullet} [x] {rest}")
    } else if head.starts_with("- [x] ")
        || head.starts_with("- [X] ")
        || head.starts_with("* [x] ")
        || head.starts_with("* [X] ")
    {
        format!("{bullet} [ ] {rest}")
    } else {
        return None;
    };
    let line_start_byte: usize = body
        .split_inclusive('\n')
        .take(row_idx)
        .map(|l| l.len())
        .sum();
    let line_end_byte = line_start_byte + line.len();
    let mut out = body.to_string();
    out.replace_range(line_start_byte..line_end_byte, &updated);
    Some(out)
}

/// Fenced code blocks in `body`: `(language, content_start, content_end)`
/// character ranges. The fence lines themselves are excluded from the range,
/// so a painted band covers exactly the code content rows. The language is
/// the text after the fence marker ("" for bare fences) and drives the
/// WYSIWYG code card header label.
pub fn code_block_char_ranges(body: &str) -> Vec<(String, usize, usize)> {
    let mut ranges = Vec::new();
    let mut in_fence: Option<char> = None;
    let mut cur_lang = String::new();
    // Character index where the CONTENT of the open block starts: the
    // first character of the first line after the opening fence.
    let mut content_start = usize::MAX;
    let mut pos = 0usize;
    for seg in body.split_inclusive('\n') {
        let line = seg.trim_end_matches('\n');
        let trimmed = line.trim_start();
        let fence_ch = if trimmed.starts_with("```") {
            Some('\u{60}')
        } else if trimmed.starts_with("~~~") {
            Some('~')
        } else {
            None
        };
        let next_pos = pos + seg.chars().count();
        if let Some(ch) = fence_ch {
            if in_fence == Some(ch) {
                // Closing fence: range covers the content rows only.
                if content_start != usize::MAX && content_start < pos {
                    ranges.push((std::mem::take(&mut cur_lang), content_start, pos));
                }
                in_fence = None;
                content_start = usize::MAX;
            } else if in_fence.is_none() {
                in_fence = Some(ch);
                cur_lang = trimmed.trim_start_matches(['`', '~']).trim().to_string();
                content_start = next_pos;
            }
        }
        pos = next_pos;
    }
    if in_fence.is_some() && content_start != usize::MAX && content_start < pos {
        ranges.push((cur_lang, content_start, pos));
    }
    ranges
}

/// For each range in `ranges`, the inclusive span of galley rows that the
/// range's text occupies, computed by accumulating character counts per row
/// (mirrors `wys_row_for_char`). Returns one `Some((first_row, last_row))`
/// per range, or `None` when the range covers no rows (empty block) — the
/// positional 1:1 correspondence lets callers zip it with `ranges`.
pub fn code_block_row_spans(
    galley: &egui::Galley,
    ranges: &[(usize, usize)],
) -> Vec<Option<(usize, usize)>> {
    let total = galley
        .rows
        .iter()
        .map(|r| r.char_count_including_newline().0)
        .sum();
    let mut spans = Vec::with_capacity(ranges.len());
    for &(a, b) in ranges {
        let a = a.min(total);
        let b = b.min(total);
        let mut acc = 0usize;
        let mut first = None;
        let mut last = 0usize;
        for (ri, placed) in galley.rows.iter().enumerate() {
            let n = placed.char_count_including_newline().0;
            let row_end = acc + n;
            if a < row_end && first.is_none() {
                first = Some(ri);
            }
            if b > acc {
                last = ri;
            }
            if first.is_some() && b <= row_end {
                break;
            }
            acc = row_end;
        }
        spans.push(first.map(|f| (f, last)));
    }
    spans
}

/// For each task line in `body`, `(char_index_of_marker_start, done)` where
/// `char_index_of_marker_start` is the character index of the marker's first
/// character (the `-`/`*`, after any leading indent). Used to paint a
/// preview-style checkbox square over the hidden marker in the WYSIWYG view.
pub fn task_line_markers(body: &str) -> Vec<(usize, bool)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    for seg in body.split_inclusive('\n') {
        let line = seg.trim_end_matches('\n');
        if let Some((prefix, _, done)) = detect_task_line(line) {
            let indent = prefix.len() - prefix.trim_start_matches(' ').len();
            out.push((pos + line[..indent].chars().count(), done));
        }
        pos += seg.chars().count();
    }
    out
}

/// Syntax visibility for the WYSIWYG reading view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WysMode {
    /// Source view: every marker is visible.
    Off,
    /// Reading view: every marker is hidden regardless of caret position.
    /// Hiding is color-only, so character positions are preserved and the
    /// stored file stays plain markdown.
    HideAll,
}

/// 构建 editor 布局 job。
pub fn build_editor_layout_job(
    text: &str,
    wrap_width: f32,
    font_size: f32,
    heading_serif: bool,
    p: &ThemePalette,
    wys: WysMode,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.break_on_newline = true;

    // Whether syntax markers are visible at all (constant for the whole job).
    let active = wys != WysMode::HideAll;

    let body_sz = font_size.clamp(14.0, 18.0);
    let base_lh = Some((body_sz * 1.6).round());
    let mono_sz = (body_sz - 1.5).max(12.0);
    let code_lh = Some((mono_sz * 1.55).round());

    let base_fmt = TextFormat {
        font_id: font_body(body_sz),
        color: p.text_primary,
        line_height: base_lh,
        ..Default::default()
    };

    // WYSIWYG code text sits on the dark code card (preview style): the same
    // color as the source view so it stays readable in both themes.
    let code_fg = p.text_secondary;

    let mut in_fence: Option<char> = None;

    for segment in text.split_inclusive('\n') {
        let (line, has_nl) = if let Some(stripped) = segment.strip_suffix('\n') {
            (stripped, "\n")
        } else {
            (segment, "")
        };
        // WYSIWYG: a line that is nothing but (partially typed) block syntax
        // is painted fully transparent — the user never sees raw markers
        // while typing them.
        if !active && wys_syntax_only_line(line) {
            let hidden = hidden_text(line);
            job.append(&hidden, 0.0, base_fmt.clone());
            if !has_nl.is_empty() {
                job.append(has_nl, 0.0, base_fmt.clone());
            }
            continue;
        }

        let trimmed = line.trim_start();
        let fence_ch = if trimmed.starts_with("```") {
            Some('`')
        } else if trimmed.starts_with("~~~") {
            Some('~')
        } else {
            None
        };

        if let Some(ch) = fence_ch {
            // WYSIWYG: the fence line itself is invisible (no background chip),
            // so the code block renders as one continuous shaded region.
            let fence_visible = active;
            let mut fmt = TextFormat {
                font_id: font_mono(mono_sz),
                color: if fence_visible {
                    code_fg
                } else {
                    p.accent_text
                },
                background: if fence_visible {
                    with_alpha(p.bg_code, 0.55)
                } else {
                    Color32::TRANSPARENT
                },
                line_height: code_lh,
                ..Default::default()
            };
            if fence_visible {
                job.append(line, 0.0, fmt.clone());
                if !has_nl.is_empty() {
                    fmt.background = Color32::TRANSPARENT;
                    job.append(has_nl, 0.0, fmt);
                }
            } else {
                // WYSIWYG: hide the fence line entirely — not only the glyphs
                // (zero-width chars) but also the line height, by giving the
                // row a tiny font and line height. Character indices are
                // unaffected. The OPENING fence row keeps a 24 pt header
                // strip: the renderer paints the "code"/language label and
                // the copy button over it, matching the split-view preview
                // card. The closing fence stays a 2 pt sliver.
                let is_opening = in_fence.is_none();
                let tiny = TextFormat {
                    font_id: font_mono(1.0),
                    color: Color32::TRANSPARENT,
                    background: Color32::TRANSPARENT,
                    line_height: Some(if is_opening { 24.0 } else { 2.0 }),
                    ..Default::default()
                };
                let hidden = hidden_text(line);
                job.append(&hidden, 0.0, tiny.clone());
                if !has_nl.is_empty() {
                    job.append(has_nl, 0.0, tiny);
                }
            }
            if in_fence == Some(ch) {
                in_fence = None;
            } else if in_fence.is_none() {
                in_fence = Some(ch);
            }
            continue;
        }

        if in_fence.is_some() {
            // WYSIWYG: code lines get the full opaque block background so the
            // code region is clearly a separate, differently shaded block.
            let mut fmt = TextFormat {
                font_id: font_mono(mono_sz),
                color: code_fg,
                background: if active {
                    with_alpha(p.bg_code, 0.55)
                } else {
                    // WYSIWYG: transparent — the card painted behind the code
                    // block provides the block background.
                    Color32::TRANSPARENT
                },
                line_height: code_lh,
                ..Default::default()
            };
            job.append(line, 0.0, fmt.clone());
            if !has_nl.is_empty() {
                fmt.background = Color32::TRANSPARENT;
                job.append(has_nl, 0.0, fmt);
            }
            continue;
        }

        // Heading lines (Serif or Sans per user preference)
        if let Some((prefix_len, h_size, kind)) = detect_heading(line, body_sz) {
            let marker = &line[..prefix_len];
            let content = &line[prefix_len..];
            let h_font = match (kind, heading_serif) {
                (1, true) => font_serif_bold(h_size),
                (1, false) => font_bold(h_size),
                (2, true) => font_serif_semibold(h_size),
                (2, false) => font_semibold(h_size),
                _ => font_semibold(h_size),
            };
            let lh = h_size * 1.45;
            let marker_txt = if active {
                marker.to_string()
            } else {
                hidden_text(marker)
            };
            job.append(
                &marker_txt,
                0.0,
                TextFormat {
                    font_id: font_mono(h_size * 0.68),
                    color: p.text_muted,
                    line_height: Some(lh),
                    ..Default::default()
                },
            );
            job.append(
                content,
                0.0,
                TextFormat {
                    font_id: h_font.clone(),
                    color: p.text_primary,
                    line_height: Some(lh),
                    ..Default::default()
                },
            );
            if !has_nl.is_empty() {
                job.append(
                    has_nl,
                    0.0,
                    TextFormat {
                        font_id: h_font,
                        color: p.text_primary,
                        line_height: Some(lh),
                        ..Default::default()
                    },
                );
            }
            continue;
        }

        // Blockquotes
        if trimmed.starts_with("> ") || trimmed == ">" {
            let indent_len = line.len() - trimmed.len();
            if indent_len > 0 {
                job.append(&line[..indent_len], 0.0, base_fmt.clone());
            }
            let marker_len = if trimmed.starts_with("> ") { 2 } else { 1 };
            let marker_txt = if active {
                trimmed[..marker_len].to_string()
            } else {
                hidden_text(&trimmed[..marker_len])
            };
            job.append(
                &marker_txt,
                0.0,
                TextFormat {
                    font_id: font_bold(body_sz),
                    color: p.accent_text,
                    line_height: base_lh,
                    ..Default::default()
                },
            );
            let quote_fmt = TextFormat {
                font_id: font_body(body_sz),
                color: p.text_secondary,
                italics: true,
                line_height: base_lh,
                ..Default::default()
            };
            append_inline_markdown(&mut job, &trimmed[marker_len..], &quote_fmt, p, !active);
            if !has_nl.is_empty() {
                job.append(has_nl, 0.0, base_fmt.clone());
            }
            continue;
        }

        // Checklists (`- [ ] ` / `- [x] `)
        if let Some((prefix, rest, done)) = detect_task_line(line) {
            // WYSIWYG: on inactive lines render a checkbox glyph instead of
            // the raw "- [ ] " syntax. Padded to the prefix's char count so
            // caret positions are unaffected.
            let (prefix_txt, prefix_color) = if active {
                (
                    prefix.to_string(),
                    if done { p.success } else { p.accent_text },
                )
            } else {
                // WYSIWYG: hide the raw marker — the renderer paints a
                // preview-style checkbox square at this character's
                // position. The padding spaces keep the text clear of the
                // square and preserve character indices.
                let pad = prefix.chars().count().saturating_sub(1);
                (
                    format!("\u{200B}{}", " ".repeat(pad)),
                    if done { p.text_muted } else { p.text_secondary },
                )
            };
            job.append(
                &prefix_txt,
                0.0,
                TextFormat {
                    font_id: font_mono(mono_sz),
                    color: prefix_color,
                    line_height: base_lh,
                    ..Default::default()
                },
            );
            let mut task_fmt = base_fmt.clone();
            if done {
                task_fmt.color = p.text_muted;
                task_fmt.strikethrough = Stroke::new(1.0_f32, p.text_muted);
            }
            append_inline_markdown(&mut job, rest, &task_fmt, p, !active);
            if !has_nl.is_empty() {
                job.append(has_nl, 0.0, base_fmt.clone());
            }
            continue;
        }

        // Bullets (`- ` / `* `)
        if let Some((prefix, rest)) = detect_bullet_line(line) {
            // WYSIWYG: show a bullet dot instead of the raw "- " marker
            // (same 2-char length, caret positions unaffected).
            let (prefix_txt, prefix_color) = if active {
                (prefix.to_string(), p.accent_text)
            } else {
                ("\u{2022} ".to_string(), p.text_secondary)
            };
            job.append(
                &prefix_txt,
                0.0,
                TextFormat {
                    font_id: font_bold(body_sz),
                    color: prefix_color,
                    line_height: base_lh,
                    ..Default::default()
                },
            );
            append_inline_markdown(&mut job, rest, &base_fmt, p, !active);
            if !has_nl.is_empty() {
                job.append(has_nl, 0.0, base_fmt.clone());
            }
            continue;
        }

        // Horizontal rule
        if trimmed == "---" || trimmed == "***" {
            job.append(
                line,
                0.0,
                TextFormat {
                    font_id: font_mono(mono_sz),
                    color: p.text_muted,
                    line_height: base_lh,
                    ..Default::default()
                },
            );
            if !has_nl.is_empty() {
                job.append(has_nl, 0.0, base_fmt.clone());
            }
            continue;
        }

        append_inline_markdown(&mut job, line, &base_fmt, p, !active);
        if !has_nl.is_empty() {
            job.append(has_nl, 0.0, base_fmt.clone());
        }
    }

    if text.is_empty() {
        job.append("", 0.0, base_fmt);
    }
    job
}

#[cfg(test)]
#[path = "../../../tests/unit/krono_desktop__ui__markdown_editor__tests.rs"]
mod tests;
