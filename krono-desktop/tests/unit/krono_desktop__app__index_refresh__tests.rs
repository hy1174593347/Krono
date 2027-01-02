// krono_desktop 的 app__index_refresh 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/app/index_refresh.rs (mod tests)

use super::*;
use std::time::{Duration, Instant};

#[test]
fn worker_prepares_disk_sync_batch_and_drops_stale_epochs_and_job_ids() {
    let dir = std::env::temp_dir().join(format!("krono_idx_refresh_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("hello.md"), "---\ntitle: Hello\n---\n\nBody\n").unwrap();

    let mut worker = IndexRefreshWorker::new(egui::Context::default());
    worker.schedule(IndexRefreshJob {
        job_id: 0,
        vault_epoch: 1,
        base_mutation_seq: 1,
        vault_dir: dir.clone(),
        existing: IndexFingerprints::default(),
        hinted_paths: vec![],
        force_full_hash_check: false,
        reload_active_docs: true,
        from_github_sync: false,
    });
    worker.schedule(IndexRefreshJob {
        job_id: 0,
        vault_epoch: 2,
        base_mutation_seq: 7,
        vault_dir: dir.clone(),
        existing: IndexFingerprints::default(),
        hinted_paths: vec!["hello.md".into()],
        force_full_hash_check: true,
        reload_active_docs: true,
        from_github_sync: false,
    });

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut results = Vec::new();
    while Instant::now() < deadline && results.is_empty() {
        results.extend(worker.poll());
        if results.is_empty() {
            thread::sleep(Duration::from_millis(15));
        }
    }
    assert_eq!(results.len(), 1, "expected only latest job result");
    let res = results.pop().unwrap();
    assert_eq!(res.vault_epoch, 2);
    assert_eq!(res.base_mutation_seq, 7);
    assert_eq!(res.hinted_paths, vec!["hello.md"]);
    assert!(res.force_full_hash_check);
    let batch = res.result.unwrap();
    assert_eq!(batch.notes_to_upsert.len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}
