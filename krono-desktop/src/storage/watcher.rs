// 文件变更监视：notify 监听与快照比对。（AI 补充的中文注释）
use crate::storage::vault::list_vault_files;
use eframe::egui;
use notify::{RecursiveMode, Watcher};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatcherUpdate {
    pub vault_epoch: u64,
    pub full_rescan: bool,
    pub changed_paths: Vec<String>,
}

pub struct VaultWatcher {
    rx: Receiver<WatcherUpdate>,
    state: Arc<WatchState>,
}

#[derive(Default)]
struct WatchState {
    vault_dir: Mutex<PathBuf>,
    vault_epoch: AtomicU64,
    in_flight_writes: AtomicUsize,
    write_seq: AtomicU64,
    suppressed_paths: Mutex<Vec<String>>,
    suppressed_all: AtomicBool,
    stop_flag: AtomicBool,
}

/// Keeps watcher updates pending until the internal write has finished.
pub struct InternalWriteGuard {
    state: Arc<WatchState>,
}

impl Drop for InternalWriteGuard {
    fn drop(&mut self) {
        let _writes = self.state.suppressed_paths.lock().unwrap();
        self.state.write_seq.fetch_add(1, Ordering::SeqCst);
        self.state.in_flight_writes.fetch_sub(1, Ordering::SeqCst);
    }
}

impl VaultWatcher {
    pub fn spawn(initial_vault: PathBuf, ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(WatchState::new(initial_vault));
        let worker = Arc::clone(&state);
        std::thread::Builder::new()
            .name("krono-vault-watcher".into())
            .stack_size(crate::BG_THREAD_STACK_BYTES)
            .spawn(move || worker.run(tx, ctx))
            .ok();
        Self { rx, state }
    }

    pub fn vault_epoch(&self) -> u64 {
        self.state.vault_epoch.load(Ordering::SeqCst)
    }

    pub fn set_vault_dir(&self, new_dir: PathBuf) {
        let mut suppressed = self.state.suppressed_paths.lock().unwrap();
        let mut dir = self.state.vault_dir.lock().unwrap();
        *dir = new_dir;
        suppressed.clear();
        self.state.suppressed_all.store(false, Ordering::SeqCst);
        self.state.vault_epoch.fetch_add(1, Ordering::SeqCst);
    }

    #[must_use]
    pub fn scoped_write(&self) -> InternalWriteGuard {
        self.scoped_write_for(std::iter::empty::<String>())
    }

    #[must_use]
    pub fn scoped_write_for<I, S>(&self, rel_paths: I) -> InternalWriteGuard
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.state.record_write(rel_paths, true);
        InternalWriteGuard {
            state: Arc::clone(&self.state),
        }
    }

    /// Call after an internal save/delete to prevent redundant reload notification.
    #[cfg(test)]
    pub fn mark_internal_paths<I, S>(&self, rel_paths: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.state.record_write(rel_paths, false);
    }

    pub fn poll_update(&self) -> Option<WatcherUpdate> {
        let epoch = self.vault_epoch();
        let mut pending = Changes::default();
        for update in self.rx.try_iter().filter(|u| u.vault_epoch == epoch) {
            pending.full_rescan |= update.full_rescan;
            pending.paths.extend(update.changed_paths);
        }
        pending.into_update(epoch)
    }

    #[cfg(test)]
    pub fn poll_changed(&self) -> bool {
        self.poll_update().is_some()
    }
}

impl Drop for VaultWatcher {
    fn drop(&mut self) {
        self.state.stop_flag.store(true, Ordering::Relaxed);
    }
}

type Snapshot = BTreeMap<String, (i64, u64)>;

#[derive(Default)]
struct Changes {
    full_rescan: bool,
    paths: BTreeSet<String>,
}

impl Changes {
    fn is_empty(&self) -> bool {
        !self.full_rescan && self.paths.is_empty()
    }

    fn merge(&mut self, other: Self) {
        self.full_rescan |= other.full_rescan;
        self.paths.extend(other.paths);
    }

    fn into_update(self, vault_epoch: u64) -> Option<WatcherUpdate> {
        (!self.is_empty()).then(|| WatcherUpdate {
            vault_epoch,
            full_rescan: self.full_rescan,
            changed_paths: self.paths.into_iter().collect(),
        })
    }
}

