// Git 操作相关逻辑。（AI 补充的中文注释）
use super::KronoApp;
use crate::i18n::strings;
use crate::sync::git_local::{self, BranchInfo, GitRepoStatus};
use crate::ui::components::ToastKind;
use eframe::egui;
use std::{
    collections::HashSet,
    sync::mpsc,
    time::{Duration, Instant},
};

pub enum GitJobEvent {
    Status(Result<GitRepoStatus, String>),
    Commit(Result<usize, String>),
    // Pull/Push/Fetch carry the real Result: run_git returns Err on a
    // non-zero exit, so the old `.unwrap_or_default()` turned every FAILED
    // push into an empty string that the event handler read as "synced" —
    // the user saw a success toast while nothing had actually been pushed.
    Pull(Result<String, String>),
    Push(Result<String, String>),
    Fetch(Result<String, String>),
    Stash(Result<String, String>),
    StashList(Result<String, String>),
    StashAction(Result<String, String>),
    Branches(Result<Vec<BranchInfo>, String>),
    Checkout(Result<String, String>),
    Tags(Result<String, String>),
    Remotes(Result<String, String>),
    Worktrees(Result<String, String>),
    Log(Result<String, String>),
    RemoteNames(Result<Vec<String>, String>),
    RemoteAdd(Result<String, String>),
    RemoteRemove(Result<String, String>),
    Discard(Result<String, String>),
    Revert(Result<String, String>),
    AutoSync(Result<(usize, String, String), String>),
}

/// Central-panel view selector inside the Git module (winc "Show log" /
/// "Show git output" items switch these).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GitView {
    #[default]
    Changes,
    Log,
    Output,
}

#[derive(Default)]
pub struct GitUiState {
    /// The vault directory contains a `.git` entry.
    pub repo_present: bool,
    pub status: Option<GitRepoStatus>,
    pub status_checked_at: Option<Instant>,
    pub repo_checked_at: Option<Instant>,
    pub commit_msg: String,
    /// Files unchecked in the changes list; everything else is selected.
    pub deselected: HashSet<String>,
    pub amend_last: bool,
    pub busy: bool,
    pub last_error: Option<String>,
    pub last_sync_ts: Option<i64>,
    rx: Option<mpsc::Receiver<GitJobEvent>>,
    auto_sync_due: Option<Instant>,
    push_after_commit: bool,
    /// Set while a fetch/pull cycle was kicked off by a successful Krono
    /// sync; fetch/pull toasts are suppressed in this mode so only the
    /// sync toast stays visible.
    silent_git_cycle: bool,

    // winc-parity UI state
    pub view: GitView,
    pub show_branches: bool,
    pub show_tags: bool,
    pub show_remotes: bool,
    pub show_stashes: bool,
    pub show_worktrees: bool,
    pub branches: Vec<BranchInfo>,
    pub tags_text: String,
    pub remotes_text: String,
    pub stashes_text: String,
    pub worktrees_text: String,
    pub log_text: String,
    pub new_branch_draft: String,
    pub stash_msg_draft: String,
    // winc-parity pickers
    pub show_pull_from: bool,
    pub show_push_to: bool,
    pub show_remote_add: bool,
    pub pick_remote: String,
    pub pick_branch: String,
    pub remote_name_draft: String,
    pub remote_url_draft: String,
    pub remote_names: Vec<String>,
    pub remotes_loaded: bool,
    pub show_menu: bool,
    /// Open submenu path (index chain). Persists across frames so the
    /// submenu stays open when the pointer leaves, like winc's menus.
    pub menu_path: Vec<usize>,
    pub sort_by_status: bool,
}

const REPO_CHECK_PERIOD: Duration = Duration::from_secs(5);
const STATUS_REFRESH_PERIOD: Duration = Duration::from_secs(10);
const AUTO_SYNC_GRACE: Duration = Duration::from_secs(30);

