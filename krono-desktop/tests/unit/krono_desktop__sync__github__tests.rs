// krono_desktop 的 sync__github 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/sync/github.rs (mod tests)

use super::*;

#[test]
fn mass_delete_guard_checks_empty_vault_and_eighty_percent_threshold() {
    assert!(check_mass_delete_guard(5, 0, 5, Lang::En)
        .unwrap_err()
        .contains("empty"));
    assert!(check_mass_delete_guard(10, 0, 10, Lang::En).is_err());
    assert!(check_mass_delete_guard(10, 1, 9, Lang::En).is_err());
    assert!(check_mass_delete_guard(10, 2, 8, Lang::En).is_err());
    assert!(check_mass_delete_guard(10, 9, 1, Lang::En).is_ok());
}

#[test]
fn timeout_message_omits_raw_os_error() {
    #[cfg(windows)]
    let err = io::Error::from_raw_os_error(10060);
    #[cfg(not(windows))]
    let err = io::Error::new(io::ErrorKind::TimedOut, "os error 10060");
    assert_eq!(
        format_ureq_err(err.into(), Lang::En),
        "Could not reach GitHub (connection timed out)."
    );
}

#[test]
fn distinguishes_github_rate_limits_from_permission_errors() {
    let rate_limited = "HTTP/1.1 403 Forbidden\r\nX-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: 1700000000\r\n\r\n".parse::<ureq::Response>().unwrap();
    let msg = format_ureq_err(ureq::Error::Status(403, rate_limited), Lang::En);
    assert!(msg.contains("rate limit exceeded"));
    assert!(msg.contains("22:13 UTC"));
    let secondary = ureq::Response::new(
        403,
        "Forbidden",
        r#"{"message":"You have exceeded a secondary rate limit."}"#,
    )
    .unwrap();
    assert!(
        format_ureq_err(ureq::Error::Status(403, secondary), Lang::En)
            .contains("rate limit exceeded")
    );
    let denied = ureq::Response::new(
        403,
        "Forbidden",
        r#"{"message":"Resource not accessible by personal access token"}"#,
    )
    .unwrap();
    assert!(format_ureq_err(ureq::Error::Status(403, denied), Lang::En).contains("Access denied"));
}

fn status_error(code: u16, body: &str) -> GitHubRequestError {
    ureq::Error::Status(code, ureq::Response::new(code, "GitHub", body).unwrap()).into()
}

fn status_with_headers(code: u16, headers: &str) -> GitHubRequestError {
    let response = format!("HTTP/1.1 {code} GitHub\r\n{headers}\r\n")
        .parse::<ureq::Response>()
        .unwrap();
    ureq::Error::Status(code, response).into()
}

#[test]
fn classifies_rate_limited_and_permission_denied_403s() {
    for err in [
        status_with_headers(403, "X-RateLimit-Remaining: 0\r\n"),
        status_with_headers(403, "Retry-After: 3\r\n"),
        status_with_headers(403, "Retry-After: Wed, 21 Oct 2015 07:28:00 GMT\r\n"),
        status_error(403, "Secondary RATE LIMIT exceeded"),
    ] {
        assert!(err.is_retryable());
    }
    assert!(!status_error(403, "Permission denied").is_retryable());
}

#[test]
fn honors_server_wait_only_within_single_wait_and_shared_budget() {
    let budget = SyncRetryBudget::new();
    let now = || UNIX_EPOCH + Duration::from_millis(100_500);
    let mut waits = Vec::new();
    let mut attempts = 0;
    let result = budget.retry(
        "ref",
        || {
            attempts += 1;
            match attempts {
                1 => Err(status_with_headers(429, "Retry-After: 15\r\n")),
                2 => Err(status_with_headers(429, "X-RateLimit-Reset: 115\r\n")),
                _ => Ok("head"),
            }
        },
        now,
        |delay| waits.push(delay),
    );
    assert_eq!(result.unwrap(), "head");
    assert_eq!(attempts, 3);
    assert_eq!(
        waits,
        [Duration::from_secs(15), Duration::from_millis(14_500)]
    );

    for (budget, seconds) in [(budget, 1), (SyncRetryBudget::new(), 900)] {
        let mut attempts = 0;
        let err = budget
            .retry::<()>(
                "another ref",
                || {
                    attempts += 1;
                    Err(status_with_headers(
                        429,
                        &format!("Retry-After: {seconds}\r\n"),
                    ))
                },
                now,
                |_| panic!("server wait exceeds retry budget"),
            )
            .unwrap_err();
        assert_eq!(attempts, 1);
        assert!(err.format(Lang::En).contains("rate limit exceeded"));
    }
}

