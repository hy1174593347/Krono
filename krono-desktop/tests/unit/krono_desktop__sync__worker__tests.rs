// krono_desktop 的 sync__worker 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/worker.rs (mod tests)

use super::*;
use std::time::Duration;

fn poll_until_event(worker: &mut SyncWorker) -> Vec<SyncEvent> {
    for _ in 0..200 {
        let events = worker.poll();
        if !events.is_empty() {
            return events;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for SyncWorker event");
}

#[test]
fn new_worker_starts_idle_with_empty_poll() {
    let mut worker = SyncWorker::new();
    assert!(!worker.is_busy());
    assert!(worker.poll().is_empty());
}

#[test]
fn start_test_lifecycle_sets_busy_and_delivers_event() {
    let mut worker = SyncWorker::new();
    worker.start_test(
        "owner/repo".into(),
        Zeroizing::new(String::new()),
        Lang::En,
        egui::Context::default(),
    );
    assert!(worker.is_busy());

    let events = poll_until_event(&mut worker);
    assert_eq!(events.len(), 1);
    match &events[0] {
        SyncEvent::TestResult(Err(msg)) => {
            assert!(msg.contains("Token"), "unexpected message: {msg}");
        }
        other => panic!("expected TestResult(Err), got {other:?}"),
    }
    assert!(!worker.is_busy());
    assert!(worker.poll().is_empty());
}

#[test]
fn start_sync_lifecycle_sets_busy_and_round_trips_request_identity() {
    let mut worker = SyncWorker::new();
    let launched = worker.start_sync(
        SyncRequest {
            vault_dir: PathBuf::from("nonexistent-vault"),
            base_hashes: HashMap::new(),
            repo: "owner/repo".into(),
            branch: "main".into(),
            token: Zeroizing::new(String::new()),
            lang: Lang::Ru,
            vault_epoch: 12,
            origin: SyncOrigin::Auto,
            save_revision: 34,
            conflict_resolutions: HashMap::new(),
        },
        egui::Context::default(),
    );
    assert!(worker.is_busy());

    let events = poll_until_event(&mut worker);
    assert_eq!(events.len(), 1);
    let expected = SyncRequestIdentity {
        request_id: 1,
        vault_epoch: 12,
        repo: "owner/repo".into(),
        branch: "main".into(),
        origin: SyncOrigin::Auto,
        save_revision: 34,
    };
    assert_eq!(launched, Some(expected.clone()));
    assert!(
        matches!(&events[0], SyncEvent::SyncResult { identity, result: Err(_) } if identity == &expected)
    );
    assert!(!worker.is_busy());
    assert!(worker.poll().is_empty());
}

#[test]
fn start_calls_are_ignored_while_busy() {
    let mut worker = SyncWorker::new();
    worker.busy = true;

    worker.start_test(
        "owner/repo".into(),
        Zeroizing::new(String::new()),
        Lang::En,
        egui::Context::default(),
    );
    let launched = worker.start_sync(
        SyncRequest {
            vault_dir: PathBuf::from("nonexistent-vault"),
            base_hashes: HashMap::new(),
            repo: "owner/repo".into(),
            branch: "main".into(),
            token: Zeroizing::new(String::new()),
            lang: Lang::En,
            vault_epoch: 1,
            origin: SyncOrigin::Manual,
            save_revision: 0,
            conflict_resolutions: HashMap::new(),
        },
        egui::Context::default(),
    );
    assert_eq!(launched, None);

    assert!(worker.is_busy());
    assert!(worker.poll().is_empty());
}

fn test_identity() -> SyncRequestIdentity {
    SyncRequestIdentity {
        request_id: 1,
        vault_epoch: 1,
        repo: "owner/repo".into(),
        branch: "main".into(),
        origin: SyncOrigin::Manual,
        save_revision: 0,
    }
}

#[test]
fn handle_spawn_result_err_keeps_idle_and_queues_error_event() {
    let mut worker = SyncWorker::new();

    worker.handle_spawn_result::<()>(Err(std::io::Error::other("os limit")), |msg| {
        SyncEvent::TestResult(Err(msg))
    });
    assert!(!worker.is_busy());
    let evs = worker.poll();
    assert_eq!(evs.len(), 1);
    match &evs[0] {
        SyncEvent::TestResult(Err(msg)) => assert!(msg.contains("spawn thread: os limit")),
        other => panic!("expected TestResult(Err), got {other:?}"),
    }

    worker.handle_spawn_result::<()>(Err(std::io::Error::other("oom")), |msg| {
        SyncEvent::SyncResult {
            identity: test_identity(),
            result: Err(msg),
        }
    });
    assert!(!worker.is_busy());
    let evs = worker.poll();
    assert_eq!(evs.len(), 1);
    match &evs[0] {
        SyncEvent::SyncResult {
            result: Err(msg), ..
        } => assert!(msg.contains("spawn thread: oom")),
        other => panic!("expected SyncResult(Err), got {other:?}"),
    }

    worker.handle_spawn_result(Ok(()), |msg| SyncEvent::TestResult(Err(msg)));
    assert!(worker.is_busy());
}

#[test]
fn poll_drains_multiple_events_in_order_and_clears_busy() {
    let mut worker = SyncWorker::new();
    worker.busy = true;
    worker
        .tx
        .send(SyncEvent::TestResult(Err("first".into())))
        .unwrap();
    worker
        .tx
        .send(SyncEvent::SyncResult {
            identity: test_identity(),
            result: Err("second".into()),
        })
        .unwrap();

    let events = worker.poll();
    assert!(!worker.is_busy());
    assert_eq!(events.len(), 2);
    assert!(matches!(&events[0], SyncEvent::TestResult(Err(m)) if m == "first"));
    assert!(matches!(&events[1], SyncEvent::SyncResult { result: Err(m), .. } if m == "second"));
    assert!(worker.poll().is_empty());
}
