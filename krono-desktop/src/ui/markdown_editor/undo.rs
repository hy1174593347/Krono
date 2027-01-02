//! 编辑器撤销：撤销/重做栈。（AI 补充的中文注释）
use crate::ui::markdown_assist::char_to_byte;
use eframe::egui;
use std::time::{Duration, Instant};

/// 常量：最大撤销 STEPS。
pub(super) const MAX_UNDO_STEPS: usize = 150;
/// 常量：最大撤销 BYTES。
pub(super) const MAX_UNDO_BYTES: usize = 8 * 1024 * 1024;

fn fast_text_hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

#[derive(Clone, Default)]
/// 结构体：Editor 撤销历史。
pub(super) struct EditorUndoHistory {
    pub(super) undo: Vec<(String, usize)>,
    pub(super) redo: Vec<(String, usize)>,
    pub(super) last_len: usize,
    pub(super) last_hash: u64,
    pub(super) last_cursor: usize,
    pub(super) last_edit_at: Option<Instant>,
    pub(super) last_op_was_delete: bool,
    pub(super) last_doc_identity: String,
}

impl EditorUndoHistory {
    fn trim_history(&mut self) {
        while self.undo.len() > MAX_UNDO_STEPS {
            self.undo.remove(0);
        }
        while self.undo.len() > 1
            && self
                .undo
                .iter()
                .chain(self.redo.iter())
                .map(|(text, _)| text.len())
                .sum::<usize>()
                > MAX_UNDO_BYTES
        {
            self.undo.remove(0);
        }
        while self
            .undo
            .iter()
            .chain(self.redo.iter())
            .map(|(text, _)| text.len())
            .sum::<usize>()
            > MAX_UNDO_BYTES
            && self.redo.len() > 1
        {
            self.redo.remove(0);
        }
    }

    /// 同步 external。
    pub(super) fn sync_external(&mut self, body: &str, cursor: usize) {
        self.sync_external_for_doc(&self.last_doc_identity.clone(), body, cursor);
    }

    /// 同步 external for doc。
    pub(super) fn sync_external_for_doc(&mut self, doc_identity: &str, body: &str, cursor: usize) {
        let hash = fast_text_hash(body);
        if doc_identity != self.last_doc_identity {
            self.undo.clear();
            self.redo.clear();
            self.last_doc_identity = doc_identity.to_string();
            self.last_len = body.len();
            self.last_hash = hash;
            self.last_cursor = cursor;
            self.last_edit_at = None;
            self.last_op_was_delete = false;
        } else if (self.last_len, self.last_hash) != (body.len(), hash) {
            self.undo.clear();
            self.redo.clear();
            self.last_len = body.len();
            self.last_hash = fast_text_hash(body);
            self.last_cursor = cursor;
            self.last_edit_at = None;
            self.last_op_was_delete = false;
        }
    }

    /// checkpoint。
    pub(super) fn checkpoint(&mut self, body: &str, cursor: usize) {
        if self.undo.last().map(|(t, _)| t.as_str()) != Some(body) {
            self.undo.push((body.to_string(), cursor));
            self.trim_history();
        }
        self.redo.clear();
        self.last_len = body.len();
        self.last_hash = fast_text_hash(body);
        self.last_cursor = cursor;
        self.last_edit_at = None;
    }

    /// 同步 after mutation。
    pub(super) fn sync_after_mutation(&mut self, body: &str, cursor: usize) {
        self.last_len = body.len();
        self.last_hash = fast_text_hash(body);
        self.last_cursor = cursor;
        self.last_edit_at = None;
    }

    /// 记录打字。
    pub(super) fn record_typing(
        &mut self,
        prev_body: &str,
        new_body: &str,
        prev_cursor: usize,
        new_cursor: usize,
        now: Instant,
    ) {
        if prev_body == new_body {
            return;
        }
        let is_delete = new_body.len() < prev_body.len();
        let pause = self
            .last_edit_at
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(450));
        let kind_changed = is_delete != self.last_op_was_delete;
        let big_delta = prev_body.len().abs_diff(new_body.len()) > 8;
        let inserted_word_sep = !is_delete
            && new_body.len() == prev_body.len() + 1
            && new_cursor > 0
            && matches!(
                new_body
                    .as_bytes()
                    .get(char_to_byte(new_body, new_cursor.saturating_sub(1))),
                Some(b' ' | b'\n')
            );

