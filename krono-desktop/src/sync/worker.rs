//! 同步工作线程：后台执行上传/下载任务。（AI 补充的中文注释）
use crate::i18n::Lang;
use crate::sync::github::{sync_with_github, test_connection, ConflictSide, RepoInfo, SyncSummary};
use eframe::egui;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// 枚举：同步 Origin。
pub enum SyncOrigin {
    Manual,
    Auto,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 结构体：同步请求 Identity。
pub struct SyncRequestIdentity {
    pub request_id: u64,
    pub vault_epoch: u64,
    pub repo: String,
    pub branch: String,
    pub origin: SyncOrigin,
    pub save_revision: u64,
}

#[derive(Clone, Debug)]
/// 枚举：同步 Event。
pub enum SyncEvent {
    TestResult(Result<RepoInfo, String>),
    SyncResult {
        identity: SyncRequestIdentity,
        result: Result<SyncSummary, String>,
    },
}

/// 结构体：同步工作线程。
pub struct SyncWorker {
    tx: Sender<SyncEvent>,
    rx: Receiver<SyncEvent>,
    busy: bool,
    next_request_id: u64,
}

/// 结构体：同步请求。
pub struct SyncRequest {
    pub vault_dir: PathBuf,
    pub base_hashes: HashMap<String, String>,
    pub repo: String,
    pub branch: String,
    pub token: Zeroizing<String>,
    pub lang: Lang,
    pub vault_epoch: u64,
    pub origin: SyncOrigin,
    pub save_revision: u64,
    /// User decisions for previously detected modify/modify conflicts.
    /// Empty on a normal run: unresolved conflicts are then reported back
    /// via [`SyncSummary::pending_conflicts`] for the UI to ask about.
    pub conflict_resolutions: HashMap<String, ConflictSide>,
}

impl SyncWorker {
    /// 新建。
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            busy: false,
            next_request_id: 1,
        }
    }

    /// 判断是否忙碌。
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    fn handle_spawn_result<T>(
        &mut self,
        res: std::io::Result<T>,
        err_event: impl FnOnce(String) -> SyncEvent,
    ) {
        match res {
            Ok(_) => self.busy = true,
            Err(e) => {
                let _ = self.tx.send(err_event(format!("spawn thread: {e}")));
            }
        }
    }

    /// 启动 test。
    pub fn start_test(
        &mut self,
        repo: String,
        token: Zeroizing<String>,
        lang: Lang,
        ctx: egui::Context,
    ) {
        if self.busy {
            return;
        }
        let tx = self.tx.clone();
        let spawn_res = std::thread::Builder::new()
            .name("krono-github-test".into())
            .stack_size(crate::BG_THREAD_STACK_BYTES)
            .spawn(move || {
                let res = test_connection(&repo, &token, lang);
                let _ = tx.send(SyncEvent::TestResult(res));
                ctx.request_repaint();
            });
        self.handle_spawn_result(spawn_res, |msg| SyncEvent::TestResult(Err(msg)));
    }

    /// 启动同步。
    pub fn start_sync(
        &mut self,
        req: SyncRequest,
        ctx: egui::Context,
    ) -> Option<SyncRequestIdentity> {
        if self.busy {
            return None;
        }
        let identity = SyncRequestIdentity {
            request_id: self.next_request_id,
            vault_epoch: req.vault_epoch,
            repo: req.repo.clone(),
            branch: req.branch.clone(),
            origin: req.origin,
            save_revision: req.save_revision,
        };
        self.next_request_id += 1;
        let event_identity = identity.clone();
        let worker_ctx = ctx.clone();
        let tx = self.tx.clone();
        let spawn_res = std::thread::Builder::new()
            .name("krono-github-sync".into())
            .stack_size(crate::BG_THREAD_STACK_BYTES)
            .spawn(move || {
                let res = sync_with_github(
                    &req.vault_dir,
                    &req.base_hashes,
                    &req.repo,
                    &req.branch,
                    &req.token,
                    req.lang,
                    &req.conflict_resolutions,
                );
                let _ = tx.send(SyncEvent::SyncResult {
                    identity: event_identity,
                    result: res,
                });
                worker_ctx.request_repaint();
            });
        self.handle_spawn_result(spawn_res, |msg| SyncEvent::SyncResult {
            identity: identity.clone(),
            result: Err(msg),
        });
        if self.busy {
            Some(identity)
        } else {
            ctx.request_repaint();
            None
        }
    }

    /// 轮询。
    pub fn poll(&mut self) -> Vec<SyncEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            self.busy = false;
            events.push(ev);
        }
        events
    }
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__sync__worker__tests.rs"]
mod tests;