impl KronoApp {
    fn spawn_git_job<F>(&mut self, ctx: &egui::Context, job: F)
    where
        F: FnOnce() -> GitJobEvent + Send + 'static,
    {
        if self.git_ui.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx2 = ctx.clone();
        self.git_ui.rx = Some(rx);
        self.git_ui.busy = true;
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx2.request_repaint();
        });
    }

    pub(super) fn git_refresh_status(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.git_ui.status_checked_at = Some(Instant::now());
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Status(git_local::collect_status(&vault_dir))
        });
    }

    pub(super) fn git_commit_now(&mut self, ctx: &egui::Context, push_after: bool) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let message = self.git_ui.commit_msg.trim().to_string();
        let message = if message.is_empty() {
            auto_commit_message(&self.config.language)
        } else {
            message
        };
        let selected: Vec<String> = self
            .git_ui
            .status
            .as_ref()
            .map(|st| {
                st.changes
                    .iter()
                    .chain(st.untracked.iter())
                    .filter(|c| !self.git_ui.deselected.contains(&c.path))
                    .map(|c| c.repo_path.clone())
                    .collect()
            })
            .unwrap_or_default();
        let amend = self.git_ui.amend_last;
        let vault_dir = self.config.vault_dir.clone();
        self.git_ui.push_after_commit = push_after;
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Commit(git_local::commit_paths(
                &vault_dir, &selected, &message, amend,
            ))
        });
    }

    pub(super) fn git_pull_now(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Pull(git_local::pull_rebase(&vault_dir))
        });
    }

    pub(super) fn git_push_now(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || GitJobEvent::Push(git_local::push(&vault_dir)));
    }

    pub(super) fn git_fetch_now(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Fetch(git_local::fetch(&vault_dir))
        });
    }

    /// Silent local-git refresh after a successful Krono sync: fetch, then
    /// pull --rebase when a remote exists. No toasts are shown; the sync
    /// toast is the only feedback. Manual git actions keep their toasts.
    pub(super) fn git_after_sync_silent_cycle(&mut self, ctx: &egui::Context) {
        if self.git_ui.rx.is_some() || self.git_ui.silent_git_cycle {
            return;
        }
        if !git_local::has_local_git_repo(&self.config.vault_dir) {
            return;
        }
        self.git_ui.silent_git_cycle = true;
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Fetch(git_local::fetch(&vault_dir))
        });
    }

    pub(super) fn git_stash_now(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let message = self.git_ui.stash_msg_draft.trim().to_string();
        let message = if message.is_empty() {
            auto_commit_message(&self.config.language)
        } else {
            message
        };
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Stash(git_local::stash_push(&vault_dir, &message))
        });
    }

    pub(super) fn git_load_branches(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Branches(git_local::list_branches(&vault_dir))
        });
    }

    pub(super) fn git_checkout(&mut self, ctx: &egui::Context, branch: String) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Checkout(git_local::checkout(&vault_dir, &branch))
        });
    }

    pub(super) fn git_delete_branch(&mut self, ctx: &egui::Context, branch: String) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Checkout(git_local::delete_branch(&vault_dir, &branch, true))
        });
    }

    pub(super) fn git_create_branch(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let name = self.git_ui.new_branch_draft.trim().to_string();
        if name.is_empty() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Checkout(git_local::create_branch(&vault_dir, &name))
        });
    }

    pub(super) fn git_load_tags(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Tags(git_local::list_tags(&vault_dir))
        });
    }

    pub(super) fn git_load_remote_names(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::RemoteNames(Ok(git_local::remote_names(&vault_dir)))
        });
    }

    pub(super) fn git_load_remotes(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Remotes(git_local::list_remotes(&vault_dir))
        });
    }

    pub(super) fn git_load_stashes(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::StashList(git_local::stash_list(&vault_dir))
        });
    }

    pub(super) fn git_stash_action(&mut self, ctx: &egui::Context, index: usize, pop: bool) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::StashAction(git_local::stash_apply(&vault_dir, index, pop))
        });
    }

    pub(super) fn git_stash_drop(&mut self, ctx: &egui::Context, index: usize) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::StashAction(git_local::stash_drop(&vault_dir, index))
        });
    }

    pub(super) fn git_load_worktrees(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Worktrees(git_local::run_git(&vault_dir, &["worktree", "list"]))
        });
    }

    pub(super) fn git_pull_from_now(&mut self, ctx: &egui::Context, remote: &str, branch: &str) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        let remote = remote.to_string();
        let branch = branch.to_string();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Pull(git_local::pull_from(&vault_dir, &remote, &branch))
        });
    }

    pub(super) fn git_push_to_now(&mut self, ctx: &egui::Context, remote: &str, branch: &str) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        let remote = remote.to_string();
        let branch = branch.to_string();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Push(git_local::push_to(&vault_dir, &remote, &branch))
        });
    }

    pub(super) fn git_fetch_remote_now(&mut self, ctx: &egui::Context, remote: &str) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        let remote = remote.to_string();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Fetch(git_local::fetch_remote(&vault_dir, &remote))
        });
    }

    pub(super) fn git_remote_add_now(&mut self, ctx: &egui::Context, name: &str, url: &str) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        let name = name.to_string();
        let url = url.to_string();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::RemoteAdd(git_local::remote_add(&vault_dir, &name, &url))
        });
    }

    pub(super) fn git_remote_remove_now(&mut self, ctx: &egui::Context, name: &str) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        let name = name.to_string();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::RemoteRemove(git_local::remote_remove(&vault_dir, &name))
        });
    }

    pub(super) fn git_revert_now(&mut self, ctx: &egui::Context, paths: Vec<String>) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() || paths.is_empty() {
            return;
        }
        // Split tracked (checkout) from untracked (clean) paths: an
        // untracked path is not in the index, so `git checkout --` on it
        // would fail with a pathspec error.
        let (tracked, untracked): (Vec<String>, Vec<String>) = match self.git_ui.status.as_ref() {
            Some(st) => {
                // Map both path forms (vault-relative display path and
                // repo-root-relative porcelain path) to the canonical
                // vault-relative path, which is what `git clean`
                // resolves against its cwd (the vault directory).
                let find_untracked = |p: &str| -> Option<String> {
                    st.untracked.iter().find_map(|c| {
                        (c.path == p || c.repo_path == p)
                            .then(|| c.path.trim_start_matches('/').to_string())
                    })
                };
                let mut tracked: Vec<String> = Vec::new();
                let mut untracked: Vec<String> = Vec::new();
                for p in &paths {
                    match find_untracked(p) {
                        Some(clean_path) => untracked.push(clean_path),
                        None => tracked.push(p.clone()),
                    }
                }
                (tracked, untracked)
            }
            None => (paths.clone(), Vec::new()),
        };
        let vault_dir = self.config.vault_dir.clone();
        self.git_ui.busy = true;
        self.spawn_git_job(ctx, move || {
            let mut err: Option<String> = None;
            if !tracked.is_empty() {
                if let Err(e) = git_local::discard(&vault_dir, &tracked, false) {
                    err = Some(e);
                }
            }
            for p in &untracked {
                if let Err(e) = git_local::run_git(&vault_dir, &["clean", "-fd", "--", p]) {
                    err = Some(e);
                }
            }
            match err {
                None => GitJobEvent::Revert(Ok(String::new())),
                Some(e) => GitJobEvent::Revert(Err(e)),
            }
        });
    }

    pub(super) fn git_discard_now(&mut self, ctx: &egui::Context, all: bool) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        let (paths, untracked): (Vec<String>, Vec<String>) = match self.git_ui.status.as_ref() {
            Some(st) => {
                let keep = |p: &String| !self.git_ui.deselected.contains(p);
                let paths: Vec<String> = if all {
                    Vec::new()
                } else {
                    st.changes
                        .iter()
                        .filter(|c| keep(&c.path))
                        .map(|c| c.repo_path.clone())
                        .collect()
                };
                let untracked: Vec<String> = st
                    .untracked
                    .iter()
                    .map(|c| c.path.clone())
                    .filter(|p| all || keep(p))
                    .collect();
                (paths, untracked)
            }
            None => (Vec::new(), Vec::new()),
        };
        self.spawn_git_job(ctx, move || {
            let res = git_local::discard(&vault_dir, &paths, all);
            // Remove untracked files too (git clean per-path).
            for p in &untracked {
                let _ = git_local::run_git(&vault_dir, &["clean", "-fd", "--", p]);
            }
            match res {
                Ok(_) => GitJobEvent::Discard(Ok(String::new())),
                Err(e) => GitJobEvent::Discard(Err(e)),
            }
        });
    }

    pub(super) fn git_load_log(&mut self, ctx: &egui::Context) {
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        let vault_dir = self.config.vault_dir.clone();
        self.spawn_git_job(ctx, move || {
            GitJobEvent::Log(git_local::log(&vault_dir, 200))
        });
    }

    /// Called from `poll_background_events` every frame: throttled `.git`
    /// detection, background status refresh, and the git auto-sync cycle.
    pub(super) fn poll_git_events(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        // Throttled repository detection.
        if self
            .git_ui
            .repo_checked_at
            .is_none_or(|at| now.duration_since(at) >= REPO_CHECK_PERIOD)
        {
            self.git_ui.repo_checked_at = Some(now);
            let present = git_local::has_local_git_repo(&self.config.vault_dir);
            if present != self.git_ui.repo_present {
                self.git_ui.repo_present = present;
                if !present {
                    self.git_ui.status = None;
                    self.git_ui.auto_sync_due = None;
                    self.git_ui.deselected.clear();
                }
            }
        }
        // Drain a finished job.
        if let Some(rx) = self.git_ui.rx.take() {
            match rx.try_recv() {
                Ok(ev) => {
                    self.git_ui.busy = false;
                    self.handle_git_event(ctx, ev);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.git_ui.busy = false,
                Err(mpsc::TryRecvError::Empty) => self.git_ui.rx = Some(rx),
            }
        }
        if !self.git_ui.repo_present || self.git_ui.rx.is_some() {
            return;
        }
        // Background status refresh while the Git panel is visible.
        if self.view_mode == crate::ui::ViewMode::Git {
            if !self.git_ui.remotes_loaded {
                self.git_load_remote_names(ctx);
                return;
            }
            if self
                .git_ui
                .status_checked_at
                .is_none_or(|at| now.duration_since(at) >= STATUS_REFRESH_PERIOD)
            {
                self.git_refresh_status(ctx);
                return;
            }
        }
        // Auto sync cycle on the configured interval.
        if self.config.git_auto_sync && self.config.auto_sync_interval_mins > 0 {
            let interval = Duration::from_secs(u64::from(self.config.auto_sync_interval_mins) * 60);
            match self.git_ui.auto_sync_due {
                None => {
                    self.git_ui.auto_sync_due = Some(now + AUTO_SYNC_GRACE);
                }
                Some(at) if now < at => {
                    ctx.request_repaint_after(at.saturating_duration_since(now));
                }
                Some(_) => {
                    self.git_ui.auto_sync_due = Some(now + interval);
                    let vault_dir = self.config.vault_dir.clone();
                    let message = auto_commit_message(&self.config.language);
                    self.spawn_git_job(ctx, move || {
                        GitJobEvent::AutoSync(git_local::auto_sync_cycle(&vault_dir, &message))
                    });
                }
            }
        }
    }

    fn handle_git_event(&mut self, ctx: &egui::Context, ev: GitJobEvent) {
        let lang = self.config.language;
        let s = strings(lang);
        match ev {
            GitJobEvent::Status(Ok(status)) => {
                // Prune selection state for files that disappeared.
                let live: HashSet<String> = status
                    .changes
                    .iter()
                    .chain(status.untracked.iter())
                    .map(|c| c.path.clone())
                    .collect();
                self.git_ui.deselected.retain(|p| live.contains(p));
                self.git_ui.status = Some(status);
                self.git_ui.last_error = None;
            }
            GitJobEvent::Status(Err(err)) => {
                self.git_ui.last_error = Some(err);
            }
            GitJobEvent::Commit(Ok(count)) => {
                let push_after = std::mem::take(&mut self.git_ui.push_after_commit);
                self.git_ui.commit_msg.clear();
                self.git_ui.amend_last = false;
                self.git_ui.last_error = None;
                if count > 0 {
                    let msg = if count == 1 {
                        s.git_committed_one.to_string()
                    } else {
                        s.git_committed_many.replace("{n}", &count.to_string())
                    };
                    self.push_toast(msg, ToastKind::Success);
                }
                if push_after && git_local::has_remote(&self.config.vault_dir) {
                    let vault_dir = self.config.vault_dir.clone();
                    self.spawn_git_job(ctx, move || GitJobEvent::Push(git_local::push(&vault_dir)));
                } else {
                    self.refresh_git_status_after_mutation(ctx);
                }
            }
            GitJobEvent::Commit(Err(err)) => {
                self.git_ui.push_after_commit = false;
                self.push_toast(translate_git_error(&err, lang), ToastKind::Error);
                self.git_ui.last_error = Some(err);
            }
            GitJobEvent::Pull(Ok(msg)) => {
                let silent = std::mem::replace(&mut self.git_ui.silent_git_cycle, false);
                self.git_ui.last_error = None;
                self.git_ui.last_sync_ts = Some(chrono::Utc::now().timestamp());
                let shown = if msg.trim().is_empty() {
                    s.git_synced_ok.to_string()
                } else {
                    msg
                };
                if !silent {
                    self.push_toast(shown, ToastKind::Success);
                }
                self.schedule_background_index_refresh(ctx, vec![], true, true, true);
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Pull(Err(err)) => {
                // A failed pull must never masquerade as "synced".
                let silent = std::mem::replace(&mut self.git_ui.silent_git_cycle, false);
                self.git_ui.last_error = Some(err.clone());
                if !silent {
                    self.push_toast(translate_git_error(&err, lang), ToastKind::Error);
                }
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Push(Ok(msg)) => {
                self.git_ui.last_error = None;
                self.git_ui.last_sync_ts = Some(chrono::Utc::now().timestamp());
                let shown = if msg.trim().is_empty() {
                    // git push prints its progress on stderr; empty stdout
                    // on exit 0 still means the push succeeded.
                    s.git_synced_ok.to_string()
                } else {
                    msg
                };
                self.push_toast(shown, ToastKind::Success);
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Push(Err(err)) => {
                // The reported bug: without this arm every failed push was
                // flattened to "" and shown as a success toast.
                self.git_ui.last_error = Some(err.clone());
                self.push_toast(translate_git_error(&err, lang), ToastKind::Error);
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Fetch(Ok(_)) => {
                self.git_ui.last_error = None;
                if self.git_ui.silent_git_cycle {
                    // Sync-triggered cycle: stay silent, chain into pull.
                    if git_local::has_remote(&self.config.vault_dir) {
                        let vault_dir = self.config.vault_dir.clone();
                        self.spawn_git_job(ctx, move || {
                            GitJobEvent::Pull(git_local::pull_rebase(&vault_dir))
                        });
                    } else {
                        self.git_ui.silent_git_cycle = false;
                    }
                } else {
                    self.push_toast(s.git_fetch_done.to_string(), ToastKind::Success);
                }
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Fetch(Err(err)) => {
                self.git_ui.last_error = Some(err.clone());
                if self.git_ui.silent_git_cycle {
                    self.git_ui.silent_git_cycle = false;
                } else {
                    self.push_toast(translate_git_error(&err, lang), ToastKind::Error);
                }
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Stash(Ok(out)) => {
                self.git_ui.last_error = None;
                if out.contains("No local changes") || out.contains("没有本地更改") {
                    self.push_toast(s.git_nothing_to_stash.to_string(), ToastKind::Info);
                } else {
                    self.push_toast(s.git_stashed_ok.to_string(), ToastKind::Success);
                }
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Stash(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::StashList(Ok(text)) => {
                self.git_ui.last_error = None;
                self.git_ui.stashes_text = text;
            }
            GitJobEvent::StashList(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::StashAction(Ok(_)) => {
                self.git_ui.last_error = None;
                self.push_toast(s.git_synced_ok.to_string(), ToastKind::Success);
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::StashAction(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::Branches(Ok(list)) => {
                self.git_ui.last_error = None;
                self.git_ui.branches = list;
            }
            GitJobEvent::Branches(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::Checkout(Ok(_)) => {
                self.git_ui.last_error = None;
                self.push_toast(s.git_synced_ok.to_string(), ToastKind::Success);
                self.git_ui.new_branch_draft.clear();
                self.git_load_branches(ctx);
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Checkout(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::Tags(Ok(text)) => {
                self.git_ui.last_error = None;
                self.git_ui.tags_text = text;
            }
            GitJobEvent::Tags(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::Remotes(Ok(text)) => {
                self.git_ui.last_error = None;
                self.git_ui.remotes_text = text;
            }
            GitJobEvent::Remotes(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::Worktrees(Ok(text)) => {
                self.git_ui.last_error = None;
                self.git_ui.worktrees_text = text;
            }
            GitJobEvent::Worktrees(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::RemoteNames(Ok(names)) => {
                self.git_ui.last_error = None;
                self.git_ui.remote_names = names;
                self.git_ui.remotes_loaded = true;
            }
            GitJobEvent::RemoteNames(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::RemoteAdd(Ok(_)) => {
                self.git_ui.last_error = None;
                self.git_ui.show_remote_add = false;
                self.git_ui.remote_name_draft.clear();
                self.git_ui.remote_url_draft.clear();
                self.push_toast(s.git_remote_added.to_string(), ToastKind::Success);
                self.git_ui.remotes_loaded = false;
                self.git_load_remotes(ctx);
            }
            GitJobEvent::RemoteAdd(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::RemoteRemove(Ok(_)) => {
                self.git_ui.last_error = None;
                self.push_toast(s.git_remote_removed.to_string(), ToastKind::Success);
                self.git_ui.remotes_loaded = false;
                self.git_load_remotes(ctx);
            }
            GitJobEvent::RemoteRemove(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::Discard(Ok(_)) => {
                self.git_ui.last_error = None;
                self.push_toast(s.git_discarded.to_string(), ToastKind::Success);
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Discard(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::Revert(Ok(_)) => {
                self.git_ui.last_error = None;
                self.push_toast(s.git_reverted.to_string(), ToastKind::Success);
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::Revert(Err(err)) => {
                self.push_toast(translate_git_error(&err, lang), ToastKind::Error);
                self.git_ui.last_error = Some(err);
            }
            GitJobEvent::Log(Ok(text)) => {
                self.git_ui.last_error = None;
                self.git_ui.log_text = text;
            }
            GitJobEvent::Log(Err(err)) => self.git_ui.last_error = Some(err),
            GitJobEvent::AutoSync(Ok((count, _pull, _push))) => {
                self.git_ui.last_error = None;
                self.git_ui.last_sync_ts = Some(chrono::Utc::now().timestamp());
                if count > 0 {
                    self.schedule_background_index_refresh(ctx, vec![], true, true, true);
                }
                self.refresh_git_status_after_mutation(ctx);
            }
            GitJobEvent::AutoSync(Err(err)) => {
                self.git_ui.last_error = Some(err);
            }
        }
    }

    fn refresh_git_status_after_mutation(&mut self, ctx: &egui::Context) {
        self.git_ui.status_checked_at = None;
        if self.view_mode == crate::ui::ViewMode::Git {
            self.git_refresh_status(ctx);
        }
    }
}

pub(crate) fn auto_commit_message(lang: &crate::i18n::Lang) -> String {
    match lang {
        crate::i18n::Lang::Ru => "Krono: автосохранение".to_string(),
        crate::i18n::Lang::En => "Krono: autosave".to_string(),
        crate::i18n::Lang::Zh => "Krono：自动保存".to_string(),
    }
}

pub(crate) fn translate_git_error(err: &str, lang: crate::i18n::Lang) -> String {
    let s = strings(lang);
    if err == "git_not_found" {
        s.git_exe_missing.to_string()
    } else if let Some(rest) = err.strip_prefix("git_spawn_failed: ") {
        rest.to_string()
    } else if err.starts_with("git_failed_exit") {
        s.git_command_failed.to_string()
    } else {
        err.to_string()
    }
}
