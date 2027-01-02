//! MRU stack for `Ctrl+Tab`, plus the state of the hold-Ctrl switcher overlay.
//!
//! `recent_tabs` is the persisted tab order (with pinned tabs first); this stack only records
//! which documents were visited, most recent first. The switcher snapshot is always the MRU
//! order merged with every open tab, so restored-session tabs cannot be missing from it.

//! 最近使用（MRU）：记录并排序最近打开的笔记。（AI 补充的中文注释）
use crate::ui::NavTarget;
use krono_core::path::VaultFileKind;
use std::time::Instant;

const MAX_MRU: usize = 32;

/// Views (`NavTarget::View`) are not tabs; they never enter the MRU list.
fn is_tab_target(target: &NavTarget) -> bool {
    !matches!(target, NavTarget::View(_))
}

/// MRU order first (only entries still open), then every other open tab, newest stack last.
pub(crate) fn merged_order(mru: &[NavTarget], open: &[NavTarget]) -> Vec<NavTarget> {
    let mut out = Vec::with_capacity(open.len().max(mru.len()));
    for target in mru {
        if is_tab_target(target) && open.contains(target) && !out.contains(target) {
            out.push(target.clone());
        }
    }
    for target in open {
        if is_tab_target(target) && !out.contains(target) {
            out.push(target.clone());
        }
    }
    out
}

#[derive(Clone, Default)]
/// 结构体：标签页最近使用。
pub(crate) struct TabMru {
    stack: Vec<NavTarget>,
}

impl TabMru {
    /// Marks `target` as the most recently used entry.
    pub(crate) fn touch(&mut self, target: &NavTarget) {
        if !is_tab_target(target) {
            return;
        }
        self.stack.retain(|t| t != target);
        self.stack.insert(0, target.clone());
        if self.stack.len() > MAX_MRU {
            self.stack.truncate(MAX_MRU);
        }
    }

    /// retain。
    pub(crate) fn retain(&mut self, keep: impl Fn(&NavTarget) -> bool) {
        self.stack.retain(|t| keep(t));
    }

    /// remap。
    pub(crate) fn remap(&mut self, mut f: impl FnMut(&mut NavTarget)) {
        for item in &mut self.stack {
            f(item);
        }
    }

    /// Rebuilds the stack from the tab bar, keeping MRU order for still-open tabs and appending
    /// the rest (restored session, opened without going through navigation hooks).
    pub(crate) fn seed(&mut self, open: &[NavTarget], active: Option<&NavTarget>) {
        let mut order = merged_order(&self.stack, open);
        if let Some(active) = active.filter(|t| is_tab_target(t)) {
            if let Some(pos) = order.iter().position(|t| t == active) {
                let item = order.remove(pos);
                order.insert(0, item);
            } else {
                order.insert(0, active.clone());
            }
        }
        order.truncate(MAX_MRU);
        self.stack = order;
    }

    /// Order of the `Ctrl+Tab` overlay: MRU first, then all remaining open tabs.
    pub(crate) fn merged_with(&self, open: &[NavTarget]) -> Vec<NavTarget> {
        merged_order(&self.stack, open)
    }
}

#[derive(Clone)]
/// 结构体：标签页切换 Entry。
pub(crate) struct TabSwitchEntry {
    pub target: NavTarget,
    pub title: String,
    pub kind: VaultFileKind,
}

#[derive(Clone)]
/// 结构体：Ctrl 标签页 State。
pub(crate) struct CtrlTabState {
    /// Document that was active when the switcher opened; `Esc` returns to it.
    pub original: Option<NavTarget>,
    /// Frozen snapshot: cycling must not reorder it, only `Ctrl` release commits.
    pub entries: Vec<TabSwitchEntry>,
    pub selected: usize,
    pub opened_at: Instant,
    /// Set on the second `Tab`; the overlay is hidden until then or after the hold delay.
    pub second_press: bool,
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__app__mru__tests.rs"]
mod tests;