impl WatchState {
    fn new(vault_dir: PathBuf) -> Self {
        Self {
            vault_dir: Mutex::new(vault_dir),
            vault_epoch: AtomicU64::new(1),
            ..Self::default()
        }
    }

    fn record_write<I, S>(&self, rel_paths: I, scoped: bool)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let paths: Vec<_> = rel_paths
            .into_iter()
            .map(|path| path.into().replace('\\', "/"))
            .collect();
        let mut suppressed = self.suppressed_paths.lock().unwrap();
        if scoped {
            self.in_flight_writes.fetch_add(1, Ordering::SeqCst);
        }
        if paths.is_empty() {
            self.suppressed_all.store(true, Ordering::SeqCst);
        } else {
            suppressed.extend(paths);
        }
        self.write_seq.fetch_add(1, Ordering::SeqCst);
    }

    fn run(&self, tx: Sender<WatcherUpdate>, ctx: egui::Context) {
        let receive_interval = Duration::from_millis(500);
        while !self.stop_flag.load(Ordering::Relaxed) {
            let (dir, epoch) = {
                let dir = self.vault_dir.lock().unwrap();
                (dir.clone(), self.vault_epoch.load(Ordering::SeqCst))
            };
            // Each watch owns its callback and channel, so late events from the old
            // registration cannot enter a new epoch, even when the path is unchanged.
            let (fs_tx, fs_rx) = mpsc::channel();
            // macOS 的 FSEvents 上报的是真实路径（如 /private/var/...），而临时
            // 目录等符号链接路径（/var/...）必须规范化后才能和事件路径对上，
            // 否则 strip_prefix 会把所有事件都过滤掉。失败时退回绝对路径。
            let watch_root = std::fs::canonicalize(&dir)
                .or_else(|_| std::path::absolute(&dir))
                .unwrap_or_else(|_| dir.clone());
            let callback_root = watch_root.clone();
            let mut watcher = notify::recommended_watcher(move |event| {
                let changes = notify_changes(event, &callback_root);
                if !changes.is_empty() {
                    let _ = fs_tx.send(changes);
                }
            })
            .ok();
            let watched = !dir.as_os_str().is_empty()
                && watcher
                    .as_mut()
                    .is_some_and(|w| w.watch(&watch_root, RecursiveMode::Recursive).is_ok());
            let fallback_base = Duration::from_secs(if watched { 60 } else { 5 });
            // 轮廓扫描自适应退避：连续多次 snapshot 无变化就把 fallback
            // 间隔递增到上限（最多 8 倍），出现变化立即恢复，降低大 vault
            // 空闲时每分钟一次的全量磁盘遍历。
            let fallback_max = fallback_base * 8;
            let mut quiet_rounds = 0u32;
            let mut last_scan = Instant::now();
            let mut prev = None;
            let mut pending = Changes::default();

            while !self.stop_flag.load(Ordering::Relaxed)
                && self.vault_epoch.load(Ordering::SeqCst) == epoch
            {
                let fallback_interval = scale_interval(fallback_base, quiet_rounds, fallback_max);
                let settle_outcome = self.settle(
                    epoch,
                    prev.as_ref(),
                    &mut pending,
                    last_scan.elapsed() >= fallback_interval,
                    |pending| {
                        let next = snapshot(&dir);
                        for event in fs_rx.try_iter() {
                            pending.merge(event);
                        }
                        next
                    },
                );
                let settled = settle_outcome.is_some();
                if settled {
                    prev = settle_outcome;
                    last_scan = Instant::now();
                    quiet_rounds = 0;
                    if let Some(update) = std::mem::take(&mut pending).into_update(epoch) {
                        if tx.send(update).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                }
                match fs_rx.recv_timeout(receive_interval) {
                    Ok(event) => {
                        pending.merge(event);
                        quiet_rounds = 0;
                        std::thread::sleep(Duration::from_millis(180));
                        for event in fs_rx.try_iter() {
                            pending.merge(event);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        // 本轮没有产生新的 snapshot 就累计一次静默轮次。
                        if !settled {
                            quiet_rounds = quiet_rounds.saturating_add(1);
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => std::thread::sleep(receive_interval),
                }
            }
        }
    }

    fn settle(
        &self,
        epoch: u64,
        prev: Option<&Snapshot>,
        pending: &mut Changes,
        fallback_due: bool,
        read_snapshot: impl FnOnce(&mut Changes) -> Snapshot,
    ) -> Option<Snapshot> {
        // Writers, vault switches, and both snapshot checks synchronize on this lock.
        // Release it for the walk so writers can proceed while the vault is read.
        let (seq_before, suppressed_paths, suppressed_all) = {
            let mut paths = self.suppressed_paths.lock().unwrap();
            if self.vault_epoch.load(Ordering::SeqCst) != epoch
                || self.in_flight_writes.load(Ordering::SeqCst) > 0
            {
                return None;
            }
            let seq_before = self.write_seq.load(Ordering::SeqCst);
            let suppressed_all = self.suppressed_all.swap(false, Ordering::SeqCst);
            if prev.is_some()
                && !fallback_due
                && pending.is_empty()
                && paths.is_empty()
                && !suppressed_all
            {
                return None;
            }
            (seq_before, std::mem::take(&mut *paths), suppressed_all)
        };
        let next = read_snapshot(pending);
        {
            let mut paths = self.suppressed_paths.lock().unwrap();
            if self.vault_epoch.load(Ordering::SeqCst) != epoch {
                return None;
            }
            if self.in_flight_writes.load(Ordering::SeqCst) > 0
                || self.write_seq.load(Ordering::SeqCst) != seq_before
            {
                paths.extend(suppressed_paths);
                if suppressed_all {
                    self.suppressed_all.store(true, Ordering::SeqCst);
                }
                return None;
            }
        }

        if suppressed_all {
            // Legacy writes have no attribution; retain notify and snapshot hints.
            if let Some(prev) = prev {
                pending.paths.extend(
                    next.iter()
                        .filter(|(path, meta)| prev.get(*path) != Some(*meta))
                        .map(|(path, _)| path.clone()),
                );
                pending.paths.extend(
                    prev.keys()
                        .filter(|path| !next.contains_key(*path))
                        .cloned(),
                );
            }
            for path in suppressed_paths {
                pending.paths.remove(&path);
            }
        } else {
            if let Some(prev) = prev {
                pending.paths.extend(
                    next.iter()
                        .filter(|(path, meta)| prev.get(*path) != Some(*meta))
                        .map(|(path, _)| path.clone()),
                );
                pending.paths.extend(
                    prev.keys()
                        .filter(|path| !next.contains_key(*path))
                        .cloned(),
                );
            }
            for path in suppressed_paths {
                pending.paths.remove(&path);
            }
        }
        Some(next)
    }
}

fn notify_changes(result: notify::Result<notify::Event>, vault_root: &Path) -> Changes {
    let mut changes = Changes::default();
    let Ok(event) = result else {
        changes.full_rescan = true;
        return changes;
    };
    if matches!(event.kind, notify::EventKind::Access(_)) {
        return changes;
    }
    changes.full_rescan = event.paths.is_empty() || event.need_rescan();
    for path in event.paths {
        let Ok(rel) = path.strip_prefix(vault_root) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel.is_empty() {
            changes.full_rescan = true;
        } else if !krono_core::path::has_hidden_segment(&rel) {
            changes.paths.insert(rel);
        }
    }
    changes
}

/// 按静默轮次数把基础间隔指数退避到上限：静默 1→2→4→8 倍。
fn scale_interval(base: Duration, quiet_rounds: u32, max: Duration) -> Duration {
    let shift = quiet_rounds.min(3);
    let scaled = base.saturating_mul(1u32 << shift);
    scaled.min(max)
}

fn snapshot(dir: &Path) -> Snapshot {
    if dir.as_os_str().is_empty() {
        return Snapshot::new();
    }
    list_vault_files(dir)
        .into_iter()
        .map(|f| (f.rel_path, (f.modified, f.size)))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/krono_desktop__storage__watcher__tests.rs"]
mod tests;