        if self.undo.is_empty() || pause || kind_changed || big_delta || inserted_word_sep {
            if self.undo.last().map(|(t, _)| t.as_str()) != Some(prev_body) {
                self.undo.push((prev_body.to_string(), prev_cursor));
                self.trim_history();
            }
            self.redo.clear();
        }
        self.last_len = new_body.len();
        self.last_hash = fast_text_hash(new_body);
        self.last_cursor = new_cursor;
        self.last_edit_at = Some(now);
        self.last_op_was_delete = is_delete;
    }

    /// 撤销。
    pub(super) fn undo(
        &mut self,
        current_body: &str,
        current_cursor: usize,
    ) -> Option<(String, usize)> {
        let (prev_text, prev_cursor) = self.undo.pop()?;
        self.redo.push((current_body.to_string(), current_cursor));
        self.trim_history();
        self.last_len = prev_text.len();
        self.last_hash = fast_text_hash(&prev_text);
        self.last_cursor = prev_cursor;
        self.last_edit_at = None;
        Some((prev_text, prev_cursor))
    }

    /// 重做。
    pub(super) fn redo(
        &mut self,
        current_body: &str,
        current_cursor: usize,
    ) -> Option<(String, usize)> {
        let (next_text, next_cursor) = self.redo.pop()?;
        self.undo.push((current_body.to_string(), current_cursor));
        self.trim_history();
        self.last_len = next_text.len();
        self.last_hash = fast_text_hash(&next_text);
        self.last_cursor = next_cursor;
        self.last_edit_at = None;
        Some((next_text, next_cursor))
    }
}

/// doc 撤销 id。
pub(super) fn doc_undo_id(doc_editor_id: egui::Id) -> egui::Id {
    doc_editor_id.with("doc_undo_history")
}

#[derive(Clone, Default)]
/// 结构体：撤销 Hist Ref。
pub(super) struct UndoHistRef(std::sync::Arc<std::sync::Mutex<EditorUndoHistory>>);

impl UndoHistRef {
    /// get or init。
    pub(super) fn get_or_init(ctx: &egui::Context, id: egui::Id) -> Self {
        if let Some(existing) = ctx.data(|d| d.get_temp::<Self>(id)) {
            return existing;
        }
        let fresh = Self::default();
        ctx.data_mut(|d| d.insert_temp(id, fresh.clone()));
        fresh
    }

    /// 同步 external。
    pub(super) fn sync_external(&self, body: &str, cursor: usize) {
        if let Ok(mut h) = self.0.lock() {
            h.sync_external(body, cursor);
        }
    }

    /// 同步 external for doc。
    pub(super) fn sync_external_for_doc(&self, doc_identity: &str, body: &str, cursor: usize) {
        if let Ok(mut h) = self.0.lock() {
            h.sync_external_for_doc(doc_identity, body, cursor);
        }
    }

    /// checkpoint。
    pub(super) fn checkpoint(&self, body: &str, cursor: usize) {
        if let Ok(mut h) = self.0.lock() {
            h.checkpoint(body, cursor);
        }
    }

    /// 同步 after mutation。
    pub(super) fn sync_after_mutation(&self, body: &str, cursor: usize) {
        if let Ok(mut h) = self.0.lock() {
            h.sync_after_mutation(body, cursor);
        }
    }

    /// 记录打字。
    pub(super) fn record_typing(
        &self,
        prev_body: &str,
        new_body: &str,
        prev_cursor: usize,
        new_cursor: usize,
        now: Instant,
    ) {
        if let Ok(mut h) = self.0.lock() {
            h.record_typing(prev_body, new_body, prev_cursor, new_cursor, now);
        }
    }

    /// 撤销。
    pub(super) fn undo(
        &self,
        current_body: &str,
        current_cursor: usize,
    ) -> Option<(String, usize)> {
        self.0.lock().ok()?.undo(current_body, current_cursor)
    }

    /// 重做。
    pub(super) fn redo(
        &self,
        current_body: &str,
        current_cursor: usize,
    ) -> Option<(String, usize)> {
        self.0.lock().ok()?.redo(current_body, current_cursor)
    }

