// Auto-moved from krono-desktop/src/storage/watcher.rs (mod tests)

use super::*;
use notify::{
    event::{Flag, ModifyKind, RenameMode},
    Event, EventKind,
};
use std::sync::Barrier;

/// 同一进程里的测试共享 pid，且 cargo 会并行跑测试；只用 pid 命名时，
/// 一个用例结束时的清理会把另一个用例刚建好的目录删掉，导致偶发失败。
/// 这里再加纳秒时间戳和测试线程名，保证每个用例拿到独立目录。
fn unique_temp_dir(prefix: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    // 测试线程名里带 `::`（Windows 路径分隔符不允许），先替换成下划线。
    let thread = std::thread::current()
        .name()
        .unwrap_or("t")
        .replace([':', '\\', '/'], "_");
    std::env::temp_dir().join(format!(
        "{prefix}_{}_{}_{thread}",
        std::process::id(),
        nanos
    ))
}

fn watcher_without_thread() -> (VaultWatcher, Sender<WatcherUpdate>) {
    let (tx, rx) = mpsc::channel();
    let watcher = VaultWatcher {
        rx,
        state: Arc::new(WatchState::new(PathBuf::from("vault"))),
    };
    (watcher, tx)
}

fn file_state(files: &[(&str, i64)]) -> Snapshot {
    files
        .iter()
        .map(|&(path, time)| (path.to_owned(), (time, 8)))
        .collect()
}

#[test]
fn scoped_write_guard_tracks_in_flight_and_advances_sequence_on_drop() {
    let (watcher, _) = watcher_without_thread();
    let g1 = watcher.scoped_write();
    assert_eq!(watcher.state.in_flight_writes.load(Ordering::SeqCst), 1);
    assert_eq!(watcher.state.write_seq.load(Ordering::SeqCst), 1);
    assert!(watcher.state.suppressed_all.load(Ordering::SeqCst));

    {
        let _g2 = watcher.scoped_write();
        assert_eq!(watcher.state.in_flight_writes.load(Ordering::SeqCst), 2);
        assert_eq!(watcher.state.write_seq.load(Ordering::SeqCst), 2);
    }
    assert_eq!(watcher.state.in_flight_writes.load(Ordering::SeqCst), 1);
    assert_eq!(watcher.state.write_seq.load(Ordering::SeqCst), 3);

    drop(g1);
    assert_eq!(watcher.state.in_flight_writes.load(Ordering::SeqCst), 0);
    assert_eq!(watcher.state.write_seq.load(Ordering::SeqCst), 4);
}

#[test]
fn scoped_write_suppresses_only_its_paths() {
    let (watcher, _) = watcher_without_thread();
    let prev = file_state(&[("a.md", 1), ("b.md", 1), ("notes/c.md", 1)]);
    let next = file_state(&[("a.md", 2), ("b.md", 2), ("notes/c.md", 2)]);
    let guard = watcher.scoped_write_for(["a.md", "notes\\c.md"]);
    let mut pending = Changes::default();
    pending.paths.insert("a.md".to_owned());
    assert!(watcher
        .state
        .settle(1, Some(&prev), &mut pending, false, |_| panic!(
            "write in flight"
        ))
        .is_none());
    drop(guard);

    let settled = watcher
        .state
        .settle(1, Some(&prev), &mut pending, false, |_| next.clone());
    assert_eq!(settled, Some(next));
    assert_eq!(pending.into_update(1).unwrap().changed_paths, ["b.md"]);
}

#[test]
fn snapshot_overlapping_a_completed_write_retries_without_losing_paths() {
    let (watcher, _) = watcher_without_thread();
    let prev = file_state(&[("a.md", 1), ("b.md", 1), ("c.md", 1)]);
    let next = file_state(&[("a.md", 2), ("b.md", 1), ("c.md", 2)]);
    watcher.mark_internal_paths(["c.md"]);
    let mut pending = Changes::default();
    pending.paths.insert("b.md".to_owned());
    let snapshot_started = Barrier::new(2);
    let write_finished = Barrier::new(2);

    std::thread::scope(|scope| {
        let state = &watcher.state;
        let next = &next;
        let pending = &mut pending;
        let prev = &prev;
        let scan = scope.spawn(|| {
            state.settle(1, Some(prev), pending, false, |_| {
                snapshot_started.wait();
                write_finished.wait();
                next.clone()
            })
        });
        snapshot_started.wait();
        drop(watcher.scoped_write_for(["a.md"]));
        write_finished.wait();
        assert!(scan.join().unwrap().is_none());
    });

    let settled = watcher
        .state
        .settle(1, Some(&prev), &mut pending, false, |_| next.clone());
    assert_eq!(settled, Some(next));
    assert_eq!(pending.into_update(1).unwrap().changed_paths, ["b.md"]);
}