#[test]
fn retries_503_with_a_routine_rate_limit_reset() {
    let mut attempts = 0;
    let mut waits = Vec::new();
    let result = SyncRetryBudget::new().retry(
        "blob",
        || {
            attempts += 1;
            if attempts == 3 {
                Ok("recovered")
            } else {
                Err(status_with_headers(
                    503,
                    "X-RateLimit-Remaining: 4990\r\nX-RateLimit-Reset: 3600\r\n",
                ))
            }
        },
        || UNIX_EPOCH,
        |delay| waits.push(delay.as_millis()),
    );
    assert_eq!(result.unwrap(), "recovered");
    assert_eq!(attempts, 3);
    assert_eq!(waits.len(), 2);
    assert!((300..450).contains(&waits[0]));
    assert!((900..1050).contains(&waits[1]));
}

#[test]
fn retries_transient_requests_and_body_reads_and_fails_fast_on_permanent_errors() {
    struct BrokenBody;
    impl Read for BrokenBody {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }

    let transient_body = serde_json::from_reader::<_, GhRefResp>(BrokenBody)
        .err()
        .unwrap();
    for errors in [
        vec![
            status_error(503, "Unavailable"),
            GitHubRequestError::ResponseJson(transient_body),
        ],
        vec![GitHubRequestError::from(ureq::Error::from(
            io::Error::from(io::ErrorKind::TimedOut),
        ))],
    ] {
        let expected_retries = errors.len();
        let mut errors = errors.into_iter();
        let mut waits = Vec::new();
        let result = SyncRetryBudget::new().retry(
            "blob",
            || errors.next().map_or(Ok("success"), Err),
            || UNIX_EPOCH,
            |delay| waits.push(delay.as_millis()),
        );
        assert_eq!(result.unwrap(), "success");
        assert_eq!(waits.len(), expected_retries);
        for (&wait, start) in waits.iter().zip([300..450, 900..1050]) {
            assert!(start.contains(&wait));
        }
    }

    let schema = serde_json::from_str::<GhRefResp>("{}").err().unwrap();
    let mut errors = vec![GitHubRequestError::ResponseJson(schema)];
    errors.extend([400, 401, 403, 404, 409, 422].map(|code| status_error(code, "Denied")));
    for err in errors {
        let mut err = Some(err);
        let result = SyncRetryBudget::new().retry::<()>(
            "ref",
            || {
                Err(err
                    .take()
                    .expect("permanent error must stop after one call"))
            },
            || UNIX_EPOCH,
            |_| panic!("permanent errors must not wait"),
        );
        assert!(result.is_err());
    }
}

#[test]
fn distinguishes_branch_race_422_from_protection_or_validation() {
    for body in [
        "Update is NOT A FAST FORWARD",
        "non-fast-forward update",
        "Reference already exists",
        "Reference cannot be updated",
    ] {
        assert!(is_branch_moved_422(body));
    }
    for body in [
        "Protected branch update failed",
        "Validation Failed",
        "Required status check is missing",
    ] {
        assert!(!is_branch_moved_422(body));
    }

    let body = r#"{"message":"Protected branch update failed"}"#;
    let resolve = |head: &str| {
        resolve_ref_update_with_retry(
            "old",
            "new",
            |_| Err(status_error(422, body)),
            || Ok(head.into()),
            |_, _| panic!("422 must not retry PATCH"),
        )
    };
    assert_eq!(resolve("other").unwrap(), RefUpdateOutcome::BranchMoved);
    assert_eq!(
        resolve("old").unwrap_err().format(Lang::En),
        "GitHub HTTP 422: Protected branch update failed"
    );
    assert_eq!(
        resolve_ref_update_with_retry(
            "old",
            "new",
            |_| Err(status_error(422, "Update is not a fast forward")),
            || panic!("clear branch movement must skip verification"),
            |_, _| false,
        )
        .unwrap(),
        RefUpdateOutcome::BranchMoved
    );
}

#[test]
fn verifies_ambiguous_patch_and_retries_only_the_same_commit() {
    for (remote_head, expected, patch_calls) in [
        ("new", RefUpdateOutcome::Committed, 1),
        ("old", RefUpdateOutcome::Committed, 2),
        ("other", RefUpdateOutcome::BranchMoved, 1),
    ] {
        let mut patched = Vec::new();
        let mut checked = 0;
        let mut waits = Vec::new();
        let result = resolve_ref_update_with_retry(
            "old",
            "new",
            |sha| {
                patched.push(sha.to_owned());
                if patched.len() == 1 {
                    if remote_head == "new" {
                        Err(
                            ureq::Error::from(io::Error::from(io::ErrorKind::ConnectionReset))
                                .into(),
                        )
                    } else {
                        Err(status_error(504, "Gateway timeout"))
                    }
                } else {
                    Ok(())
                }
            },
            || {
                checked += 1;
                Ok(remote_head.into())
            },
            |_, attempt| {
                waits.push(attempt);
                true
            },
        );
        assert_eq!(result.unwrap(), expected);
        assert_eq!(patched, vec!["new"; patch_calls]);
        assert_eq!(checked, 1);
        assert_eq!(waits, vec![0; patch_calls - 1]);
    }
}

