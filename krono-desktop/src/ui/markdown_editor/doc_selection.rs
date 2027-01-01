//! Selection that spans the chunked editor: text chunks, images and live tables are separate
//! egui widgets, so a doc-wide range is tracked here and painted per chunk.
//!
//! All offsets in this module are **char** offsets into the note body (never bytes): the body is
//! full of Cyrillic, and chunk offsets come from `chunk_char_offset`.

use crate::ui::markdown_assist::char_to_byte;
use eframe::egui;
use eframe::egui::{Pos2, Rect};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DocSelection {
    pub anchor: usize,
    pub head: usize,
}

impl DocSelection {
    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    pub fn range(&self) -> (usize, usize) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    pub fn clamped(self, total_chars: usize) -> Self {
        Self {
            anchor: self.anchor.min(total_chars),
            head: self.head.min(total_chars),
        }
    }

    /// True when this selection intersects `[start, end)`.
    pub fn covers(&self, start: usize, end: usize) -> bool {
        let (a, b) = self.range();
        a < end && start < b
    }
}

pub fn doc_selection_id(doc_editor_id: egui::Id) -> egui::Id {
    doc_editor_id.with("doc_selection")
}

pub fn doc_selection(ctx: &egui::Context, doc_editor_id: egui::Id) -> Option<DocSelection> {
    ctx.data(|d| d.get_temp::<DocSelection>(doc_selection_id(doc_editor_id)))
}

pub fn set_doc_selection(ctx: &egui::Context, doc_editor_id: egui::Id, sel: DocSelection) {
    ctx.data_mut(|d| d.insert_temp(doc_selection_id(doc_editor_id), sel));
}

pub fn clear_doc_selection(ctx: &egui::Context, doc_editor_id: egui::Id) {
    ctx.data_mut(|d| d.remove::<DocSelection>(doc_selection_id(doc_editor_id)));
}

/// Byte range for a char range, or `None` when the range is outside the body.
pub fn char_span_bytes(body: &str, a: usize, b: usize) -> Option<(usize, usize)> {
    if a > b {
        return None;
    }
    let total = body.chars().count();
    if b > total {
        return None;
    }
    Some((char_to_byte(body, a), char_to_byte(body, b)))
}

pub fn selection_text(body: &str, a: usize, b: usize) -> String {
    char_span_bytes(body, a, b)
        .and_then(|(bs, be)| body.get(bs..be))
        .unwrap_or("")
        .to_string()
}

/// Replaces `[a, b)` with `replacement`, returning the caret char offset after the edit.
pub fn replace_char_span(
    body: &mut String,
    a: usize,
    b: usize,
    replacement: &str,
) -> Option<usize> {
    let (bs, be) = char_span_bytes(body, a, b)?;
    body.replace_range(bs..be, replacement);
    Some(a + replacement.chars().count())
}

/// One rendered body block, used for pointer hit-testing across chunks and live blocks.
#[derive(Clone)]
pub enum SegHit {
    Text {
        char_start: usize,
        char_end: usize,
        rect: Rect,
        editor_id: egui::Id,
        galley: Arc<egui::Galley>,
        galley_pos: Pos2,
    },
    Block {
        char_start: usize,
        char_end: usize,
        rect: Rect,
    },
}

impl SegHit {
    pub fn char_span(&self) -> (usize, usize) {
        match self {
            SegHit::Text {
                char_start,
                char_end,
                ..
            }
            | SegHit::Block {
                char_start,
                char_end,
                ..
            } => (*char_start, *char_end),
        }
    }

    pub fn rect(&self) -> Rect {
        match self {
            SegHit::Text { rect, .. } | SegHit::Block { rect, .. } => *rect,
        }
    }
}

pub fn caret_in_hit(hit: &SegHit, pos: Pos2) -> usize {
    match hit {
        SegHit::Text {
            char_start,
            char_end,
            galley,
            galley_pos,
            ..
        } => {
            let cc = galley.cursor_from_pos(pos - *galley_pos);
            (char_start + cc.index.0).min(*char_end)
        }
        SegHit::Block {
            char_start,
            char_end,
            rect,
        } => {
            if pos.y < rect.center().y {
                *char_start
            } else {
                *char_end
            }
        }
    }
}

/// Char offset nearest to `pos`: exact rect hit first, then the vertically closest block.
pub fn hit_char_at(hits: &[SegHit], pos: Pos2) -> Option<usize> {
    if hits.is_empty() {
        return None;
    }
    if let Some(hit) = hits.iter().find(|h| h.rect().contains(pos)) {
        return Some(caret_in_hit(hit, pos));
    }
    let nearest = hits.iter().min_by(|a, b| {
        (a.rect().center().y - pos.y)
            .abs()
            .total_cmp(&(b.rect().center().y - pos.y).abs())
    })?;
    let r = nearest.rect();
    let clamped = Pos2::new(
        pos.x.clamp(r.left(), r.right()),
        pos.y.clamp(r.top(), r.bottom()),
    );
    Some(caret_in_hit(nearest, clamped))
}

pub fn segment_index_at(hits: &[SegHit], char_pos: usize) -> Option<usize> {
    hits.iter().position(|h| {
        let (s, e) = h.char_span();
        char_pos >= s && char_pos < e
    })
}

/// True when `a..b` cannot be handled by a single `TextEdit` widget.
pub fn spans_segments(hits: &[SegHit], a: usize, b: usize) -> bool {
    match (segment_index_at(hits, a), segment_index_at(hits, b)) {
        (Some(x), Some(y)) => x != y,
        _ => true,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/krono_desktop__ui__markdown_editor__doc_selection__tests.rs"]
mod tests;
