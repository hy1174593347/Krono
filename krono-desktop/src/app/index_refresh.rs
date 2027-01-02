//! 后台索引刷新工作线程：增量扫描磁盘并准备更新批次。（AI 补充的中文注释）
use super::super::storage::index::{prepare_disk_sync_batch, IndexFingerprints, PreparedDiskSync};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc,
    },
    thread,
};

/// 结构体：索引 Refresh Job。
pub(crate) struct IndexRefreshJob {
    pub(crate) job_id: u64,
    pub(crate) vault_epoch: u64,
    pub(crate) base_mutation_seq: u64,
    pub(crate) vault_dir: PathBuf,
    pub(crate) existing: IndexFingerprints,
    pub(crate) hinted_paths: Vec<String>,
    pub(crate) force_full_hash_check: bool,
    pub(crate) reload_active_docs: bool,
    pub(crate) from_github_sync: bool,
}

/// 结构体：索引 Refresh 结果。
pub(crate) struct IndexRefreshResult {
    pub(crate) job_id: u64,
    pub(crate) vault_epoch: u64,
    pub(crate) base_mutation_seq: u64,
    pub(crate) hinted_paths: Vec<String>,
    pub(crate) force_full_hash_check: bool,
    pub(crate) reload_active_docs: bool,
    pub(crate) from_github_sync: bool,
    pub(crate) result: Result<PreparedDiskSync, String>,
}

/// 结构体：索引 Refresh 工作线程。
pub(crate) struct IndexRefreshWorker {
    tx: Option<mpsc::Sender<IndexRefreshJob>>,
    rx: mpsc::Receiver<IndexRefreshResult>,
    next_job_id: u64,
    latest_job_id: Arc<AtomicU64>,
    active_epoch: Arc<AtomicU64>,
}

impl IndexRefreshWorker {
    /// 新建。
    pub(crate) fn new(ctx: egui::Context) -> Self {
        let (tx, jrx) = mpsc::channel::<IndexRefreshJob>();
        let (rtx, rx) = mpsc::channel::<IndexRefreshResult>();
        let latest = Arc::new(AtomicU64::new(0));
        let epoch = Arc::new(AtomicU64::new(0));
        let latest_bg = Arc::clone(&latest);
        let epoch_bg = Arc::clone(&epoch);
        let spawned = thread::Builder::new()
            .name("krono-index-refresh".into())
            .stack_size(crate::BG_THREAD_STACK_BYTES)
            .spawn(move || {
                while let Ok(mut job) = jrx.recv() {
                    for next in jrx.try_iter() {
                        if next.vault_epoch == job.vault_epoch {
                            job.hinted_paths.extend(next.hinted_paths);
                            job.force_full_hash_check |= next.force_full_hash_check;
                            job.reload_active_docs |= next.reload_active_docs;
                            job.from_github_sync |= next.from_github_sync;
                            job.base_mutation_seq = next.base_mutation_seq;
                            job.existing = next.existing;
                            job.job_id = next.job_id;
                        } else if next.vault_epoch > job.vault_epoch {
                            job = next;
                        }
                    }
                    if job.vault_epoch < epoch_bg.load(Ordering::SeqCst)
                        || job.job_id < latest_bg.load(Ordering::SeqCst)
                    {
                        continue;
                    }
                    let result = prepare_disk_sync_batch(
                        &job.vault_dir,
                        &job.existing,
                        &job.hinted_paths,
                        job.force_full_hash_check,
                    );
                    if job.vault_epoch < epoch_bg.load(Ordering::SeqCst)
                        || job.job_id < latest_bg.load(Ordering::SeqCst)
                    {
                        continue;
                    }
                    let _ = rtx.send(IndexRefreshResult {
                        job_id: job.job_id,
                        vault_epoch: job.vault_epoch,
                        base_mutation_seq: job.base_mutation_seq,
                        hinted_paths: job.hinted_paths,
                        force_full_hash_check: job.force_full_hash_check,
                        reload_active_docs: job.reload_active_docs,
                        from_github_sync: job.from_github_sync,
                        result,
                    });
                    ctx.request_repaint();
                }
            })
            .is_ok();
        Self {
            tx: spawned.then_some(tx),
            rx,
            next_job_id: 0,
            latest_job_id: latest,
            active_epoch: epoch,
        }
    }

    /// 调度。
    pub(crate) fn schedule(&mut self, mut job: IndexRefreshJob) {
        self.next_job_id += 1;
        job.job_id = self.next_job_id;
        self.active_epoch.store(job.vault_epoch, Ordering::SeqCst);
        self.latest_job_id.store(job.job_id, Ordering::SeqCst);
        if let Some(ref tx) = self.tx {
            let _ = tx.send(job);
        }
    }

    /// 轮询。
    pub(crate) fn poll(&mut self) -> Vec<IndexRefreshResult> {
        let min_epoch = self.active_epoch.load(Ordering::SeqCst);
        let min_job_id = self.latest_job_id.load(Ordering::SeqCst);
        self.rx
            .try_iter()
            .filter(|res| res.vault_epoch >= min_epoch && res.job_id >= min_job_id)
            .collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__app__index_refresh__tests.rs"]
mod tests;