#[test]
fn poll_update_discards_old_epochs_and_merges_current_updates() {
    let (watcher, tx) = watcher_without_thread();
    assert_eq!(watcher.vault_epoch(), 1);
    tx.send(WatcherUpdate {
        vault_epoch: 1,
        full_rescan: true,
        changed_paths: vec!["old.md".to_owned()],
    })
    .unwrap();
    watcher.set_vault_dir(PathBuf::from("other"));
    assert_eq!(watcher.vault_epoch(), 2);
    assert_eq!(watcher.poll_update(), None);

    for (epoch, full_rescan, paths) in [
        (2, false, vec!["z.md", "a.md"]),
        (1, false, vec!["late.md"]),
        (2, true, vec!["a.md", "b.md"]),
    ] {
        tx.send(WatcherUpdate {
            vault_epoch: epoch,
            full_rescan,
            changed_paths: paths.into_iter().map(str::to_owned).collect(),
        })
        .unwrap();
    }
    let update = watcher.poll_update().unwrap();
    assert_eq!(update.vault_epoch, 2);
    assert!(update.full_rescan);
    assert_eq!(update.changed_paths, ["a.md", "b.md", "z.md"]);
    assert_eq!(watcher.poll_update(), None);
}

#[test]
fn notify_path_survives_unchanged_snapshot_metadata() {
    let (watcher, _) = watcher_without_thread();
    let prev = file_state(&[("a.md", 1)]);
    let root = Path::new("vault");
    let event = Event::new(EventKind::Modify(ModifyKind::Any)).add_path(root.join("a.md"));
    let mut pending = notify_changes(Ok(event), root);
    let settled = watcher
        .state
        .settle(1, Some(&prev), &mut pending, false, |_| prev.clone());
    assert_eq!(settled, Some(prev));
    assert_eq!(pending.into_update(1).unwrap().changed_paths, ["a.md"]);
}

#[test]
fn notify_paths_preserve_rename_ends_and_filter_hidden_and_outside_paths() {
    let root = Path::new("vault");
    let event = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
        .add_path(root.join("old.md"))
        .add_path(root.join("sub").join("new.md"))
        .add_path(root.join(".krono/index.db"))
        .add_path(root.join(".git/HEAD"))
        .add_path(root.join(".trash/note.md"))
        .add_path(root.join("sub/.hidden.md"))
        .add_path(PathBuf::from("outside.md"));
    let update = notify_changes(Ok(event), root).into_update(1).unwrap();
    assert!(!update.full_rescan);
    assert_eq!(update.changed_paths, ["old.md", "sub/new.md"]);
}

#[test]
fn notify_access_is_ignored_and_backend_uncertainty_requests_rescan() {
    let root = Path::new("vault");
    let access = Event::new(EventKind::Access(notify::event::AccessKind::Any));
    assert!(notify_changes(Ok(access), root).is_empty());
    assert!(notify_changes(Ok(Event::new(EventKind::Any)), root).full_rescan);
    let rescan = Event::new(EventKind::Other)
        .add_path(root.join("a.md"))
        .set_flag(Flag::Rescan);
    assert!(notify_changes(Ok(rescan), root).full_rescan);
    assert!(notify_changes(Err(notify::Error::generic("backend error")), root).full_rescan);
}

#[test]
fn watcher_detects_external_file_creation_promptly() {
    let dir = unique_temp_dir("krono_notify_test");
    std::fs::create_dir_all(&dir).unwrap();

    // 监视线程跑在后台，首帧要等 notify 注册和第一轮快照完成；注册完成前
    // 写入的文件不会发通知，只能靠 5 秒一次的兜底扫描发现。CI 机器慢时
    // 250ms 等不够，所以放宽等待并把轮询窗口开到 30 秒。
    let watcher = VaultWatcher::spawn(dir.clone(), egui::Context::default());
    std::thread::sleep(Duration::from_millis(750));
    std::fs::write(dir.join("external.md"), b"# Hello\n").unwrap();

    let mut detected = false;
    for _ in 0..300 {
        if watcher.poll_changed() {
            detected = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(watcher);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        detected,
        "expected notify watcher to detect external.md within 30s"
    );
}

#[test]
fn snapshot_reads_vault_without_holding_mutex() {
    let dir = unique_temp_dir("krono_snapshot_test");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("note.md"), b"# Note\n").unwrap();
    let state = WatchState::new(dir.clone());

    let snap = state
        .settle(1, None, &mut Changes::default(), false, |_| {
            let path = state.vault_dir.try_lock().unwrap().clone();
            snapshot(&path)
        })
        .unwrap();
    assert!(snap.contains_key("note.md"), "{snap:?}");

    let _ = std::fs::remove_dir_all(&dir);
}