#[test]
fn verifies_final_ambiguous_patch_and_stops_if_head_is_unchanged() {
    let mut patches = 0;
    let mut checks = 0;
    let result = resolve_ref_update_with_retry(
        "old",
        "new",
        |_| {
            patches += 1;
            Err(status_error(502, "Bad Gateway"))
        },
        || {
            checks += 1;
            Ok("old".into())
        },
        |_, _| true,
    );
    assert_eq!(patches, MAX_HTTP_ATTEMPTS);
    assert_eq!(checks, patches);
    assert_eq!(result.unwrap_err().status(), Some(502));
}

#[test]
fn rescanning_reads_edits_made_between_attempts() {
    let dir = std::env::temp_dir().join(format!("krono_sync_rescan_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("note.md");
    fs::write(&path, "first\r\n").unwrap();
    let first = collect_local_hashes_from(&list_vault_files_strict(&dir).unwrap()).unwrap();
    fs::write(path, "edited\r\n").unwrap();
    let second = collect_local_hashes_from(&list_vault_files_strict(&dir).unwrap()).unwrap();
    assert_eq!(first["note.md"], git_blob_sha1(b"first\n"));
    assert_eq!(second["note.md"], git_blob_sha1(b"edited\n"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn decodes_github_blobs_with_wrapping_empty_payloads_and_raw_utf8() {
    assert_eq!(
        decode_github_blob_content(" aGV\nsbG\r\n8= ".into(), "base64", "sha").unwrap(),
        b"hello"
    );
    assert!(decode_github_blob_content("".into(), "base64", "sha")
        .unwrap()
        .is_empty());
    assert_eq!(
        decode_github_blob_content("é\n".into(), "utf-8", "sha").unwrap(),
        "é\n".as_bytes()
    );
    assert!(decode_github_blob_content("!!".into(), "base64", "sha")
        .unwrap_err()
        .contains("base64 decode blob sha"));
}

#[test]
fn byte_budget_serializes_large_transfers_and_accepts_one_oversized_blob() {
    let mib = 1024 * 1024;
    let gate = ByteBudgetGate::default();
    let cancelled = AtomicBool::new(false);
    let first = gate.acquire(10 * mib, &cancelled).unwrap();
    let peak = std::thread::scope(|scope| {
        let gate = &gate;
        let cancelled = &cancelled;
        let second = scope.spawn(|| {
            let permit = gate.acquire(10 * mib, cancelled).unwrap();
            let in_flight = *gate.in_flight.lock().unwrap();
            drop(permit);
            in_flight
        });
        let first_peak = *gate.in_flight.lock().unwrap();
        drop(first);
        first_peak.max(second.join().unwrap())
    });
    assert_eq!(peak, 10 * mib);
    let oversized = gate.acquire(24 * mib, &cancelled).unwrap();
    assert_eq!(*gate.in_flight.lock().unwrap(), 24 * mib);
    drop(oversized);
    assert_eq!(*gate.in_flight.lock().unwrap(), 0);
}

#[test]
fn parallel_blob_transfer_cancels_waiters_after_a_fatal_error() {
    let transfers = std::sync::atomic::AtomicUsize::new(0);
    let result = transfer_blobs_parallel::<_, ()>(
        &[1, 2, 3, 4, 5, 6],
        |_| MAX_IN_FLIGHT_BLOB_BYTES,
        |_| {
            transfers.fetch_add(1, Ordering::Relaxed);
            Err("fatal transfer error".into())
        },
    );
    assert_eq!(result.unwrap_err(), "fatal transfer error");
    assert_eq!(transfers.load(Ordering::Relaxed), 1);
}

#[test]
fn canonical_checkpoint_reconciles_with_repo_name_and_github_url() {
    let dir = std::env::temp_dir().join(format!("krono_sync_canonical_cp_{}", std::process::id()));
    let repo = "owner/repo";
    let url = " https://github.com/owner/repo.git ";
    assert_eq!(canonical_sync_target_repo(url), repo);
    assert_eq!(canonical_sync_target_repo(" invalid "), "invalid");
    let mut index = crate::storage::index::VaultIndex::open_in_memory();
    let mut base = HashMap::from([("note.md".into(), "sha".into())]);
    for (written, requested) in [(repo, repo), (repo, url), (url, repo)] {
        apply_pending_disk_ops_with_checkpoint(
            &dir,
            written,
            "main",
            Vec::new(),
            &mut base,
            &HashMap::new(),
            "20261203-1200",
            &mut HashSet::new(),
            &mut Vec::new(),
            true,
        )
        .unwrap();
        assert!(
            matches!(load_stored_sync_checkpoint(&dir), Ok(Some(StoredSyncCheckpoint::Scoped(stored))) if stored.repo == repo)
        );
        assert_eq!(
            reconcile_sync_checkpoint_for_target(&dir, &mut index, requested, "main")
                .unwrap()
                .base_hashes,
            base
        );
        assert!(load_sync_checkpoint(&dir).is_none());
    }
    for (stored, requested) in [(url, repo), (repo, url)] {
        index
            .save_sync_state_for_target(stored, "main", &base)
            .unwrap();
        assert_eq!(
            reconcile_sync_checkpoint_for_target(&dir, &mut index, requested, "main")
                .unwrap()
                .base_hashes,
            base
        );
        assert!(
            reconcile_sync_checkpoint_for_target(&dir, &mut index, "other/repo", "main")
                .unwrap()
                .base_hashes
                .is_empty()
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn checkpoint_survives_failed_commit_and_recovers_locally() {
    let dir = std::env::temp_dir().join(format!("krono_sync_cp_retry_{}", std::process::id()));
    let mut index = crate::storage::index::VaultIndex::open_in_memory();
    let base = HashMap::from([("note.md".into(), "base".into())]);
    write_sync_checkpoint_with_meta(&dir, "owner/repo", "main", &base, Some("head"), Some(23))
        .unwrap();
    index
        .exec_test_sql(
            "CREATE TRIGGER reject_sync_commit BEFORE INSERT ON meta
                 WHEN NEW.key = 'last_sync_commit'
                 BEGIN SELECT RAISE(ABORT, 'rejected sync commit'); END;",
        )
        .unwrap();
    assert!(reconcile_sync_checkpoint_for_target(&dir, &mut index, "owner/repo", "main").is_err());
    assert!(sync_checkpoint_path(&dir).is_file());
    assert!(index.load_sync_state().unwrap().is_empty());
    assert_eq!(index.get_meta("last_sync_time").unwrap(), None);

    index
        .exec_test_sql("DROP TRIGGER reject_sync_commit")
        .unwrap();
    let recovered =
        try_reconcile_pending_checkpoint_for_target(&dir, &mut index, "owner/repo", "main")
            .unwrap();
    assert_eq!(
        recovered,
        CheckpointReconcileOutcome::Applied {
            base_hashes: base.clone(),
            head_sha: Some("head".into()),
            synced_at: Some(23)
        }
    );
    assert_eq!(
        index
            .load_sync_state_for_target("owner/repo", "main")
            .unwrap(),
        base
    );
    assert_eq!(
        index.get_meta("last_sync_time").unwrap().as_deref(),
        Some("23")
    );
    assert_eq!(
        index.get_meta("last_sync_commit").unwrap().as_deref(),
        Some("head")
    );
    assert!(!sync_checkpoint_path(&dir).exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn clearing_one_checkpoint_preserves_other_targets() {
    let dir = std::env::temp_dir().join(format!("krono_sync_cp_multi_{}", std::process::id()));
    let mut index = crate::storage::index::VaultIndex::open_in_memory();
    let a = HashMap::from([("note.md".into(), "a-base".into())]);
    let b = HashMap::from([("note.md".into(), "b-base".into())]);
    let a_url = " https://github.com/owner/repo.git ";
    let b_url = "https://github.com/owner/other";
    write_sync_checkpoint_with_meta(&dir, a_url, " main ", &a, Some("a-head"), Some(23)).unwrap();
    let path = sync_checkpoint_path(&dir);
    let original = fs::read(&path).unwrap();
    clear_sync_checkpoint_for_target(&dir, b_url, "main").unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);

    write_sync_checkpoint_with_meta(&dir, b_url, "main", &b, Some("b-head"), Some(24)).unwrap();
    write_sync_checkpoint_with_meta(
        &dir,
        "owner/repo",
        "main",
        &a,
        Some("updated-a-head"),
        Some(25),
    )
    .unwrap();
    assert!(
        matches!(load_stored_sync_checkpoint(&dir).unwrap(), Some(StoredSyncCheckpoint::Multi { targets }) if targets.len() == 2)
    );
    index
        .save_sync_commit_metadata_for_target(b_url, "main", &b, Some(24), Some("b-head"))
        .unwrap();
    clear_sync_checkpoint_for_target(&dir, "owner/other", " main ").unwrap();
    let remaining = fs::read(&path).unwrap();
    assert_eq!(
        try_reconcile_pending_checkpoint_for_target(&dir, &mut index, b_url, "main").unwrap(),
        CheckpointReconcileOutcome::TargetMismatch
    );
    assert_eq!(fs::read(&path).unwrap(), remaining);
    assert_eq!(index.load_sync_state_for_target(b_url, "main").unwrap(), b);
    assert_eq!(
        try_reconcile_pending_checkpoint_for_target(&dir, &mut index, a_url, " main ").unwrap(),
        CheckpointReconcileOutcome::Applied {
            base_hashes: a.clone(),
            head_sha: Some("updated-a-head".into()),
            synced_at: Some(25),
        }
    );
    assert_eq!(
        index
            .load_sync_state_for_target("owner/repo", "main")
            .unwrap(),
        a
    );
    assert_eq!(
        index.get_meta("last_sync_commit").unwrap().as_deref(),
        Some("updated-a-head")
    );
    assert_eq!(
        index.get_meta("last_sync_time").unwrap().as_deref(),
        Some("25")
    );
    assert_eq!(
        try_reconcile_pending_checkpoint_for_target(&dir, &mut index, a_url, "main").unwrap(),
        CheckpointReconcileOutcome::Missing
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn checkpoints_without_metadata_remain_compatible() {
    let dir = std::env::temp_dir().join(format!("krono_sync_cp_legacy_{}", std::process::id()));
    let mut index = crate::storage::index::VaultIndex::open_in_memory();
    let path = sync_checkpoint_path(&dir);
    let base = HashMap::from([("note.md".into(), "base".into())]);
    for checkpoint in [
        br#"{"note.md":"base"}"#.as_slice(),
        br#"{"repo":"owner/repo","branch":"main","base_hashes":{"note.md":"base"}}"#.as_slice(),
    ] {
        index
            .save_sync_state_for_target("owner/repo", "main", &HashMap::new())
            .unwrap();
        crate::config::write_file_atomic(&path, checkpoint).unwrap();
        clear_sync_checkpoint_for_target(&dir, "other/repo", "main").unwrap();
        assert_eq!(fs::read(&path).unwrap(), checkpoint);
        assert_eq!(
            try_reconcile_pending_checkpoint_for_target(&dir, &mut index, "other/repo", "main")
                .unwrap(),
            CheckpointReconcileOutcome::TargetMismatch
        );
        assert!(path.is_file());
        assert_eq!(
            try_reconcile_pending_checkpoint_for_target(&dir, &mut index, "owner/repo", "main")
                .unwrap(),
            CheckpointReconcileOutcome::Applied {
                base_hashes: base.clone(),
                head_sha: None,
                synced_at: None
            }
        );
        assert_eq!(index.load_sync_state().unwrap(), base);
        assert!(!path.exists());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn corrupt_checkpoint_blocks_reconciliation() {
    let dir = std::env::temp_dir().join(format!("krono_sync_cp_corrupt_{}", std::process::id()));
    let mut index = crate::storage::index::VaultIndex::open_in_memory();
    let base = HashMap::from([("note.md".into(), "old".into())]);
    index
        .save_sync_state_for_target("owner/repo", "main", &base)
        .unwrap();
    let path = sync_checkpoint_path(&dir);
    crate::config::write_file_atomic(&path, b"{invalid").unwrap();
    assert!(reconcile_sync_checkpoint_for_target(&dir, &mut index, "owner/repo", "main").is_err());
    assert!(
        try_reconcile_pending_checkpoint_for_target(&dir, &mut index, "owner/repo", "main")
            .is_err()
    );
    assert_eq!(fs::read(path).unwrap(), b"{invalid");
    assert_eq!(index.load_sync_state().unwrap(), base);
    fs::remove_dir_all(dir).unwrap();
}

fn staged(dir: &Path, name: &str, bytes: &[u8]) -> StagedBlob {
    let path = dir.join("staging").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    StagedBlob {
        path,
        is_binary: false,
    }
}

#[test]
fn redirects_case_colliding_pulls() {
    let surviving = vec!["docs/Note.md".to_string()];
    let ops = vec![
        SyncOp::Pull {
            path: "docs/note.md".to_string(),
            remote_sha: "abc".to_string(),
        },
        SyncOp::Pull {
            path: "docs/other.md".to_string(),
            remote_sha: "def".to_string(),
        },
    ];
    let dir = std::env::temp_dir().join(format!("krono_sync_case_cp_{}", std::process::id()));
    let ts = "20261119-2300";
    let existing = conflict_path("docs/note.md", ts);
    write_note_bytes_atomic(&dir, &existing, b"existing conflict").unwrap();
    let mut reserved = HashSet::from([conflict_path_key(&conflict_path(
        "docs/note.md",
        &format!("{ts}-2"),
    ))]);
    let redirects =
        compute_case_collision_redirects(&dir, &surviving, &ops, ts, &mut reserved).unwrap();
    let redirect = &redirects["docs/note.md"];
    assert_eq!(redirect, &conflict_path("docs/note.md", &format!("{ts}-3")));
    assert!(reserved.contains(&conflict_path_key(redirect)));
    assert!(!redirects.contains_key("docs/other.md"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sync_checkpoint_recovers_after_partial_step7_without_conflicts() {
    let dir = std::env::temp_dir().join(format!("krono_sync_cp_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let pushed_bytes = b"# Pushed locally\n".to_vec();
    let pushed_sha = git_blob_sha1(&pushed_bytes);
    let mut committed_base = HashMap::new();
    committed_base.insert("pushed.md".to_string(), pushed_sha.clone());

    let pulled_bytes = b"# Pulled from remote\n".to_vec();
    let pulled_sha = git_blob_sha1(&pulled_bytes);
    let pending = vec![
        PendingDiskOp::Write {
            rel_path: "ok_pulled.md".to_string(),
            blob: staged(&dir, "pulled.md", &pulled_bytes),
            committed_sha: Some(pulled_sha.clone()),
            check_local_race: false,
        },
        PendingDiskOp::Write {
            rel_path: "../bad_path.md".to_string(),
            blob: staged(&dir, "bad_path.md", b"boom"),
            committed_sha: Some("deadbeef".to_string()),
            check_local_race: false,
        },
    ];

    let snapshot_local_hashes = HashMap::new();
    let mut conflicts = Vec::new();
    let err = apply_pending_disk_ops_with_checkpoint(
        &dir,
        "",
        "",
        pending,
        &mut committed_base,
        &snapshot_local_hashes,
        "20261203-1200",
        &mut HashSet::new(),
        &mut conflicts,
        true,
    )
    .unwrap_err();
    assert!(!err.is_empty());

    let recovered = load_sync_checkpoint(&dir).expect("checkpoint must exist after partial step 7");
    assert_eq!(recovered.get("pushed.md"), Some(&pushed_sha));
    assert_eq!(recovered.get("ok_pulled.md"), Some(&pulled_sha));

    let mut local = HashMap::new();
    local.insert("pushed.md".to_string(), pushed_sha.clone());
    local.insert("ok_pulled.md".to_string(), pulled_sha.clone());

    let mut remote = local.clone();
    let missing_remote_sha = git_blob_sha1(b"# Remaining remote\n");
    remote.insert("remaining.md".to_string(), missing_remote_sha.clone());

    let next_plan = plan_sync(&recovered, &local, &remote);
    assert_eq!(next_plan.unchanged.get("pushed.md"), Some(&pushed_sha));
    assert!(next_plan
        .ops
        .iter()
        .all(|op| !matches!(op, SyncOp::Conflict { .. })));
    assert!(next_plan.ops.iter().any(|op| matches!(
            op,
            SyncOp::Pull { path, remote_sha } if path == "remaining.md" && remote_sha == &missing_remote_sha
        )));

    clear_sync_checkpoint_for_target(&dir, "", "").unwrap();
    assert!(load_sync_checkpoint(&dir).is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn conflict_backup_and_concurrent_edit_keep_distinct_bytes_and_baseline() {
    let dir = std::env::temp_dir().join(format!("krono_sync_conflict_race_{}", std::process::id()));
    let path = "note.md";
    let ts = "20261203-1200";
    let local = b"local snapshot\n";
    let remote = b"remote edit\n";
    let latest = b"latest local edit\n";
    let local_sha = git_blob_sha1(local);
    let remote_sha = git_blob_sha1(remote);
    let previous = HashMap::from([(path.to_owned(), git_blob_sha1(b"original\n"))]);
    let snapshot = HashMap::from([(path.to_owned(), local_sha.clone())]);
    let plan = plan_sync(
        &previous,
        &snapshot,
        &HashMap::from([(path.to_owned(), remote_sha.clone())]),
    );
    let [SyncOp::Conflict { path, remote_sha }] = plan.ops.as_slice() else {
        panic!("expected one conflict");
    };
    write_note_bytes_atomic(&dir, path, local).unwrap();
    let existing = conflict_path(path, ts);
    write_note_bytes_atomic(&dir, &existing, b"existing backup").unwrap();
    let staging = SyncStaging::create(&dir).unwrap();
    let mut reserved = HashSet::new();
    let (push, backup_write) =
        stage_conflict_backup(&dir, &staging, path, ts, &mut reserved).unwrap();
    let backup = push.rel_path;
    let PushPayload::Staged(upload) = push.payload else {
        panic!("expected staged backup");
    };
    assert_eq!(upload.read().unwrap(), local);
    write_note_bytes_atomic(&dir, path, latest).unwrap();
    let pending = vec![
        backup_write,
        PendingDiskOp::Write {
            rel_path: path.clone(),
            blob: staged(&dir, "remote.md", remote),
            committed_sha: Some(remote_sha.clone()),
            check_local_race: true,
        },
    ];
    let mut committed_base = previous.clone();
    let mut conflicts = vec![backup.clone()];
    apply_pending_disk_ops_with_checkpoint(
        &dir,
        "owner/repo",
        "main",
        pending,
        &mut committed_base,
        &snapshot,
        ts,
        &mut reserved,
        &mut conflicts,
        true,
    )
    .unwrap();
    let [_, copy] = conflicts.as_slice() else {
        panic!("expected the backup and late-edit conflict copy");
    };
    assert_eq!(backup, conflict_path(path, &format!("{ts}-2")));
    assert_eq!(copy, &conflict_path(path, &format!("{ts}-3")));
    assert_eq!(fs::read(dir.join(&existing)).unwrap(), b"existing backup");
    assert_eq!(fs::read(dir.join(&backup)).unwrap(), local);
    assert_eq!(fs::read(dir.join(copy)).unwrap(), remote);
    assert_eq!(fs::read(dir.join(path)).unwrap(), latest);
    assert_eq!(committed_base.get(&backup), Some(&local_sha));
    assert_eq!(committed_base.get(path), previous.get(path));
    assert!(!committed_base.contains_key(copy));
    assert_eq!(load_sync_checkpoint(&dir), Some(committed_base));
    drop(staging);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn user_edits_during_sync_preserve_local_and_save_conflict_copy() {
    let dir = std::env::temp_dir().join(format!("krono_sync_race_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let base_note = b"base\n";
    let base_del = b"to delete\n";
    write_note_bytes_atomic(&dir, "note.md", base_note).unwrap();
    write_note_bytes_atomic(&dir, "del.md", base_del).unwrap();

    let mut snapshot_hashes = HashMap::new();
    snapshot_hashes.insert("note.md".to_string(), git_blob_sha1(base_note));
    snapshot_hashes.insert("del.md".to_string(), git_blob_sha1(base_del));

    // User edits both files while sync is in flight
    write_note_bytes_atomic(&dir, "note.md", b"local edit during sync\n").unwrap();
    write_note_bytes_atomic(&dir, "del.md", b"kept edit\n").unwrap();

    let remote_bytes = b"remote\n".to_vec();
    let remote_sha = git_blob_sha1(&remote_bytes);
    let mut committed_base = snapshot_hashes.clone();
    let mut conflicts = Vec::new();
    let pending = vec![
        PendingDiskOp::Write {
            rel_path: "note.md".to_string(),
            blob: staged(&dir, "remote.md", &remote_bytes),
            committed_sha: Some(remote_sha.clone()),
            check_local_race: true,
        },
        PendingDiskOp::SoftDelete {
            rel_path: "del.md".to_string(),
        },
    ];

    apply_pending_disk_ops_with_checkpoint(
        &dir,
        "",
        "",
        pending,
        &mut committed_base,
        &snapshot_hashes,
        "20261203-1200",
        &mut HashSet::new(),
        &mut conflicts,
        false,
    )
    .unwrap();

    assert_eq!(
        fs::read(dir.join("note.md")).unwrap(),
        b"local edit during sync\n"
    );
    assert_eq!(
        fs::read(dir.join("note.conflict-20261203-1200.md")).unwrap(),
        b"remote\n"
    );
    assert_eq!(fs::read(dir.join("del.md")).unwrap(), b"kept edit\n");
    assert!(conflicts.contains(&"note.conflict-20261203-1200.md".to_string()));
    assert!(conflicts.contains(&"del.md".to_string()));
    assert_ne!(committed_base.get("note.md"), Some(&remote_sha));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn push_rejects_file_changed_after_scan() {
    let dir = std::env::temp_dir().join(format!("krono_sync_toctou_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    write_note_bytes_atomic(&dir, "note.md", b"original\r\n").unwrap();
    let scanned_sha = git_blob_sha1(&normalize_lf_bytes(b"original\r\n"));

    // User edits the file after the scan but before the blob upload.
    write_note_bytes_atomic(&dir, "note.md", b"edited\n").unwrap();

    let err = read_local_blob_for_push(&dir, "note.md", false, &scanned_sha, Lang::En).unwrap_err();
    assert!(err.contains("changed on disk during sync"), "{err}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn push_reads_and_normalizes_matching_file() {
    let dir = std::env::temp_dir().join(format!("krono_sync_push_ok_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    write_note_bytes_atomic(&dir, "note.md", b"a\r\nb\r").unwrap();
    let sha = git_blob_sha1(b"a\nb\n");
    let bytes = read_local_blob_for_push(&dir, "note.md", false, &sha, Lang::Ru).unwrap();
    assert_eq!(bytes, b"a\nb\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn staging_is_removed_on_drop_and_on_error() {
    let dir = std::env::temp_dir().join(format!("krono_sync_staging_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let staging = SyncStaging::create(&dir).unwrap();
    let staged_path = staging.blob_path("deadbeef");
    fs::write(&staged_path, b"x").unwrap();
    assert!(staged_path.exists());
    drop(staging);
    assert!(!staged_path.exists());

    let result: Result<(), String> = (|| {
        let staging = SyncStaging::create(&dir)?;
        fs::write(staging.blob_path("cafebabe"), b"y").map_err(|e| e.to_string())?;
        Err("simulated download failure".to_string())
    })();
    assert!(result.is_err());
    let root = dir.join(".krono").join("sync_staging");
    let leftovers = fs::read_dir(&root).unwrap().flatten().count();
    assert_eq!(leftovers, 0, "staging dirs must be removed on error");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn staging_cleans_orphaned_directories() {
    let dir = std::env::temp_dir().join(format!("krono_sync_orphan_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let root = dir.join(".krono").join("sync_staging");
    let orphan = root.join(format!("{}_orphan", std::process::id()));
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("x.blob"), b"x").unwrap();

    let staging = SyncStaging::create(&dir).unwrap();
    assert!(!orphan.exists(), "orphaned staging dirs must be cleaned");
    assert!(staging.dir.exists());
    drop(staging);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collects_nested_tree_entries_and_skips_hidden_dirs() {
    let entries = vec![
        GhTreeEntry {
            path: "note.md".into(),
            entry_type: "blob".into(),
            sha: "sha1".into(),
            size: Some(42),
        },
        GhTreeEntry {
            path: ".git".into(),
            entry_type: "tree".into(),
            sha: "t_git".into(),
            size: None,
        },
        GhTreeEntry {
            path: "projects".into(),
            entry_type: "tree".into(),
            sha: "t_proj".into(),
            size: None,
        },
        GhTreeEntry {
            path: "ignored.exe".into(),
            entry_type: "blob".into(),
            sha: "sha_exe".into(),
            size: Some(100),
        },
    ];
    let mut blobs = RemoteTree::default();
    let mut subtrees = Vec::new();
    collect_tree_entries("work", entries, &mut blobs, &mut subtrees);

    assert_eq!(
        blobs.hashes.get("work/note.md").map(String::as_str),
        Some("sha1")
    );
    assert_eq!(blobs.hashes.len(), 1);
    assert_eq!(blobs.sizes, HashMap::from([("sha1".into(), 42)]));
    assert_eq!(subtrees, vec![("work/projects".into(), "t_proj".into())]);
}

#[test]
fn pull_rename_stages_before_soft_delete_even_when_delete_runs_first() {
    let dir = std::env::temp_dir().join(format!(
        "krono_sync_pull_rename_test_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let content = b"hello\nrename\n";
    fs::write(dir.join("a.md"), content).unwrap();
    let sha = git_blob_sha1(content);

    let base = HashMap::from([("a.md".to_string(), sha.clone())]);
    let local = HashMap::from([("a.md".to_string(), sha.clone())]);
    let remote = HashMap::from([("b.md".to_string(), sha.clone())]);

    let plan = plan_sync(&base, &local, &remote);
    let opt = optimize_plan_transfers(&plan, &local, &remote);
    assert_eq!(
        opt.local_copy_pulls.get("b.md").map(String::as_str),
        Some("a.md")
    );

    // Stage BEFORE pending_disk runs (mirrors sync_with_github step 5 -> step 7).
    let staging = SyncStaging::create(&dir).unwrap();
    let src = opt.local_copy_pulls.get("b.md").unwrap();
    let (staged_blob, actual_sha) = stage_local_file(&dir, &staging, src).unwrap();
    assert_eq!(actual_sha, sha);

    // Execute in BTreeSet plan.ops order: DeleteLocal("a.md") runs BEFORE Pull("b.md").
    let mut committed_base = plan.unchanged.clone();
    let mut pending_disk = Vec::new();
    for op in &plan.ops {
        match op {
            SyncOp::DeleteLocal(p) => {
                committed_base.insert(p.clone(), sha.clone());
                pending_disk.push(PendingDiskOp::SoftDelete {
                    rel_path: p.clone(),
                });
            }
            SyncOp::Pull { path, .. } => {
                pending_disk.push(PendingDiskOp::Write {
                    rel_path: path.clone(),
                    blob: staged_blob.clone(),
                    committed_sha: Some(sha.clone()),
                    check_local_race: true,
                });
            }
            _ => {}
        }
    }

    let mut conflicts = Vec::new();
    apply_pending_disk_ops_with_checkpoint(
        &dir,
        "",
        "",
        pending_disk,
        &mut committed_base,
        &local,
        "20261206-000000",
        &mut HashSet::new(),
        &mut conflicts,
        false,
    )
    .unwrap();

    assert!(!dir.join("a.md").exists(), "a.md should be moved to .trash");
    assert_eq!(
        fs::read_to_string(dir.join("b.md")).unwrap(),
        "hello\nrename\n"
    );
    assert_eq!(
        committed_base.get("b.md").map(String::as_str),
        Some(sha.as_str())
    );
    assert!(!committed_base.contains_key("a.md"));
    assert!(conflicts.is_empty());

    drop(staging);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn collect_local_hashes_returns_err_on_unreadable_file() {
    let missing = crate::storage::vault::DiskFileInfo {
        rel_path: "a.md".to_string(),
        full_path: PathBuf::from("nonexistent_dir_krono_test_12345/a.md"),
        modified: 0,
        size: 0,
        kind: VaultFileKind::Markdown,
    };
    assert!(
        collect_local_hashes_from(&[missing]).is_err(),
        "unreadable local file must fail instead of producing DeleteRemote"
    );
}

#[test]
fn sync_staging_preserves_recent_sibling_pid_dir() {
    let dir = std::env::temp_dir().join(format!("krono_staging_iso_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let sibling = dir.join(".krono/sync_staging/99999999_12345");
    fs::create_dir_all(&sibling).unwrap();

    let staging = SyncStaging::create(&dir).unwrap();
    assert!(sibling.exists(), "sibling PID staging dir was deleted");
    drop(staging);
    let _ = fs::remove_dir_all(&dir);
}