    /// 判断是否含有历史。
    pub(super) fn has_history(&self) -> bool {
        self.0
            .lock()
            .ok()
            .is_some_and(|h| !h.undo.is_empty() || !h.redo.is_empty())
    }
}

/// global 光标 id。
pub(super) fn global_cursor_id(doc_editor_id: egui::Id) -> egui::Id {
    doc_editor_id.with("global_cursor_char")
}

/// get global 光标字符。
pub fn get_global_cursor_char(ctx: &egui::Context, doc_editor_id: egui::Id) -> Option<usize> {
    ctx.data(|d| d.get_temp::<usize>(global_cursor_id(doc_editor_id)))
}

/// 设置 global 光标字符。
pub fn set_global_cursor_char(ctx: &egui::Context, doc_editor_id: egui::Id, char_pos: usize) {
    ctx.data_mut(|d| d.insert_temp(global_cursor_id(doc_editor_id), char_pos));
}

#[cfg(test)]
/// 同步 doc 撤销 external。
pub fn sync_doc_undo_external(
    ctx: &egui::Context,
    doc_editor_id: egui::Id,
    body: &str,
    cursor_char: usize,
) {
    UndoHistRef::get_or_init(ctx, doc_undo_id(doc_editor_id)).sync_external(body, cursor_char);
}

/// 同步 doc 撤销 external for 路径。
pub fn sync_doc_undo_external_for_path(
    ctx: &egui::Context,
    doc_editor_id: egui::Id,
    doc_identity: &str,
    body: &str,
    cursor_char: usize,
) {
    UndoHistRef::get_or_init(ctx, doc_undo_id(doc_editor_id)).sync_external_for_doc(
        doc_identity,
        body,
        cursor_char,
    );
}

/// 记录 doc 撤销 checkpoint。
pub fn record_doc_undo_checkpoint(
    ctx: &egui::Context,
    doc_editor_id: egui::Id,
    prev_body: &str,
    prev_cursor_char: usize,
) {
    UndoHistRef::get_or_init(ctx, doc_undo_id(doc_editor_id))
        .checkpoint(prev_body, prev_cursor_char);
}

/// 同步 doc 撤销 after mutation。
pub fn sync_doc_undo_after_mutation(
    ctx: &egui::Context,
    doc_editor_id: egui::Id,
    new_body: &str,
    new_cursor_char: usize,
) {
    UndoHistRef::get_or_init(ctx, doc_undo_id(doc_editor_id))
        .sync_after_mutation(new_body, new_cursor_char);
}

/// 记录 doc 打字。
pub fn record_doc_typing(
    ctx: &egui::Context,
    doc_editor_id: egui::Id,
    prev_body: &str,
    new_body: &str,
    prev_cursor_char: usize,
    new_cursor_char: usize,
) {
    UndoHistRef::get_or_init(ctx, doc_undo_id(doc_editor_id)).record_typing(
        prev_body,
        new_body,
        prev_cursor_char,
        new_cursor_char,
        Instant::now(),
    );
}

/// 尝试 doc 撤销重做。
pub fn try_doc_undo_redo(
    ctx: &egui::Context,
    doc_editor_id: egui::Id,
    body: &mut String,
    current_cursor_char: usize,
    redo: bool,
) -> Option<usize> {
    let h = UndoHistRef::get_or_init(ctx, doc_undo_id(doc_editor_id));
    let res = if redo {
        h.redo(body, current_cursor_char)
    } else {
        h.undo(body, current_cursor_char)
    };
    if let Some((next_text, next_cursor)) = res {
        *body = next_text;
        Some(next_cursor.min(body.chars().count()))
    } else {
        None
    }
}

/// 判断是否含有 doc 撤销历史。
pub fn has_doc_undo_history(ctx: &egui::Context, doc_editor_id: egui::Id) -> bool {
    ctx.data(|d| d.get_temp::<UndoHistRef>(doc_undo_id(doc_editor_id)))
        .is_some_and(|h| h.has_history())
}

#[cfg(test)]
#[path = "../../../tests/unit/krono_desktop__ui__markdown_editor__undo__tests.rs"]
mod tests;
