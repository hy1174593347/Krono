use crate::i18n::Lang;
use crate::storage::vault::{
    delete_note, full_vault_path, list_vault_files_strict, read_disk_file_state,
    vault_blob_is_binary, write_note_bytes_atomic, DiskFileState,
};
use crate::sync::git_host::{parse_git_host, GitHost, GitHostKind};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use krono_core::{
    hash::{git_blob_sha1, normalize_lf_bytes},
    path::{conflict_path, encode_url_path, is_syncable, validate_vault_path, VaultFileKind},
    sync_plan::{optimize_plan_transfers, plan_sync, SyncOp, SyncPlan, TransferOptimization},
};
use serde::{de::Error as _, Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    error::Error as _,
    fs,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const BLOB_CONCURRENCY: usize = 4;
const MAX_IN_FLIGHT_BLOB_BYTES: u64 = 16 * 1024 * 1024;
const UNKNOWN_BLOB_BYTES: u64 = 64 * 1024;
const MAX_HTTP_ATTEMPTS: usize = 3;
const SINGLE_WAIT_CAP: Duration = Duration::from_secs(15);
const TOTAL_RETRY_SLEEP: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct RepoInfo {
    pub full_name: String,
    pub private: bool,
    pub default_branch: String,
}

#[derive(Clone, Debug)]
pub struct SyncSummary {
    pub new_base_hashes: HashMap<String, String>,
    pub pushed: usize,
    pub pulled: usize,
    pub deleted_local: usize,
    pub deleted_remote: usize,
    pub conflicts: Vec<String>,
    pub head_sha: String,
    /// Files modified on BOTH sides since the last sync for which the user has
    /// not chosen a side yet. The engine defers them untouched; the UI must
    /// ask the user (keep local / keep remote / keep both) and re-run the
    /// sync with [`ConflictSide`] resolutions.
    pub pending_conflicts: Vec<String>,
}

/// User decision for a modify/modify conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictSide {
    /// Keep the local version and push it, overwriting the remote one.
    Local,
    /// Keep the remote version and overwrite the local file with it.
    Remote,
    /// Keep both: the remote version takes the path, the local version is
    /// saved as a `*.conflict-<timestamp>` copy and pushed alongside.
    Both,
}

#[derive(Deserialize)]
struct GhRepoResp {
    full_name: String,
    private: bool,
    default_branch: String,
    permissions: Option<GhPermissions>,
}

#[derive(Deserialize)]
struct GhPermissions {
    push: bool,
}

#[derive(Deserialize)]
struct GhRefResp {
    object: GhObject,
}

#[derive(Deserialize)]
struct GhObject {
    sha: String,
}

/// Commit detail from the git-database API. GitHub answers with `tree` at the
/// top level; Gitea nests the same fields under `commit`, so both shapes are
/// accepted.
#[derive(Deserialize)]
struct GhCommitResp {
    #[serde(default)]
    tree: Option<GhObject>,
    #[serde(default)]
    commit: Option<GhCommitNested>,
}

#[derive(Deserialize)]
struct GhCommitNested {
    #[serde(default)]
    tree: Option<GhObject>,
}

impl GhCommitResp {
    fn tree_sha(&self) -> Option<&str> {
        self.tree
            .as_ref()
            .or(self.commit.as_ref().and_then(|c| c.tree.as_ref()))
            .map(|obj| obj.sha.as_str())
    }
}

#[derive(Deserialize)]
struct GhTreeResp {
    tree: Vec<GhTreeEntry>,
    #[serde(default)]
    truncated: bool,
}

#[derive(Deserialize)]
struct GhTreeEntry {
    path: String,
    #[serde(rename = "type")]
    entry_type: String,
    sha: String,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Deserialize)]
struct GhBlobResp {
    content: String,
    encoding: String,
}

#[derive(Serialize)]
struct GhCreateBlobReq {
    content: String,
    encoding: &'static str,
}

#[derive(Deserialize)]
struct GhShaResp {
    sha: String,
}

#[derive(Serialize)]
struct GhCreateTreeReq<'a> {
    base_tree: &'a str,
    tree: Vec<GhTreeUpdateEntry<'a>>,
}

#[derive(Serialize)]
struct GhTreeUpdateEntry<'a> {
    path: &'a str,
    mode: &'a str,
    #[serde(rename = "type")]
    entry_type: &'a str,
    sha: Option<&'a str>,
}

#[derive(Serialize)]
struct GhCreateCommitReq<'a> {
    message: &'a str,
    tree: &'a str,
    parents: Vec<&'a str>,
}

#[derive(Serialize)]
struct GhUpdateRefReq<'a> {
    sha: &'a str,
    force: bool,
}

#[derive(Serialize)]
struct GhPutContentsReq<'a> {
    message: &'a str,
    content: &'a str,
    branch: &'a str,
}

#[derive(Deserialize)]
struct GhPutContentsResp {
    commit: GhObject,
}

#[derive(Deserialize)]
struct GhErrBody {
    message: Option<String>,
}

enum PendingDiskOp {
    Write {
        rel_path: String,
        blob: StagedBlob,
        /// `None` means: compute the Git blob SHA of the bytes actually written.
        committed_sha: Option<String>,
        check_local_race: bool,
    },
    SoftDelete {
        rel_path: String,
    },
}

enum PushPayload {
    /// Re-read from the vault immediately before upload; a SHA mismatch aborts the sync.
    Local {
        expected_sha: String,
        is_binary: bool,
    },
    /// Immutable bytes already staged on disk (conflict backup or redirected pull).
    Staged(StagedBlob),
}

struct PushItem {
    rel_path: String,
    payload: PushPayload,
}

/// Immutable blob snapshot staged on disk inside `.krono/sync_staging/`.
#[derive(Clone, Debug)]
struct StagedBlob {
    path: PathBuf,
    is_binary: bool,
}

impl StagedBlob {
    fn read(&self) -> Result<Vec<u8>, String> {
        let raw = fs::read(&self.path)
            .map_err(|e| format!("read staged blob '{}': {e}", self.path.display()))?;
        Ok(normalize_blob(raw, self.is_binary))
    }
}

/// RAII staging directory: removed on drop whether the sync succeeded, failed or bailed out early.
struct SyncStaging {
    dir: PathBuf,
}

impl SyncStaging {
    fn create(vault_dir: &Path) -> Result<Self, String> {
        let root = vault_dir.join(".krono").join("sync_staging");
        fs::create_dir_all(&root).map_err(|e| format!("create sync staging root: {e}"))?;
        // Best-effort cleanup of directories orphaned by a crash/SIGKILL (Drop never ran),
        // without deleting active staging directories of other running processes.
        let own_prefix = format!("{}_", std::process::id());
        let stale_cutoff = SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(3600))
            .unwrap_or(UNIX_EPOCH);
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let is_own = entry
                    .file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with(&own_prefix));
                let is_stale = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .is_ok_and(|mtime| mtime < stale_cutoff);
                if is_own || is_stale {
                    let _ = fs::remove_dir_all(path);
                }
            }
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = root.join(format!("{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&dir).map_err(|e| format!("create sync staging dir: {e}"))?;
        Ok(Self { dir })
    }

    fn blob_path(&self, sha: &str) -> PathBuf {
        self.dir.join(format!("{sha}.blob"))
    }

    fn stage_bytes(&self, name: String, bytes: &[u8]) -> Result<PathBuf, String> {
        let path = self.dir.join(name);
        fs::write(&path, bytes).map_err(|e| format!("stage blob '{}': {e}", path.display()))?;
        Ok(path)
    }
}

impl Drop for SyncStaging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// LF normalizes text kinds and preserves encrypted notes and assets byte for byte.
fn normalize_blob(raw: Vec<u8>, is_binary: bool) -> Vec<u8> {
    if is_binary {
        raw
    } else {
        normalize_lf_bytes(&raw)
    }
}

fn local_changed_error(rel_path: &str, lang: Lang) -> String {
    match lang {
        Lang::Ru => format!(
            "Файл '{rel_path}' изменился на диске во время синхронизации. Синхронизация отменена, повторите её."
        ),
        Lang::En => {
            format!("'{rel_path}' changed on disk during sync. Sync was cancelled; please retry.")
        }
        Lang::Zh => {
            format!("同步过程中 '{rel_path}' 在磁盘上发生了变更。同步已取消，请重试。")
        }
    }
}

/// Reads a local file right before upload and re-checks it against the SHA captured by the scan.
fn read_local_blob_for_push(
    vault_dir: &Path,
    rel_path: &str,
    is_binary: bool,
    expected_sha: &str,
    lang: Lang,
) -> Result<Vec<u8>, String> {
    let full = crate::storage::vault::full_vault_path(vault_dir, rel_path)?;
    let raw = match fs::read(&full) {
        Ok(raw) => raw,
        Err(e) => return Err(format!("{} ({e})", local_changed_error(rel_path, lang))),
    };
    let bytes = normalize_blob(raw, is_binary);
    if git_blob_sha1(&bytes) != expected_sha {
        return Err(local_changed_error(rel_path, lang));
    }
    Ok(bytes)
}

/// Copies the current local file into staging, returning the snapshot and its Git blob SHA.
fn stage_local_file(
    vault_dir: &Path,
    staging: &SyncStaging,
    rel_path: &str,
) -> Result<(StagedBlob, String), String> {
    let is_binary = VaultFileKind::from_path(rel_path).is_some_and(vault_blob_is_binary);
    let full = crate::storage::vault::full_vault_path(vault_dir, rel_path)?;
    let raw = fs::read(&full).map_err(|e| format!("read '{rel_path}': {e}"))?;
    let bytes = normalize_blob(raw, is_binary);
    let sha = git_blob_sha1(&bytes);
    let path = staging.stage_bytes(format!("local-{sha}.blob"), &bytes)?;
    Ok((StagedBlob { path, is_binary }, sha))
}

fn stage_conflict_backup(
    vault_dir: &Path,
    staging: &SyncStaging,
    path: &str,
    conflict_ts: &str,
    reserved: &mut HashSet<String>,
) -> Result<(PushItem, PendingDiskOp), String> {
    let (blob, local_sha) = stage_local_file(vault_dir, staging, path)?;
    let backup = unique_conflict_path(vault_dir, path, conflict_ts, reserved)?;
    Ok((
        PushItem {
            rel_path: backup.clone(),
            payload: PushPayload::Staged(blob.clone()),
        },
        PendingDiskOp::Write {
            rel_path: backup,
            blob,
            committed_sha: Some(local_sha),
            check_local_race: false,
        },
    ))
}

pub(crate) fn sync_checkpoint_path(vault_dir: &Path) -> PathBuf {
    vault_dir.join(".krono").join("sync_checkpoint.json")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ScopedCheckpointEntry {
    repo: String,
    branch: String,
    base_hashes: HashMap<String, String>,
    #[serde(default)]
    head_sha: Option<String>,
    #[serde(default)]
    synced_at: Option<i64>,
}

impl ScopedCheckpointEntry {
    fn matches_target(&self, repo: &str, branch: &str) -> bool {
        canonical_sync_target_repo(&self.repo) == repo && self.branch.trim() == branch
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum StoredSyncCheckpoint {
    Multi { targets: Vec<ScopedCheckpointEntry> },
    Scoped(ScopedCheckpointEntry),
    Legacy(HashMap<String, String>),
}

static CHECKPOINT_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn canonical_sync_target_repo(repo_input: &str) -> String {
    parse_git_host(repo_input)
        .map(|host| host.canonical_repo)
        .unwrap_or_else(|| repo_input.trim().to_string())
}

fn write_sync_checkpoint_for_target(
    vault_dir: &Path,
    repo: &str,
    branch: &str,
    base: &HashMap<String, String>,
) -> Result<(), String> {
    write_sync_checkpoint_with_meta(vault_dir, repo, branch, base, None, None)
}

pub(crate) fn write_sync_checkpoint_with_meta(
    vault_dir: &Path,
    repo: &str,
    branch: &str,
    base: &HashMap<String, String>,
    head_sha: Option<&str>,
    synced_at: Option<i64>,
) -> Result<(), String> {
    let _guard = CHECKPOINT_LOCK.lock().map_err(|e| e.to_string())?;
    let mut targets = match load_stored_sync_checkpoint(vault_dir)? {
        Some(StoredSyncCheckpoint::Multi { targets }) => targets,
        Some(StoredSyncCheckpoint::Scoped(entry)) => vec![entry],
        Some(StoredSyncCheckpoint::Legacy(_)) | None => Vec::new(),
    };
    let repo = canonical_sync_target_repo(repo);
    let branch = branch.trim();
    targets.retain(|entry| !entry.matches_target(&repo, branch));
    targets.push(ScopedCheckpointEntry {
        repo,
        branch: branch.to_owned(),
        base_hashes: base.clone(),
        head_sha: head_sha.map(str::to_owned),
        synced_at,
    });
    store_checkpoint_targets(vault_dir, targets)
}

fn store_checkpoint_targets(
    vault_dir: &Path,
    mut targets: Vec<ScopedCheckpointEntry>,
) -> Result<(), String> {
    let stored = match targets.len() {
        0 => return remove_sync_checkpoint(vault_dir),
        1 => StoredSyncCheckpoint::Scoped(targets.remove(0)),
        _ => StoredSyncCheckpoint::Multi { targets },
    };
    let bytes =
        serde_json::to_vec(&stored).map_err(|e| format!("serialize sync checkpoint: {e}"))?;
    crate::config::write_file_atomic(&sync_checkpoint_path(vault_dir), &bytes)
}

fn load_stored_sync_checkpoint(vault_dir: &Path) -> Result<Option<StoredSyncCheckpoint>, String> {
    let raw = match fs::read_to_string(sync_checkpoint_path(vault_dir)) {
        Ok(raw) => raw,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("read sync checkpoint: {err}")),
    };
    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|err| format!("parse sync checkpoint: {err}"))
}

#[cfg(test)]
pub(crate) fn load_sync_checkpoint(vault_dir: &Path) -> Option<HashMap<String, String>> {
    match load_stored_sync_checkpoint(vault_dir).ok().flatten()? {
        StoredSyncCheckpoint::Multi { mut targets } => targets.pop().map(|entry| entry.base_hashes),
        StoredSyncCheckpoint::Scoped(entry) => Some(entry.base_hashes),
        StoredSyncCheckpoint::Legacy(base_hashes) => Some(base_hashes),
    }
}

fn remove_sync_checkpoint(vault_dir: &Path) -> Result<(), String> {
    match fs::remove_file(sync_checkpoint_path(vault_dir)) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("remove sync checkpoint: {err}")),
    }
}

pub(crate) fn clear_sync_checkpoint_for_target(
    vault_dir: &Path,
    repo: &str,
    branch: &str,
) -> Result<(), String> {
    let _guard = CHECKPOINT_LOCK.lock().map_err(|e| e.to_string())?;
    let targets = match load_stored_sync_checkpoint(vault_dir)? {
        Some(StoredSyncCheckpoint::Multi { targets }) => targets,
        Some(StoredSyncCheckpoint::Scoped(entry)) => vec![entry],
        Some(StoredSyncCheckpoint::Legacy(_)) | None => return Ok(()),
    };
    remove_checkpoint_target(
        vault_dir,
        targets,
        &canonical_sync_target_repo(repo),
        branch.trim(),
    )
}

fn remove_checkpoint_target(
    vault_dir: &Path,
    mut targets: Vec<ScopedCheckpointEntry>,
    repo: &str,
    branch: &str,
) -> Result<(), String> {
    let count = targets.len();
    targets.retain(|entry| !entry.matches_target(repo, branch));
    if targets.len() != count {
        store_checkpoint_targets(vault_dir, targets)?;
    }
    Ok(())
}

pub(crate) struct ReconciledSyncState {
    pub base_hashes: HashMap<String, String>,
    pub head_sha: Option<String>,
    pub synced_at: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CheckpointReconcileOutcome {
    Missing,
    TargetMismatch,
    Applied {
        base_hashes: HashMap<String, String>,
        head_sha: Option<String>,
        synced_at: Option<i64>,
    },
}

pub(crate) fn reconcile_sync_checkpoint_for_target(
    vault_dir: &Path,
    index: &mut crate::storage::index::VaultIndex,
    repo: &str,
    branch: &str,
) -> Result<ReconciledSyncState, String> {
    match reconcile_pending_checkpoint(vault_dir, index, repo, branch)? {
        CheckpointReconcileOutcome::Applied {
            base_hashes,
            head_sha,
            synced_at,
        } => Ok(ReconciledSyncState {
            base_hashes,
            head_sha,
            synced_at,
        }),
        CheckpointReconcileOutcome::Missing | CheckpointReconcileOutcome::TargetMismatch => {
            Ok(ReconciledSyncState {
                base_hashes: index.load_sync_state_for_target(repo, branch)?,
                head_sha: None,
                synced_at: None,
            })
        }
    }
}

pub(crate) fn try_reconcile_pending_checkpoint_for_target(
    vault_dir: &Path,
    index: &mut crate::storage::index::VaultIndex,
    repo: &str,
    branch: &str,
) -> Result<CheckpointReconcileOutcome, String> {
    reconcile_pending_checkpoint(vault_dir, index, repo, branch)
}

fn reconcile_pending_checkpoint(
    vault_dir: &Path,
    index: &mut crate::storage::index::VaultIndex,
    repo: &str,
    branch: &str,
) -> Result<CheckpointReconcileOutcome, String> {
    let _guard = CHECKPOINT_LOCK.lock().map_err(|e| e.to_string())?;
    let canonical_repo = canonical_sync_target_repo(repo);
    let branch = branch.trim();
    let targets = match load_stored_sync_checkpoint(vault_dir)? {
        Some(StoredSyncCheckpoint::Multi { targets }) => targets,
        Some(StoredSyncCheckpoint::Scoped(entry)) => vec![entry],
        Some(StoredSyncCheckpoint::Legacy(base_hashes)) => {
            let stored_repo = index.get_meta("sync_target_repo")?;
            let stored_branch = index.get_meta("sync_target_branch")?;
            if canonical_repo.is_empty()
                || stored_repo.is_some_and(|r| canonical_sync_target_repo(&r) != canonical_repo)
                || stored_branch.is_some_and(|b| b.trim() != branch)
                || !index.load_sync_state_for_target(repo, branch)?.is_empty()
            {
                return Ok(CheckpointReconcileOutcome::TargetMismatch);
            }
            index.save_sync_commit_metadata_for_target(repo, branch, &base_hashes, None, None)?;
            remove_sync_checkpoint(vault_dir)?;
            return Ok(CheckpointReconcileOutcome::Applied {
                base_hashes,
                head_sha: None,
                synced_at: None,
            });
        }
        None => return Ok(CheckpointReconcileOutcome::Missing),
    };
    let Some(entry) = targets
        .iter()
        .find(|entry| entry.matches_target(&canonical_repo, branch))
        .cloned()
    else {
        return Ok(CheckpointReconcileOutcome::TargetMismatch);
    };
    index.save_sync_commit_metadata_for_target(
        repo,
        branch,
        &entry.base_hashes,
        entry.synced_at,
        entry.head_sha.as_deref(),
    )?;
    remove_checkpoint_target(vault_dir, targets, &canonical_repo, branch)?;
    Ok(CheckpointReconcileOutcome::Applied {
        base_hashes: entry.base_hashes,
        head_sha: entry.head_sha,
        synced_at: entry.synced_at,
    })
}

fn conflict_path_key(path: &str) -> String {
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        path.to_lowercase()
    } else {
        path.to_owned()
    }
}

fn unique_conflict_path(
    vault_dir: &Path,
    rel_path: &str,
    conflict_ts: &str,
    reserved: &mut HashSet<String>,
) -> Result<String, String> {
    let mut candidate = conflict_path(rel_path, conflict_ts);
    let mut suffix = 2;
    loop {
        let key = conflict_path_key(&candidate);
        if !reserved.contains(&key) && !full_vault_path(vault_dir, &candidate)?.exists() {
            reserved.insert(key);
            return Ok(candidate);
        }
        candidate = conflict_path(rel_path, &format!("{conflict_ts}-{suffix}"));
        suffix += 1;
    }
}

fn current_disk_blob_sha(vault_dir: &Path, rel_path: &str) -> Result<Option<String>, String> {
    Ok(match read_disk_file_state(vault_dir, rel_path)? {
        DiskFileState::Missing => None,
        DiskFileState::Present { blob_sha, .. } => Some(blob_sha),
    })
}

#[allow(clippy::too_many_arguments)]
fn apply_pending_disk_ops_with_checkpoint(
    vault_dir: &Path,
    repo: &str,
    branch: &str,
    pending_disk: Vec<PendingDiskOp>,
    committed_base: &mut HashMap<String, String>,
    snapshot_local_hashes: &HashMap<String, String>,
    conflict_ts: &str,
    reserved: &mut HashSet<String>,
    conflicts: &mut Vec<String>,
    has_remote_commit: bool,
) -> Result<(), String> {
    let did_disk_ops = !pending_disk.is_empty();
    if has_remote_commit {
        write_sync_checkpoint_for_target(vault_dir, repo, branch, committed_base)?;
    }
    for op in pending_disk {
        match op {
            PendingDiskOp::Write {
                rel_path,
                blob,
                committed_sha,
                check_local_race,
            } => {
                let bytes = match blob.read() {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        let _ = write_sync_checkpoint_for_target(
                            vault_dir,
                            repo,
                            branch,
                            committed_base,
                        );
                        return Err(e);
                    }
                };
                if check_local_race {
                    let expected = snapshot_local_hashes.get(&rel_path).cloned();
                    let current =
                        current_disk_blob_sha(vault_dir, &rel_path).inspect_err(|_| {
                            let _ = write_sync_checkpoint_for_target(
                                vault_dir,
                                repo,
                                branch,
                                committed_base,
                            );
                        })?;
                    if current != expected {
                        let copy =
                            unique_conflict_path(vault_dir, &rel_path, conflict_ts, reserved)
                                .and_then(|copy| {
                                    write_note_bytes_atomic(vault_dir, &copy, &bytes)?;
                                    Ok(copy)
                                })
                                .inspect_err(|_| {
                                    let _ = write_sync_checkpoint_for_target(
                                        vault_dir,
                                        repo,
                                        branch,
                                        committed_base,
                                    );
                                })?;
                        conflicts.push(copy);
                        continue;
                    }
                }
                if let Err(e) = write_note_bytes_atomic(vault_dir, &rel_path, &bytes) {
                    let _ =
                        write_sync_checkpoint_for_target(vault_dir, repo, branch, committed_base);
                    return Err(e);
                }
                let committed_sha = committed_sha.unwrap_or_else(|| git_blob_sha1(&bytes));
                committed_base.insert(rel_path, committed_sha);
            }
            PendingDiskOp::SoftDelete { rel_path } => {
                let expected = snapshot_local_hashes.get(&rel_path).cloned();
                let current = current_disk_blob_sha(vault_dir, &rel_path).inspect_err(|_| {
                    let _ =
                        write_sync_checkpoint_for_target(vault_dir, repo, branch, committed_base);
                })?;
                if current.is_some() && current != expected {
                    conflicts.push(rel_path);
                    continue;
                }
                if let Err(e) = delete_note(vault_dir, &rel_path) {
                    let _ =
                        write_sync_checkpoint_for_target(vault_dir, repo, branch, committed_base);
                    return Err(e);
                }
                committed_base.remove(&rel_path);
            }
        }
    }
    if has_remote_commit || did_disk_ops {
        let _ = write_sync_checkpoint_for_target(vault_dir, repo, branch, committed_base);
    }
    Ok(())
}

pub(crate) fn build_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(12))
        .timeout(Duration::from_secs(35))
        .build()
}

/// Shared repository-input validation message for all supported providers.
pub(crate) fn repository_input_error(lang: Lang) -> String {
    match lang {
        Lang::Ru => "Укажите репозиторий в формате owner/repo или ссылку (GitHub/Gitee/GitLab/Gitea/GitCode).".into(),
        Lang::En => "Specify repository as owner/repo or a repository URL (GitHub/Gitee/GitLab/Gitea/GitCode).".into(),
        Lang::Zh => "请以 owner/repo 格式或仓库地址（GitHub/Gitee/GitLab/Gitea/GitCode）指定仓库。".into(),
    }
}

pub(crate) fn format_transport_error(t: &ureq::Transport, service: &str, lang: Lang) -> String {
    use io::ErrorKind::{
        BrokenPipe, ConnectionAborted, ConnectionRefused, ConnectionReset, InvalidData, TimedOut,
        WouldBlock,
    };
    use ureq::ErrorKind::{
        ConnectionFailed, Dns, InvalidProxyUrl, ProxyConnect, ProxyUnauthorized,
    };

    let reason = match (t.kind(), transport_io_kind(t)) {
        (_, Some(TimedOut | WouldBlock)) => ("таймаут соединения", "connection timed out"),
        (Dns, _) => ("ошибка DNS", "DNS error"),
        (InvalidProxyUrl | ProxyConnect | ProxyUnauthorized, _) | (_, Some(InvalidData)) => {
            ("ошибка TLS или прокси", "TLS or proxy error")
        }
        (_, Some(ConnectionAborted | ConnectionRefused | ConnectionReset | BrokenPipe))
        | (ConnectionFailed, _) => ("сбой соединения", "connection failed"),
        _ => ("сетевая ошибка", "network error"),
    };
    match lang {
        Lang::Ru => format!("Не удалось связаться с {service} ({}).", reason.0),
        Lang::En => format!("Could not reach {service} ({}).", reason.1),
        Lang::Zh => format!("无法连接 {service}（{}）。", reason.1),
    }
}

fn format_body_read_err(lang: Lang) -> String {
    match lang {
        Lang::Ru => "Не удалось прочитать ответ GitHub.".into(),
        Lang::En => "Could not read the GitHub response.".into(),
        Lang::Zh => "无法读取 GitHub 响应。".into(),
    }
}

#[derive(Debug)]
struct HttpErrorDetails {
    code: u16,
    no_quota: bool,
    has_retry_after: bool,
    retry_after: Option<u64>,
    reset: Option<u64>,
    body: String,
}

impl HttpErrorDetails {
    fn from_response(code: u16, resp: ureq::Response) -> Self {
        let no_quota = resp.header("X-RateLimit-Remaining") == Some("0");
        let retry_after = resp.header("Retry-After");
        let has_retry_after = retry_after.is_some();
        let retry_after = retry_after.and_then(|value| value.parse().ok());
        let reset = resp
            .header("X-RateLimit-Reset")
            .and_then(|value| value.parse().ok());
        let mut bytes = Vec::new();
        // Keep the status, headers, and any partial body if the error response is interrupted.
        let _ = resp.into_reader().take(16 * 1024).read_to_end(&mut bytes);
        let body = String::from_utf8(bytes)
            .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned());
        Self {
            code,
            no_quota,
            has_retry_after,
            retry_after,
            reset,
            body,
        }
    }

    fn is_rate_limited(&self) -> bool {
        self.code == 429
            || (self.code == 403
                && (self.no_quota
                    || self.has_retry_after
                    || self.body.to_ascii_lowercase().contains("rate limit")))
    }

    fn server_wait(&self, now: SystemTime) -> Option<Duration> {
        if let Some(seconds) = self.retry_after {
            return Some(Duration::from_secs(seconds));
        }
        if !self.is_rate_limited() {
            return None;
        }
        self.reset.map(|seconds| {
            let elapsed = now.duration_since(UNIX_EPOCH).unwrap_or_default();
            Duration::from_secs(seconds).saturating_sub(elapsed)
        })
    }

    fn format(&self, lang: Lang) -> String {
        let code = self.code;
        if self.is_rate_limited() {
            let reset = self
                .reset
                .and_then(|seconds| i64::try_from(seconds).ok())
                .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0));
            let message = match lang {
                Lang::Ru => format!("Ошибка {code}: превышен лимит запросов GitHub API."),
                Lang::En => format!("HTTP {code}: GitHub API rate limit exceeded."),
                Lang::Zh => format!("HTTP {code}：GitHub API 请求频率超限。"),
            };
            let hint = match (lang, self.retry_after, reset) {
                (Lang::Ru, Some(seconds), _) => format!("Повторите через {seconds} сек."),
                (Lang::En, Some(seconds), _) => format!("Retry in {seconds} seconds."),
                (Lang::Ru, None, Some(time)) => {
                    format!("Лимит сбросится в {} UTC.", time.format("%H:%M"))
                }
                (Lang::En, None, Some(time)) => {
                    format!("Limit resets at {} UTC.", time.format("%H:%M"))
                }
                (Lang::Ru, None, None) => "Попробуйте позже.".into(),
                (Lang::En, None, None) => "Try again later.".into(),
                (Lang::Zh, Some(seconds), _) => format!("{seconds} 秒后重试。"),
                (Lang::Zh, None, Some(time)) => {
                    format!("限额将于 {} (UTC) 重置。", time.format("%H:%M"))
                }
                (Lang::Zh, None, None) => "请稍后再试。".into(),
            };
            return format!("{message} {hint}");
        }
        match code {
            401 => match lang {
                Lang::Ru => "Ошибка 401: неверный или истёкший GitHub Token.".into(),
                Lang::En => "HTTP 401: Invalid or expired GitHub token.".into(),
                Lang::Zh => "HTTP 401：GitHub Token 无效或已过期。".into(),
            },
            403 => match lang {
                Lang::Ru => {
                    "Ошибка 403: нет прав доступа (проверьте Contents: Read and write).".into()
                }
                Lang::En => "HTTP 403: Access denied (verify Contents: Read and write).".into(),
                Lang::Zh => "HTTP 403：访问被拒绝（请检查 Contents: Read and write 权限）。".into(),
            },
            404 => match lang {
                Lang::Ru => {
                    "Ошибка 404: репозиторий или ветка не найдены (либо нет доступа у токена)."
                        .into()
                }
                Lang::En => {
                    "HTTP 404: Repository or branch not found (or token lacks access).".into()
                }
                Lang::Zh => "HTTP 404：未找到仓库或分支（也可能是 Token 无访问权限）。".into(),
            },
            _ => {
                let message = serde_json::from_str::<GhErrBody>(&self.body)
                    .ok()
                    .and_then(|body| body.message);
                let mut chars = message.as_deref().unwrap_or(&self.body).trim().chars();
                let mut detail: String = chars
                    .by_ref()
                    .take(200)
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect();
                if chars.next().is_some() {
                    detail.push('…');
                }
                let status = match lang {
                    Lang::Ru => format!("Ошибка GitHub HTTP {code}"),
                    Lang::En => format!("GitHub HTTP {code}"),
                    Lang::Zh => format!("GitHub HTTP {code}"),
                };
                if detail.is_empty() {
                    status
                } else {
                    format!("{status}: {detail}")
                }
            }
        }
    }
}

fn transport_io_kind(transport: &ureq::Transport) -> Option<io::ErrorKind> {
    let mut source = transport.source();
    while let Some(err) = source {
        if let Some(err) = err.downcast_ref::<io::Error>() {
            return Some(err.kind());
        }
        source = err.source();
    }
    None
}

fn is_transient_io(kind: io::ErrorKind) -> bool {
    use io::ErrorKind::*;
    matches!(
        kind,
        TimedOut
            | WouldBlock
            | ConnectionReset
            | ConnectionAborted
            | ConnectionRefused
            | BrokenPipe
            | UnexpectedEof
            | Interrupted
            | NotConnected
    )
}

#[derive(Debug)]
enum GitHubRequestError {
    Status(HttpErrorDetails),
    Transport(Box<ureq::Transport>),
    ResponseJson(serde_json::Error),
}

impl From<ureq::Error> for GitHubRequestError {
    fn from(err: ureq::Error) -> Self {
        match err {
            ureq::Error::Status(code, resp) => {
                Self::Status(HttpErrorDetails::from_response(code, resp))
            }
            ureq::Error::Transport(err) => Self::Transport(Box::new(err)),
        }
    }
}

impl GitHubRequestError {
    fn status(&self) -> Option<u16> {
        match self {
            Self::Status(details) => Some(details.code),
            _ => None,
        }
    }

    fn is_retryable(&self) -> bool {
        match self {
            Self::Status(details) => {
                details.is_rate_limited() || matches!(details.code, 500 | 502 | 503 | 504)
            }
            Self::Transport(err) => {
                let io_kind = transport_io_kind(err);
                io_kind.is_some_and(is_transient_io)
                    || (io_kind != Some(io::ErrorKind::InvalidData)
                        && matches!(
                            err.kind(),
                            ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed
                        ))
            }
            Self::ResponseJson(err) => err.io_error_kind().is_some_and(is_transient_io),
        }
    }

    fn format(&self, lang: Lang) -> String {
        match self {
            Self::Status(details) => details.format(lang),
            Self::Transport(err) => format_transport_error(err, "GitHub", lang),
            Self::ResponseJson(err) if err.is_io() => format_body_read_err(lang),
            Self::ResponseJson(err) => err.to_string(),
        }
    }
}

pub(crate) fn format_ureq_err(err: ureq::Error, lang: Lang) -> String {
    GitHubRequestError::from(err).format(lang)
}

struct SyncRetryBudget {
    remaining: Mutex<Duration>,
}

impl SyncRetryBudget {
    fn new() -> Self {
        Self {
            remaining: Mutex::new(TOTAL_RETRY_SLEEP),
        }
    }

    fn wait(
        &self,
        err: &GitHubRequestError,
        attempt: usize,
        salt: &str,
        now: impl FnOnce() -> SystemTime,
        sleep: impl FnOnce(Duration),
    ) -> bool {
        if attempt + 1 >= MAX_HTTP_ATTEMPTS {
            return false;
        }
        let server_wait = match err {
            GitHubRequestError::Status(details) => details.server_wait(now()),
            _ => None,
        };
        let delay = server_wait.unwrap_or_else(|| {
            let hash = salt.bytes().fold(attempt as u64, |hash, byte| {
                hash.wrapping_mul(16777619) ^ u64::from(byte)
            });
            Duration::from_millis(300 * ((2_u64 << attempt) - 1) + hash % 150)
        });
        {
            let mut remaining = self.remaining.lock().unwrap_or_else(|err| err.into_inner());
            if delay > SINGLE_WAIT_CAP.min(*remaining) {
                return false;
            }
            *remaining -= delay;
        }
        sleep(delay);
        true
    }

    fn retry<T>(
        &self,
        salt: &str,
        mut operation: impl FnMut() -> Result<T, GitHubRequestError>,
        now: impl Fn() -> SystemTime,
        mut sleep: impl FnMut(Duration),
    ) -> Result<T, GitHubRequestError> {
        let mut attempt = 0;
        loop {
            match operation() {
                Err(err)
                    if err.is_retryable() && self.wait(&err, attempt, salt, &now, &mut sleep) =>
                {
                    attempt += 1;
                }
                result => return result,
            }
        }
    }
}

struct GitHubApi<'a> {
    agent: ureq::Agent,
    base: String,
    host: GitHost,
    token: &'a str,
    lang: Lang,
    budget: SyncRetryBudget,
}

impl GitHubApi<'_> {
    /// Provider-aware auth plus the headers every supported API tolerates.
    fn authed(&self, req: ureq::Request) -> ureq::Request {
        self.host
            .apply_auth(req, self.token)
            .set("Accept", "application/vnd.github+json")
            .set("X-GitHub-Api-Version", "2022-11-28")
            .set(
                "User-Agent",
                concat!("Krono-Desktop/", env!("KRONO_APP_VERSION")),
            )
    }

    /// Builds a full API URL below the repo-scoped base, appending the
    /// `access_token` query parameter where the provider requires it.
    fn url(&self, path_with_query: &str) -> String {
        self.host
            .with_token(&format!("{}{path_with_query}", self.base), self.token)
    }

    /// Repo-info endpoint (used for permission/branch verification).
    fn repo_root_url(&self) -> String {
        self.host.with_token(&self.host.api_base, self.token)
    }

    fn retry_json<T: serde::de::DeserializeOwned>(
        &self,
        salt: &str,
        mut request: impl FnMut() -> Result<ureq::Response, GitHubRequestError>,
    ) -> Result<T, GitHubRequestError> {
        self.budget.retry(
            salt,
            || {
                let response = request()?;
                serde_json::from_reader(BufReader::new(response.into_reader()))
                    .map_err(GitHubRequestError::ResponseJson)
            },
            SystemTime::now,
            std::thread::sleep,
        )
    }

    fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T, GitHubRequestError> {
        self.retry_json(url, || {
            let response = self.authed(self.agent.get(url)).call()?;
            Ok(response)
        })
    }

    fn post_json<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
        salt: &str,
        payload: impl Serialize,
    ) -> Result<T, String> {
        let bytes = serde_json::to_vec(&payload).map_err(|err| err.to_string())?;
        drop(payload);
        self.retry_json(salt, || {
            let response = self
                .authed(self.agent.post(url))
                .set("Content-Type", "application/json")
                .send_bytes(&bytes)?;
            Ok(response)
        })
        .map_err(|err| err.format(self.lang))
    }

    /// Fire-and-check request (PUT/POST/DELETE with a JSON body): retryable
    /// transport/server errors are retried, status codes surface to the caller.
    fn send_json(
        &self,
        method: &'static str,
        url: &str,
        salt: &str,
        payload: impl Serialize,
    ) -> Result<(), GitHubRequestError> {
        let bytes = serde_json::to_vec(&payload).map_err(GitHubRequestError::ResponseJson)?;
        self.budget.retry(
            salt,
            || {
                self.authed(self.agent.request(method, url))
                    .set("Content-Type", "application/json")
                    .send_bytes(&bytes)?;
                Ok(())
            },
            SystemTime::now,
            std::thread::sleep,
        )
    }

    /// Reads a branch head SHA. GitHub answers with a single object, Gitea with
    /// a list of matching refs; both shapes are accepted.
    fn get_head(&self, url: &str) -> Result<String, GitHubRequestError> {
        self.budget.retry(
            url,
            || {
                let response = self.authed(self.agent.get(url)).call()?;
                let value: serde_json::Value =
                    serde_json::from_reader(BufReader::new(response.into_reader()))
                        .map_err(GitHubRequestError::ResponseJson)?;
                parse_head_ref_sha(&value).ok_or_else(|| {
                    GitHubRequestError::ResponseJson(serde_json::Error::custom(
                        "unexpected branch ref payload",
                    ))
                })
            },
            SystemTime::now,
            std::thread::sleep,
        )
    }
}

/// Accepts both the GitHub single-object and the Gitea list-of-refs shapes.
fn parse_head_ref_sha(value: &serde_json::Value) -> Option<String> {
    if let Ok(resp) = serde_json::from_value::<GhRefResp>(value.clone()) {
        return Some(resp.object.sha);
    }
    if let Ok(list) = serde_json::from_value::<Vec<GhRefResp>>(value.clone()) {
        return list.first().map(|entry| entry.object.sha.clone());
    }
    None
}

fn is_branch_moved_422(body: &str) -> bool {
    let body = body.to_ascii_lowercase();
    [
        "not a fast forward",
        "fast-forward",
        "reference already exists",
        "cannot be updated",
    ]
    .iter()
    .any(|phrase| body.contains(phrase))
}

#[derive(Debug, PartialEq, Eq)]
enum RefUpdateOutcome {
    Committed,
    BranchMoved,
}

fn resolve_ref_update_with_retry(
    old_head: &str,
    new_head: &str,
    mut patch: impl FnMut(&str) -> Result<(), GitHubRequestError>,
    mut get_head: impl FnMut() -> Result<String, GitHubRequestError>,
    mut wait: impl FnMut(&GitHubRequestError, usize) -> bool,
) -> Result<RefUpdateOutcome, GitHubRequestError> {
    let mut attempt = 0;
    loop {
        let err = match patch(new_head) {
            Ok(()) => return Ok(RefUpdateOutcome::Committed),
            Err(err) => err,
        };
        match &err {
            GitHubRequestError::Status(details) if details.code == 422 => {
                if is_branch_moved_422(&details.body)
                    || get_head().is_ok_and(|head| head != old_head)
                {
                    return Ok(RefUpdateOutcome::BranchMoved);
                }
            }
            _ if matches!(&err, GitHubRequestError::Transport(_))
                || err.status().is_some_and(|code| (500..600).contains(&code)) =>
            {
                match get_head() {
                    Ok(head) if head == new_head => return Ok(RefUpdateOutcome::Committed),
                    Ok(head) if head != old_head => return Ok(RefUpdateOutcome::BranchMoved),
                    Ok(_) if attempt + 1 < MAX_HTTP_ATTEMPTS && wait(&err, attempt) => {
                        attempt += 1;
                        continue;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        return Err(err);
    }
}

pub fn test_connection(repo_input: &str, token: &str, lang: Lang) -> Result<RepoInfo, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err(match lang {
            Lang::Ru => "Укажите токен доступа (Personal Access Token).".into(),
            Lang::En => "Please provide an access token (Personal Access Token).".into(),
            Lang::Zh => "请提供访问令牌（Personal Access Token）。".into(),
        });
    }
    let host = parse_git_host(repo_input).ok_or_else(|| repository_input_error(lang))?;
    let agent = build_agent();
    let url = host.with_token(
        host.gitlab_project_url
            .as_deref()
            .unwrap_or(host.api_base.as_str()),
        token,
    );

    let resp = host
        .apply_auth(agent.get(&url), token)
        .set("Accept", "application/json")
        .set(
            "User-Agent",
            concat!("Krono-Desktop/", env!("KRONO_APP_VERSION")),
        )
        .call()
        .map_err(|e| format_ureq_err(e, lang))?;

    if host.kind == GitHostKind::GitLab {
        let info: GhGitLabRepoResp = resp.into_json().map_err(|e| e.to_string())?;
        return Ok(RepoInfo {
            full_name: info
                .path_with_namespace
                .unwrap_or_else(|| host.canonical_repo.clone()),
            private: info.visibility.as_deref() == Some("private"),
            default_branch: info.default_branch.unwrap_or_else(|| "main".into()),
        });
    }

    let info: GhRepoResp = resp.into_json().map_err(|e| e.to_string())?;
    let can_push = info.permissions.map(|p| p.push).unwrap_or(true);
    if !can_push {
        return Err(match lang {
            Lang::Ru => "У токена нет прав на запись (push) в этот репозиторий.".into(),
            Lang::En => "This token does not have push permission to the repository.".into(),
            Lang::Zh => "此 Token 没有该仓库的推送（push）权限。".into(),
        });
    }

    Ok(RepoInfo {
        full_name: info.full_name,
        private: info.private,
        default_branch: info.default_branch,
    })
}

/// Detects remote pull paths that would collide with an active local/remote file differing only by case.
fn compute_case_collision_redirects(
    vault_dir: &Path,
    surviving_local_paths: &[String],
    ops: &[SyncOp],
    conflict_ts: &str,
    reserved: &mut HashSet<String>,
) -> Result<HashMap<String, String>, String> {
    let mut seen_lower: HashMap<String, String> = HashMap::new();
    for p in surviving_local_paths {
        seen_lower
            .entry(p.to_lowercase())
            .or_insert_with(|| p.clone());
    }

    let mut redirects = HashMap::new();
    for op in ops {
        if let SyncOp::Pull { path, .. } = op {
            let key = path.to_lowercase();
            if let Some(existing) = seen_lower.get(&key) {
                if existing != path {
                    redirects.insert(
                        path.clone(),
                        unique_conflict_path(vault_dir, path, conflict_ts, reserved)?,
                    );
                }
            } else {
                seen_lower.insert(key, path.clone());
            }
        }
    }
    Ok(redirects)
}

pub(crate) fn check_mass_delete_guard(
    base_count: usize,
    local_count: usize,
    delete_remote_count: usize,
    lang: Lang,
) -> Result<(), String> {
    if base_count >= 5 && local_count == 0 {
        return Err(match lang {
            Lang::Ru => {
                "Хранилище выглядит пустым или недоступным. Удаление файлов на GitHub отменено."
                    .into()
            }
            Lang::En => {
                "The vault appears empty or unreadable. Remote file deletion was blocked.".into()
            }
            Lang::Zh => "保险库看起来为空或不可读。已阻止删除远程文件。".into(),
        });
    }
    if base_count >= 10 && (delete_remote_count as u128) * 100 >= (base_count as u128) * 80 {
        return Err(match lang {
            Lang::Ru => format!("Синхронизация остановлена: операция удалила бы {delete_remote_count} из {base_count} синхронизированных файлов на GitHub."),
            Lang::En => format!("Sync stopped because it would delete {delete_remote_count} of {base_count} synced files from GitHub."),
            Lang::Zh => format!("同步已停止：该操作将删除 GitHub 上 {base_count} 个已同步文件中的 {delete_remote_count} 个。"),
        });
    }
    Ok(())
}

pub fn sync_with_github(
    vault_dir: &Path,
    base_hashes: &HashMap<String, String>,
    repo_input: &str,
    branch: &str,
    token: &str,
    lang: Lang,
    conflict_resolutions: &HashMap<String, ConflictSide>,
) -> Result<SyncSummary, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err(match lang {
            Lang::Ru => "Не задан токен доступа в настройках.".into(),
            Lang::En => "Access token is not configured in settings.".into(),
            Lang::Zh => "设置中未配置访问令牌（Token）。".into(),
        });
    }
    let branch = branch.trim();
    if branch.is_empty() {
        return Err(match lang {
            Lang::Ru => "Ветка не может быть пустой.".into(),
            Lang::En => "Branch cannot be empty.".into(),
            Lang::Zh => "分支不能为空。".into(),
        });
    }

    let host = parse_git_host(repo_input).ok_or_else(|| repository_input_error(lang))?;
    let api = GitHubApi {
        agent: build_agent(),
        base: host.api_base.clone(),
        host: host.clone(),
        token,
        lang,
        budget: SyncRetryBudget::new(),
    };
    let encoded_branch = encode_url_path(branch);
    let conflict_ts = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
    // When the vault lives inside a subdirectory of the sync repository,
    // remote paths carry that subdirectory prefix; map them here once.
    let repo_prefix = crate::sync::git_local::resolve_repo_prefix(vault_dir, repo_input);

    match host.kind {
        GitHostKind::GitLab => sync_gitlab_impl(
            &api,
            vault_dir,
            base_hashes,
            branch,
            &encoded_branch,
            conflict_ts,
            &repo_prefix,
            conflict_resolutions,
        ),
        GitHostKind::Gitee | GitHostKind::GitCode => sync_gitee_impl(
            &api,
            vault_dir,
            base_hashes,
            branch,
            &encoded_branch,
            conflict_ts,
            &repo_prefix,
            conflict_resolutions,
        ),
        _ => sync_git_database_impl(
            &api,
            vault_dir,
            base_hashes,
            branch,
            &encoded_branch,
            conflict_ts,
            &repo_prefix,
            conflict_resolutions,
        ),
    }
}

/// Map a vault-relative path to its path inside the repository. Identity when
/// the vault is the repository root (`prefix` empty).
pub(crate) fn join_repo_path(prefix: &str, rel_path: &str) -> String {
    if prefix.is_empty() {
        rel_path.to_string()
    } else {
        format!("{prefix}/{rel_path}")
    }
}

/// Strip the vault's repository prefix from a repository path. `None` when the
/// path lives outside the vault's subdirectory (a sibling project in the same
/// repository, e.g. `LightNote/...` next to `Krono/...`).
fn strip_repo_prefix<'a>(prefix: &str, path: &'a str) -> Option<&'a str> {
    if prefix.is_empty() {
        return Some(path);
    }
    path.strip_prefix(&format!("{prefix}/"))
}

/// Remap a fetched remote tree from repository paths to vault-relative paths,
/// dropping entries outside the vault's subdirectory.
fn strip_remote_tree(prefix: &str, tree: RemoteTree) -> RemoteTree {
    if prefix.is_empty() {
        return tree;
    }
    RemoteTree {
        hashes: strip_map_entries(prefix, tree.hashes),
        sizes: strip_map_entries(prefix, tree.sizes),
    }
}

fn strip_map_entries<T>(prefix: &str, map: HashMap<String, T>) -> HashMap<String, T> {
    map.into_iter()
        .filter_map(|(k, v)| strip_repo_prefix(prefix, &k).map(|s| (s.to_string(), v)))
        .collect()
}

fn branch_moved_error(lang: Lang) -> String {
    match lang {
        Lang::Ru => {
            "Ветка на удалённом репозитории изменилась во время синхронизации. Повторите попытку."
                .into()
        }
        Lang::En => "The remote branch changed during sync. Please retry.".into(),
        Lang::Zh => "同步过程中远程分支发生了变化，请重试。".into(),
    }
}

/// Status codes that mean "the remote moved under us": replan and retry once.
fn is_replan_status(code: u16) -> bool {
    matches!(code, 404 | 409 | 412 | 422 | 423 | 428)
}

fn gitlab_empty_repo_hint(lang: Lang) -> String {
    match lang {
        Lang::Ru => {
            "Инициализируйте пустой репозиторий GitLab заранее (например, создайте его с README)."
                .into()
        }
        Lang::En => {
            "Initialize the empty GitLab repository first (for example create it with a README)."
                .into()
        }
        Lang::Zh => "请先初始化 GitLab 空仓库（例如在网页端勾选 README 创建）。".into(),
    }
}

/// GitHub/Gitea-style providers share the git-database API (blobs, trees,
/// commits, refs). Gitea answers some endpoints with list shapes, which the
/// lenient parsers above accept.
#[allow(clippy::too_many_arguments)]
fn sync_git_database_impl(
    api: &GitHubApi<'_>,
    vault_dir: &Path,
    base_hashes: &HashMap<String, String>,
    branch: &str,
    encoded_branch: &str,
    conflict_ts: String,
    repo_prefix: &str,
    conflict_resolutions: &HashMap<String, ConflictSide>,
) -> Result<SyncSummary, String> {
    let lang = api.lang;
    let canonical_repo = api.host.canonical_repo.clone();

    for _ in 0..2 {
        // 1. Read and hash one file at a time, including when re-planning after a ref race.
        let mut local_hashes = collect_local_hashes_from(&list_vault_files_strict(vault_dir)?)?;

        // 2. Fetch or bootstrap branch reference
        let ref_url = api.url(&format!("/git/refs/heads/{encoded_branch}"));
        let head_commit_sha = match api.get_head(&ref_url) {
            Ok(sha) => sha,
            Err(err) if matches!(err.status(), Some(404 | 409)) => {
                let _repo_check: GhRepoResp = api
                    .get_json(&api.repo_root_url())
                    .map_err(|err| err.format(lang))?;

                check_mass_delete_guard(
                    base_hashes.len(),
                    local_hashes.len(),
                    base_hashes.len(),
                    lang,
                )?;
                let (boot_path, boot_bytes) = pick_bootstrap_file(vault_dir, &mut local_hashes)?;

                let encoded_boot = encode_url_path(&join_repo_path(repo_prefix, &boot_path));
                let boot_url = api.url(&format!("/contents/{encoded_boot}"));
                let b64 = BASE64.encode(&boot_bytes);
                if api.host.kind == GitHostKind::Gitea {
                    // Gitea creates the initial branch through the Contents API (POST).
                    let value: serde_json::Value = api.post_json(
                        &boot_url,
                        &boot_url,
                        GhPutContentsReq {
                            message: "Initialize Krono vault",
                            content: &b64,
                            branch,
                        },
                    )?;
                    bootstrap_head_sha_from_value(&value).ok_or_else(|| branch_moved_error(lang))?
                } else {
                    let put_resp: GhPutContentsResp = api
                        .authed(api.agent.put(&boot_url))
                        .set("Content-Type", "application/json")
                        .send_json(GhPutContentsReq {
                            message: "Initialize Krono vault",
                            content: &b64,
                            branch,
                        })
                        .map_err(|e| format_ureq_err(e, lang))?
                        .into_json()
                        .map_err(|e| e.to_string())?;
                    put_resp.commit.sha
                }
            }
            Err(err) => return Err(err.format(lang)),
        };

        // 3. Read head commit -> tree SHA -> recursive tree
        let commit_url = api.url(&format!("/git/commits/{head_commit_sha}"));
        let commit_resp: GhCommitResp =
            api.get_json(&commit_url).map_err(|err| err.format(lang))?;
        let base_tree_sha =
            commit_resp
                .tree_sha()
                .map(str::to_string)
                .ok_or_else(|| match lang {
                    Lang::Ru => "Неожиданный ответ гит-сервера: нет дерева коммита.".to_string(),
                    Lang::En => {
                        "Unexpected git server response: commit carries no tree.".to_string()
                    }
                    Lang::Zh => "Git 服务器响应异常：提交缺少树（tree）信息。".to_string(),
                })?;

        let remote_tree = strip_remote_tree(repo_prefix, fetch_remote_tree(api, &base_tree_sha)?);
        let remote_hashes = &remote_tree.hashes;

        // 4. Plan 3-way merge
        let mut ctx = build_sync_plan(
            api,
            vault_dir,
            base_hashes,
            &local_hashes,
            remote_hashes,
            &conflict_ts,
            conflict_resolutions,
        )?;

        // 5. Download remote blobs and build the buffered queues (shared by all providers).
        let PullPhase {
            staging: _staging,
            pending_disk,
            push_queue,
            reused_blobs,
            delete_remote_queue,
            pulled,
            deleted_local,
            mut conflicts,
            mut committed_base,
        } = run_pull_phase(
            api,
            vault_dir,
            base_hashes,
            &local_hashes,
            &remote_tree,
            &mut ctx,
            &conflict_ts,
            &|sha| fetch_blob(api, sha),
        )?;

        // 6. Commit remote changes BEFORE mutating local disk (retrying once on 422 non-fast-forward)
        let mut pushed = 0usize;
        let deleted_remote = delete_remote_queue.len();
        let mut final_head = head_commit_sha.clone();
        let mut did_remote_commit = false;

        if !push_queue.is_empty() || !reused_blobs.is_empty() || !delete_remote_queue.is_empty() {
            if api.host.kind == GitHostKind::Gitea {
                // Gitea's git-database endpoints (trees/blobs/commits/refs) are
                // read-only; every write goes through the batched Contents API
                // (`POST /contents`), which applies all changes as one atomic
                // commit on the branch.
                let message = format!(
                    "Krono sync (+{} updated, -{} removed)",
                    push_queue.len() + reused_blobs.len(),
                    delete_remote_queue.len()
                );

                // Files the remote already holds at the exact target SHA need no write.
                let mut writes: Vec<PushItem> = Vec::new();
                for item in push_queue {
                    let already = match &item.payload {
                        PushPayload::Local { expected_sha, .. } => {
                            remote_hashes.get(&item.rel_path).map(String::as_str)
                                == Some(expected_sha.as_str())
                        }
                        PushPayload::Staged(_) => false,
                    };
                    if already {
                        if let PushPayload::Local { expected_sha, .. } = &item.payload {
                            committed_base.insert(item.rel_path.clone(), expected_sha.clone());
                        }
                        pushed += 1;
                    } else {
                        writes.push(item);
                    }
                }
                for (path, sha) in reused_blobs {
                    if remote_hashes.get(&path).map(String::as_str) == Some(sha.as_str()) {
                        committed_base.insert(path, sha);
                        pushed += 1;
                    } else {
                        let is_binary =
                            VaultFileKind::from_path(&path).is_some_and(vault_blob_is_binary);
                        writes.push(PushItem {
                            rel_path: path,
                            payload: PushPayload::Local {
                                expected_sha: sha,
                                is_binary,
                            },
                        });
                    }
                }

                let mut written_shas: Vec<(String, String)> = Vec::new();
                let mut files: Vec<GiteaFileChange> = Vec::new();
                for item in &writes {
                    let bytes = match &item.payload {
                        PushPayload::Local {
                            expected_sha,
                            is_binary,
                        } => read_local_blob_for_push(
                            vault_dir,
                            &item.rel_path,
                            *is_binary,
                            expected_sha,
                            lang,
                        )?,
                        PushPayload::Staged(blob) => blob.read()?,
                    };
                    let new_sha = git_blob_sha1(&bytes);
                    let head_sha = remote_hashes.get(&item.rel_path).cloned();
                    files.push(GiteaFileChange {
                        operation: if head_sha.is_some() {
                            "update"
                        } else {
                            "create"
                        },
                        path: join_repo_path(repo_prefix, &item.rel_path),
                        content: Some(BASE64.encode(&bytes)),
                        sha: head_sha,
                    });
                    written_shas.push((item.rel_path.clone(), new_sha));
                }
                for path in &delete_remote_queue {
                    if let Some(head_sha) = remote_hashes.get(path) {
                        files.push(GiteaFileChange {
                            operation: "delete",
                            path: join_repo_path(repo_prefix, path),
                            content: None,
                            sha: Some(head_sha.clone()),
                        });
                    }
                }

                if !files.is_empty() {
                    let payload = GiteaBatchCommitReq {
                        branch,
                        message: &message,
                        files,
                    };
                    let payload_bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
                    let batch_url = api.url("/contents");
                    let result = api
                        .budget
                        .retry(
                            &batch_url,
                            || {
                                let response = api
                                    .authed(api.agent.post(&batch_url))
                                    .set("Content-Type", "application/json")
                                    .send_bytes(&payload_bytes)?;
                                Ok(response)
                            },
                            SystemTime::now,
                            std::thread::sleep,
                        )
                        .and_then(|response| {
                            serde_json::from_reader(std::io::BufReader::new(response.into_reader()))
                                .map_err(GitHubRequestError::ResponseJson)
                        });
                    let resp: GiteaBatchCommitResp = match result {
                        Ok(resp) => resp,
                        Err(err) if is_replan_status(err.status().unwrap_or(500)) => continue,
                        Err(err) => return Err(err.format(lang)),
                    };

                    let new_head = resp
                        .files
                        .iter()
                        .filter_map(|file| file.last_commit_sha.clone())
                        .next();
                    final_head = match new_head {
                        Some(head) => head,
                        None => api.get_head(&ref_url).map_err(|err| err.format(lang))?,
                    };
                    did_remote_commit = true;
                    pushed += writes.len();

                    let pending_write_paths: HashSet<&str> = pending_disk
                        .iter()
                        .filter_map(|op| match op {
                            PendingDiskOp::Write { rel_path, .. } => Some(rel_path.as_str()),
                            PendingDiskOp::SoftDelete { .. } => None,
                        })
                        .collect();
                    for (path, sha) in &written_shas {
                        if !pending_write_paths.contains(path.as_str()) {
                            committed_base.insert(path.clone(), sha.clone());
                        }
                    }
                    for path in &delete_remote_queue {
                        if remote_hashes.contains_key(path) {
                            committed_base.remove(path);
                        }
                    }
                } else {
                    pushed += writes.len();
                }
            } else {
                let mut all_pushed_blobs = upload_blobs_parallel(api, vault_dir, &push_queue)?;
                all_pushed_blobs.extend(reused_blobs);
                pushed = all_pushed_blobs.len();

                let mut repo_paths: Vec<(String, String)> = Vec::new();
                for (path, sha) in &all_pushed_blobs {
                    repo_paths.push((join_repo_path(repo_prefix, path), sha.clone()));
                }
                for path in &delete_remote_queue {
                    repo_paths.push((join_repo_path(repo_prefix, path), String::new()));
                }
                let mut tree_entries: Vec<GhTreeUpdateEntry<'_>> = Vec::new();
                for (repo_path, sha) in &repo_paths {
                    tree_entries.push(GhTreeUpdateEntry {
                        path: repo_path.as_str(),
                        mode: "100644",
                        entry_type: "blob",
                        sha: if sha.is_empty() {
                            None
                        } else {
                            Some(sha.as_str())
                        },
                    });
                }

                let new_tree_url = api.url("/git/trees");
                let new_tree: GhShaResp = api.post_json(
                    &new_tree_url,
                    &new_tree_url,
                    GhCreateTreeReq {
                        base_tree: &base_tree_sha,
                        tree: tree_entries,
                    },
                )?;

                let commit_msg =
                    format!("Krono sync (+{pushed} updated, -{deleted_remote} removed)");
                let new_commit_url = api.url("/git/commits");
                let new_commit: GhShaResp = api
                    .authed(api.agent.post(&new_commit_url))
                    .send_json(GhCreateCommitReq {
                        message: &commit_msg,
                        tree: &new_tree.sha,
                        parents: vec![head_commit_sha.as_str()],
                    })
                    .map_err(|e| format_ureq_err(e, lang))?
                    .into_json()
                    .map_err(|e| e.to_string())?;

                let update_ref_url = api.url(&format!("/git/refs/heads/{encoded_branch}"));
                match resolve_ref_update_with_retry(
                    &head_commit_sha,
                    &new_commit.sha,
                    |sha| {
                        api.authed(api.agent.patch(&update_ref_url))
                            .send_json(GhUpdateRefReq { sha, force: false })?;
                        Ok(())
                    },
                    || api.get_head(&ref_url),
                    |err, attempt| {
                        api.budget.wait(
                            err,
                            attempt,
                            &update_ref_url,
                            SystemTime::now,
                            std::thread::sleep,
                        )
                    },
                )
                .map_err(|err| err.format(lang))?
                {
                    RefUpdateOutcome::Committed => {
                        final_head = new_commit.sha;
                        did_remote_commit = true;
                        let pending_write_paths: HashSet<&str> = pending_disk
                            .iter()
                            .filter_map(|op| match op {
                                PendingDiskOp::Write { rel_path, .. } => Some(rel_path.as_str()),
                                PendingDiskOp::SoftDelete { .. } => None,
                            })
                            .collect();
                        for (path, sha) in &all_pushed_blobs {
                            if !pending_write_paths.contains(path.as_str()) {
                                committed_base.insert(path.clone(), sha.clone());
                            }
                        }
                    }
                    RefUpdateOutcome::BranchMoved => continue,
                }
            }
        }

        // 7. Apply buffered local disk writes/deletes strictly after remote commit succeeds
        apply_pending_disk_ops_with_checkpoint(
            vault_dir,
            &canonical_repo,
            branch,
            pending_disk,
            &mut committed_base,
            &local_hashes,
            &conflict_ts,
            &mut ctx.reserved_conflict_paths,
            &mut conflicts,
            did_remote_commit,
        )?;

        return Ok(SyncSummary {
            new_base_hashes: committed_base,
            pushed,
            pulled,
            deleted_local,
            deleted_remote,
            conflicts,
            head_sha: final_head,
            pending_conflicts: ctx.pending_conflicts,
        });
    }

    Err(branch_moved_error(lang))
}

/// Gitee and GitCode expose read-only git-database endpoints (trees, blobs,
/// branches) but no batch write API, so pushes go through the Contents API
/// file-by-file (one commit per file).
#[allow(clippy::too_many_arguments)]
fn sync_gitee_impl(
    api: &GitHubApi<'_>,
    vault_dir: &Path,
    base_hashes: &HashMap<String, String>,
    branch: &str,
    encoded_branch: &str,
    conflict_ts: String,
    repo_prefix: &str,
    conflict_resolutions: &HashMap<String, ConflictSide>,
) -> Result<SyncSummary, String> {
    let lang = api.lang;
    let branch_url = api.host.branch_url(encoded_branch, api.token);

    for _ in 0..2 {
        // 1. Read and hash one file at a time.
        let mut local_hashes = collect_local_hashes_from(&list_vault_files_strict(vault_dir)?)?;

        // 2. Resolve the branch head (Gitee returns head + tree SHA in one call).
        let (head_commit_sha, base_tree_sha) = match api.get_json::<GiteeBranchResp>(&branch_url) {
            Ok(resp) => (resp.commit.sha, resp.commit.commit.tree.sha),
            Err(err) if matches!(err.status(), Some(404 | 409)) => {
                let _repo_check: GhRepoResp = api
                    .get_json(&api.repo_root_url())
                    .map_err(|err| err.format(lang))?;

                check_mass_delete_guard(
                    base_hashes.len(),
                    local_hashes.len(),
                    base_hashes.len(),
                    lang,
                )?;
                let (boot_path, boot_bytes) = pick_bootstrap_file(vault_dir, &mut local_hashes)?;

                let encoded_boot = encode_url_path(&join_repo_path(repo_prefix, &boot_path));
                let boot_url = api.url(&format!("/contents/{encoded_boot}"));
                let b64 = BASE64.encode(&boot_bytes);
                let value: serde_json::Value = api.post_json(
                    &boot_url,
                    &boot_url,
                    GhPutContentsReq {
                        message: "Initialize Krono vault",
                        content: &b64,
                        branch,
                    },
                )?;
                let head = bootstrap_head_sha_from_value(&value)
                    .ok_or_else(|| branch_moved_error(lang))?;
                let resp: GiteeBranchResp =
                    api.get_json(&branch_url).map_err(|err| err.format(lang))?;
                (head, resp.commit.commit.tree.sha)
            }
            Err(err) => return Err(err.format(lang)),
        };

        // 3. Read the remote tree (per-directory BFS; Gitee ignores recursive=1).
        let remote_tree = strip_remote_tree(repo_prefix, fetch_remote_tree(api, &base_tree_sha)?);
        let remote_hashes = &remote_tree.hashes;

        // 4. Plan 3-way merge
        let mut ctx = build_sync_plan(
            api,
            vault_dir,
            base_hashes,
            &local_hashes,
            remote_hashes,
            &conflict_ts,
            conflict_resolutions,
        )?;

        // 5. Download remote blobs and build the buffered queues.
        let PullPhase {
            staging: _staging,
            pending_disk,
            push_queue,
            reused_blobs,
            delete_remote_queue,
            pulled,
            deleted_local,
            mut conflicts,
            mut committed_base,
        } = run_pull_phase(
            api,
            vault_dir,
            base_hashes,
            &local_hashes,
            &remote_tree,
            &mut ctx,
            &conflict_ts,
            &|sha| fetch_blob(api, sha),
        )?;

        // 6. Push through the Contents API (one commit per file), then re-read head.
        let mut pushed = 0usize;
        let deleted_remote = delete_remote_queue.len();
        let mut final_head = head_commit_sha.clone();
        let mut did_remote_commit = false;

        if !push_queue.is_empty() || !reused_blobs.is_empty() || !delete_remote_queue.is_empty() {
            let message = format!(
                "Krono sync (+{} updated, -{} removed)",
                push_queue.len() + reused_blobs.len(),
                delete_remote_queue.len()
            );

            // Files the remote already holds at the exact target SHA need no write.
            let mut writes: Vec<PushItem> = Vec::new();
            for item in push_queue {
                let already = match &item.payload {
                    PushPayload::Local { expected_sha, .. } => {
                        remote_hashes.get(&item.rel_path).map(String::as_str)
                            == Some(expected_sha.as_str())
                    }
                    PushPayload::Staged(_) => false,
                };
                if already {
                    if let PushPayload::Local { expected_sha, .. } = &item.payload {
                        committed_base.insert(item.rel_path.clone(), expected_sha.clone());
                    }
                    pushed += 1;
                } else {
                    writes.push(item);
                }
            }
            for (path, sha) in reused_blobs {
                if remote_hashes.get(&path).map(String::as_str) == Some(sha.as_str()) {
                    committed_base.insert(path, sha);
                    pushed += 1;
                } else {
                    let is_binary =
                        VaultFileKind::from_path(&path).is_some_and(vault_blob_is_binary);
                    writes.push(PushItem {
                        rel_path: path,
                        payload: PushPayload::Local {
                            expected_sha: sha,
                            is_binary,
                        },
                    });
                }
            }

            let mut replan = false;
            for item in &writes {
                let bytes = match &item.payload {
                    PushPayload::Local {
                        expected_sha,
                        is_binary,
                    } => read_local_blob_for_push(
                        vault_dir,
                        &item.rel_path,
                        *is_binary,
                        expected_sha,
                        lang,
                    )?,
                    PushPayload::Staged(blob) => blob.read()?,
                };
                let b64 = BASE64.encode(&bytes);
                let encoded_path = encode_url_path(&join_repo_path(repo_prefix, &item.rel_path));
                let result = if let Some(head_blob_sha) = remote_hashes.get(&item.rel_path) {
                    let url = api.url(&format!("/contents/{encoded_path}"));
                    api.send_json(
                        "PUT",
                        &url,
                        &url,
                        GhContentsUpdateReq {
                            message: &message,
                            content: &b64,
                            sha: head_blob_sha,
                            branch,
                        },
                    )
                } else {
                    let url = api.url(&format!("/contents/{encoded_path}"));
                    api.send_json(
                        "POST",
                        &url,
                        &url,
                        GhPutContentsReq {
                            message: &message,
                            content: &b64,
                            branch,
                        },
                    )
                };
                match result {
                    Ok(()) => {
                        committed_base.insert(item.rel_path.clone(), git_blob_sha1(&bytes));
                        pushed += 1;
                    }
                    Err(err) if is_replan_status(err.status().unwrap_or(500)) => {
                        replan = true;
                        break;
                    }
                    Err(err) => return Err(err.format(lang)),
                }
            }

            if !replan {
                for path in &delete_remote_queue {
                    let Some(head_blob_sha) = remote_hashes.get(path) else {
                        continue;
                    };
                    let encoded_path = encode_url_path(&join_repo_path(repo_prefix, path));
                    let url = api.url(&format!("/contents/{encoded_path}"));
                    match api.send_json(
                        "DELETE",
                        &url,
                        &url,
                        GhContentsDeleteReq {
                            message: &message,
                            sha: head_blob_sha,
                            branch,
                        },
                    ) {
                        Ok(()) => {
                            committed_base.remove(path);
                        }
                        Err(err) if is_replan_status(err.status().unwrap_or(500)) => {
                            replan = true;
                            break;
                        }
                        Err(err) => return Err(err.format(lang)),
                    }
                }
            }

            if replan {
                continue;
            }
            if pushed > 0 || !delete_remote_queue.is_empty() {
                // Every contents write creates its own commit; re-read the head.
                let resp: GiteeBranchResp =
                    api.get_json(&branch_url).map_err(|err| err.format(lang))?;
                final_head = resp.commit.sha;
                did_remote_commit = true;
            }
        }

        // 7. Apply buffered local disk writes/deletes strictly after remote commit succeeds
        apply_pending_disk_ops_with_checkpoint(
            vault_dir,
            &api.host.canonical_repo,
            branch,
            pending_disk,
            &mut committed_base,
            &local_hashes,
            &conflict_ts,
            &mut ctx.reserved_conflict_paths,
            &mut conflicts,
            did_remote_commit,
        )?;

        return Ok(SyncSummary {
            new_base_hashes: committed_base,
            pushed,
            pulled,
            deleted_local,
            deleted_remote,
            conflicts,
            head_sha: final_head,
            pending_conflicts: ctx.pending_conflicts,
        });
    }

    Err(branch_moved_error(lang))
}

/// GitLab speaks its own v4 API: tree listings, raw blobs and batched
/// multi-file commits instead of the git-database API.
#[allow(clippy::too_many_arguments)]
fn sync_gitlab_impl(
    api: &GitHubApi<'_>,
    vault_dir: &Path,
    base_hashes: &HashMap<String, String>,
    branch: &str,
    encoded_branch: &str,
    conflict_ts: String,
    repo_prefix: &str,
    conflict_resolutions: &HashMap<String, ConflictSide>,
) -> Result<SyncSummary, String> {
    let lang = api.lang;
    let project_root = api
        .host
        .gitlab_project_url
        .clone()
        .unwrap_or_else(|| api.host.api_base.clone());
    let branch_url = api.host.branch_url(encoded_branch, api.token);
    let commits_url = api
        .host
        .with_token(&format!("{project_root}/repository/commits"), api.token);

    for _ in 0..2 {
        // 1. Read and hash one file at a time.
        let mut local_hashes = collect_local_hashes_from(&list_vault_files_strict(vault_dir)?)?;

        // 2. Resolve the branch head (GitLab branch response carries the commit id).
        let head_commit_sha = match api.get_json::<GitLabBranchResp>(&branch_url) {
            Ok(resp) => resp.commit.id,
            Err(err) if matches!(err.status(), Some(404)) => {
                let _repo_check: GhGitLabRepoResp = api
                    .get_json(&api.host.with_token(&project_root, api.token))
                    .map_err(|err| err.format(lang))?;

                check_mass_delete_guard(
                    base_hashes.len(),
                    local_hashes.len(),
                    base_hashes.len(),
                    lang,
                )?;
                let (boot_path, boot_bytes) = pick_bootstrap_file(vault_dir, &mut local_hashes)?;
                let b64 = BASE64.encode(&boot_bytes);
                let boot_repo_path = join_repo_path(repo_prefix, &boot_path);
                let resp: serde_json::Value = api
                    .post_json(
                        &commits_url,
                        &commits_url,
                        GlCommitReq {
                            branch,
                            commit_message: "Initialize Krono vault",
                            actions: vec![GlCommitAction {
                                action: "create",
                                file_path: boot_repo_path,
                                content: b64,
                                encoding: "base64",
                            }],
                        },
                    )
                    .map_err(|err| format!("{err} {}", gitlab_empty_repo_hint(lang)))?;
                let head = resp
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if head.is_empty() {
                    let resp: GitLabBranchResp =
                        api.get_json(&branch_url).map_err(|err| err.format(lang))?;
                    resp.commit.id
                } else {
                    head
                }
            }
            Err(err) => {
                if err.status() == Some(404) {
                    return Err(format!(
                        "{} {}",
                        err.format(lang),
                        gitlab_empty_repo_hint(lang)
                    ));
                }
                return Err(err.format(lang));
            }
        };

        // 3. Read the remote tree through the paginated tree API.
        let remote_tree = strip_remote_tree(
            repo_prefix,
            fetch_remote_tree_gitlab(api, &head_commit_sha)?,
        );
        let remote_hashes = &remote_tree.hashes;

        // 4. Plan 3-way merge
        let mut ctx = build_sync_plan(
            api,
            vault_dir,
            base_hashes,
            &local_hashes,
            remote_hashes,
            &conflict_ts,
            conflict_resolutions,
        )?;

        // 5. Download remote blobs and build the buffered queues.
        let PullPhase {
            staging: _staging,
            pending_disk,
            push_queue,
            reused_blobs,
            delete_remote_queue,
            pulled,
            deleted_local,
            mut conflicts,
            mut committed_base,
        } = run_pull_phase(
            api,
            vault_dir,
            base_hashes,
            &local_hashes,
            &remote_tree,
            &mut ctx,
            &conflict_ts,
            &|sha| fetch_blob_gitlab(api, sha),
        )?;

        // 6. Push everything as ONE batched multi-file commit.
        let mut pushed = 0usize;
        let deleted_remote = delete_remote_queue.len();
        let mut final_head = head_commit_sha.clone();
        let mut did_remote_commit = false;

        if !push_queue.is_empty() || !reused_blobs.is_empty() || !delete_remote_queue.is_empty() {
            let message = format!(
                "Krono sync (+{} updated, -{} removed)",
                push_queue.len() + reused_blobs.len(),
                delete_remote_queue.len()
            );
            let mut actions: Vec<GlCommitAction> = Vec::new();
            let mut new_shas: Vec<(String, String)> = Vec::new();

            for (path, sha) in &reused_blobs {
                if remote_hashes.get(path).map(String::as_str) == Some(sha.as_str()) {
                    committed_base.insert(path.clone(), sha.clone());
                    pushed += 1;
                    continue;
                }
                let is_binary = VaultFileKind::from_path(path).is_some_and(vault_blob_is_binary);
                let bytes = read_local_blob_for_push(vault_dir, path, is_binary, sha, lang)?;
                let repo_path = join_repo_path(repo_prefix, path);
                actions.push(GlCommitAction {
                    action: if remote_hashes.contains_key(path.as_str()) {
                        "update"
                    } else {
                        "create"
                    },
                    file_path: repo_path,
                    content: BASE64.encode(&bytes),
                    encoding: "base64",
                });
                new_shas.push((path.clone(), git_blob_sha1(&bytes)));
                pushed += 1;
            }
            for item in &push_queue {
                let bytes = match &item.payload {
                    PushPayload::Local {
                        expected_sha,
                        is_binary,
                    } => read_local_blob_for_push(
                        vault_dir,
                        &item.rel_path,
                        *is_binary,
                        expected_sha,
                        lang,
                    )?,
                    PushPayload::Staged(blob) => blob.read()?,
                };
                let repo_path = join_repo_path(repo_prefix, &item.rel_path);
                actions.push(GlCommitAction {
                    action: if remote_hashes.contains_key(item.rel_path.as_str()) {
                        "update"
                    } else {
                        "create"
                    },
                    file_path: repo_path,
                    content: BASE64.encode(&bytes),
                    encoding: "base64",
                });
                new_shas.push((item.rel_path.clone(), git_blob_sha1(&bytes)));
                pushed += 1;
            }
            for path in &delete_remote_queue {
                if remote_hashes.contains_key(path.as_str()) {
                    let repo_path = join_repo_path(repo_prefix, path);
                    actions.push(GlCommitAction {
                        action: "delete",
                        file_path: repo_path,
                        content: String::new(),
                        encoding: "base64",
                    });
                }
            }

            match api.send_json(
                "POST",
                &commits_url,
                &commits_url,
                GlCommitReq {
                    branch,
                    commit_message: &message,
                    actions,
                },
            ) {
                Ok(()) => {
                    let resp: GitLabBranchResp =
                        api.get_json(&branch_url).map_err(|err| err.format(lang))?;
                    final_head = resp.commit.id;
                    did_remote_commit = true;
                    for (path, sha) in &new_shas {
                        committed_base.insert(path.clone(), sha.clone());
                    }
                    for path in &delete_remote_queue {
                        committed_base.remove(path);
                    }
                }
                Err(err)
                    if err.status() == Some(400)
                        || is_replan_status(err.status().unwrap_or(500)) =>
                {
                    continue;
                }
                Err(err) => return Err(err.format(lang)),
            }
        }

        // 7. Apply buffered local disk writes/deletes strictly after remote commit succeeds
        apply_pending_disk_ops_with_checkpoint(
            vault_dir,
            &api.host.canonical_repo,
            branch,
            pending_disk,
            &mut committed_base,
            &local_hashes,
            &conflict_ts,
            &mut ctx.reserved_conflict_paths,
            &mut conflicts,
            did_remote_commit,
        )?;

        return Ok(SyncSummary {
            new_base_hashes: committed_base,
            pushed,
            pulled,
            deleted_local,
            deleted_remote,
            conflicts,
            head_sha: final_head,
            pending_conflicts: ctx.pending_conflicts,
        });
    }

    Err(branch_moved_error(lang))
}

// ---------------------------------------------------------------------------
// Shared planning / pull-phase helpers (provider independent)
// ---------------------------------------------------------------------------

struct PlanContext {
    plan: SyncPlan,
    transfer_opt: TransferOptimization,
    reserved_conflict_paths: HashSet<String>,
    case_redirects: HashMap<String, String>,
    pending_conflicts: Vec<String>,
}

fn build_sync_plan(
    api: &GitHubApi<'_>,
    vault_dir: &Path,
    base_hashes: &HashMap<String, String>,
    local_hashes: &HashMap<String, String>,
    remote_hashes: &HashMap<String, String>,
    conflict_ts: &str,
    conflict_resolutions: &HashMap<String, ConflictSide>,
) -> Result<PlanContext, String> {
    let lang = api.lang;
    let mut plan = plan_sync(base_hashes, local_hashes, remote_hashes);

    // Apply the user's conflict resolutions. Conflicts without a resolution
    // are deferred untouched to the UI, which asks the user and re-runs the
    // sync with a resolution map.
    let mut pending_conflicts = Vec::new();
    plan.ops = std::mem::take(&mut plan.ops)
        .into_iter()
        .filter_map(|op| match op {
            SyncOp::Conflict { path, remote_sha } => match conflict_resolutions.get(&path) {
                Some(ConflictSide::Local) => Some(SyncOp::Push(path)),
                Some(ConflictSide::Remote) => Some(SyncOp::Pull { path, remote_sha }),
                Some(ConflictSide::Both) => Some(SyncOp::Conflict { path, remote_sha }),
                None => {
                    pending_conflicts.push(path);
                    None
                }
            },
            other => Some(other),
        })
        .collect();
    pending_conflicts.sort();
    let delete_remote_count = plan
        .ops
        .iter()
        .filter(|op| matches!(op, SyncOp::DeleteRemote(_)))
        .count();
    check_mass_delete_guard(
        base_hashes.len(),
        local_hashes.len(),
        delete_remote_count,
        lang,
    )?;
    let transfer_opt = optimize_plan_transfers(&plan, local_hashes, remote_hashes);

    // Include incoming paths that have yet to reach disk.
    let mut reserved_conflict_paths: HashSet<String> = local_hashes
        .keys()
        .chain(remote_hashes.keys())
        .map(|path| conflict_path_key(path))
        .collect();

    // Guard against case-insensitive collisions on Windows / macOS
    let case_redirects = if cfg!(any(target_os = "windows", target_os = "macos")) {
        let deleted_set: HashSet<&str> = plan
            .ops
            .iter()
            .filter_map(|op| match op {
                SyncOp::DeleteLocal(p) => Some(p.as_str()),
                _ => None,
            })
            .collect();
        let surviving: Vec<String> = local_hashes
            .keys()
            .filter(|p| !deleted_set.contains(p.as_str()))
            .cloned()
            .collect();
        compute_case_collision_redirects(
            vault_dir,
            &surviving,
            &plan.ops,
            conflict_ts,
            &mut reserved_conflict_paths,
        )?
    } else {
        HashMap::new()
    };
    Ok(PlanContext {
        plan,
        transfer_opt,
        reserved_conflict_paths,
        case_redirects,
        pending_conflicts,
    })
}

struct PullPhase {
    staging: SyncStaging,
    pending_disk: Vec<PendingDiskOp>,
    push_queue: Vec<PushItem>,
    reused_blobs: Vec<(String, String)>,
    delete_remote_queue: Vec<String>,
    pulled: usize,
    deleted_local: usize,
    conflicts: Vec<String>,
    committed_base: HashMap<String, String>,
}

/// Downloads remote blobs into staging and prepares the buffered disk/push
/// queues. Identical for every provider; only blob fetching differs.
#[allow(clippy::too_many_arguments)]
fn run_pull_phase(
    api: &GitHubApi<'_>,
    vault_dir: &Path,
    base_hashes: &HashMap<String, String>,
    local_hashes: &HashMap<String, String>,
    remote_tree: &RemoteTree,
    ctx: &mut PlanContext,
    conflict_ts: &str,
    fetch_blob_fn: &(dyn Fn(&str) -> Result<Vec<u8>, String> + Sync),
) -> Result<PullPhase, String> {
    let lang = api.lang;
    let plan = &ctx.plan;
    let transfer_opt = &ctx.transfer_opt;
    let case_redirects = &ctx.case_redirects;

    // Download remote blobs to the staging directory (reusing local renames
    // where SHA matches).
    let staging = SyncStaging::create(vault_dir)?;
    let mut local_staged_by_sha: HashMap<String, PathBuf> = HashMap::new();
    for op in &plan.ops {
        if let SyncOp::Pull { path, remote_sha } = op {
            if local_staged_by_sha.contains_key(remote_sha) {
                continue;
            }
            if let Some(src_path) = transfer_opt.local_copy_pulls.get(path) {
                if let Ok((staged, actual_sha)) = stage_local_file(vault_dir, &staging, src_path) {
                    if actual_sha == *remote_sha {
                        local_staged_by_sha.insert(remote_sha.clone(), staged.path);
                    }
                }
            }
        }
    }

    let mut needed_shas = BTreeSet::new();
    for op in &plan.ops {
        if let SyncOp::Pull { remote_sha, .. } | SyncOp::Conflict { remote_sha, .. } = op {
            if !local_staged_by_sha.contains_key(remote_sha) {
                needed_shas.insert(remote_sha.clone());
            }
        }
    }
    let mut downloaded = fetch_blobs_parallel(
        &needed_shas.into_iter().collect::<Vec<_>>(),
        &remote_tree.sizes,
        &staging,
        fetch_blob_fn,
    )?;
    downloaded.extend(local_staged_by_sha);

    // Prepare buffered disk operations + remote push/delete queues
    let mut committed_base = plan.unchanged.clone();
    let mut pulled = 0usize;
    let mut deleted_local = 0usize;
    let mut conflicts = Vec::new();
    let mut push_queue: Vec<PushItem> = Vec::new();
    let mut reused_blobs: Vec<(String, String)> = Vec::new();
    let mut delete_remote_queue: Vec<String> = Vec::new();
    let mut pending_disk: Vec<PendingDiskOp> = Vec::new();

    for op in plan.ops.iter().cloned() {
        match op {
            SyncOp::Push(path) => {
                if let Some(expected_sha) = local_hashes.get(&path) {
                    if let Some(reused_sha) = transfer_opt.reusable_push_shas.get(&path) {
                        let disk_sha = current_disk_blob_sha(vault_dir, &path)?;
                        if disk_sha.as_deref() != Some(reused_sha.as_str()) {
                            return Err(local_changed_error(&path, lang));
                        }
                        reused_blobs.push((path, reused_sha.clone()));
                    } else {
                        let is_binary =
                            VaultFileKind::from_path(&path).is_some_and(vault_blob_is_binary);
                        push_queue.push(PushItem {
                            rel_path: path,
                            payload: PushPayload::Local {
                                expected_sha: expected_sha.clone(),
                                is_binary,
                            },
                        });
                    }
                }
            }
            SyncOp::Pull { path, remote_sha } => {
                let staged_path = downloaded
                    .get(&remote_sha)
                    .ok_or_else(|| format!("missing downloaded blob {remote_sha}"))?;
                let is_bin = VaultFileKind::from_path(&path).is_some_and(vault_blob_is_binary);
                let blob = StagedBlob {
                    path: staged_path.clone(),
                    is_binary: is_bin,
                };
                if let Some(safe_conflict) = case_redirects.get(&path) {
                    pending_disk.push(PendingDiskOp::Write {
                        rel_path: safe_conflict.clone(),
                        blob: blob.clone(),
                        committed_sha: None,
                        check_local_race: false,
                    });
                    push_queue.push(PushItem {
                        rel_path: safe_conflict.clone(),
                        payload: PushPayload::Staged(blob),
                    });
                    conflicts.push(safe_conflict.clone());
                } else {
                    if let Some(prev_sha) = base_hashes.get(&path) {
                        committed_base.insert(path.clone(), prev_sha.clone());
                    }
                    pending_disk.push(PendingDiskOp::Write {
                        rel_path: path.clone(),
                        blob,
                        committed_sha: Some(remote_sha),
                        check_local_race: true,
                    });
                    pulled += 1;
                }
            }
            SyncOp::Conflict { path, remote_sha } => {
                let (push, write) = stage_conflict_backup(
                    vault_dir,
                    &staging,
                    &path,
                    conflict_ts,
                    &mut ctx.reserved_conflict_paths,
                )?;
                conflicts.push(push.rel_path.clone());
                pending_disk.push(write);
                push_queue.push(push);
                let staged_path = downloaded
                    .get(&remote_sha)
                    .ok_or_else(|| format!("missing downloaded blob {remote_sha}"))?;
                let is_bin = VaultFileKind::from_path(&path).is_some_and(vault_blob_is_binary);
                if let Some(prev_sha) = base_hashes.get(&path) {
                    committed_base.insert(path.clone(), prev_sha.clone());
                }
                pending_disk.push(PendingDiskOp::Write {
                    rel_path: path.clone(),
                    blob: StagedBlob {
                        path: staged_path.clone(),
                        is_binary: is_bin,
                    },
                    committed_sha: Some(remote_sha),
                    check_local_race: true,
                });
                pulled += 1;
            }
            SyncOp::DeleteLocal(path) => {
                if let Some(prev_sha) = base_hashes.get(&path) {
                    committed_base.insert(path.clone(), prev_sha.clone());
                }
                pending_disk.push(PendingDiskOp::SoftDelete { rel_path: path });
                deleted_local += 1;
            }
            SyncOp::DeleteRemote(path) => {
                delete_remote_queue.push(path);
            }
        }
    }

    Ok(PullPhase {
        staging,
        pending_disk,
        push_queue,
        reused_blobs,
        delete_remote_queue,
        pulled,
        deleted_local,
        conflicts,
        committed_base,
    })
}

/// Chooses the file that seeds a brand-new branch (first local file, or a
/// generated welcome note when the vault is empty).
fn pick_bootstrap_file(
    vault_dir: &Path,
    local_hashes: &mut HashMap<String, String>,
) -> Result<(String, Vec<u8>), String> {
    match local_hashes.keys().next().cloned() {
        Some(path) => {
            let full = crate::storage::vault::full_vault_path(vault_dir, &path)?;
            let raw = fs::read(&full).map_err(|e| format!("read '{path}' for bootstrap: {e}"))?;
            let is_binary = VaultFileKind::from_path(&path).is_some_and(vault_blob_is_binary);
            let bytes = normalize_blob(raw, is_binary);
            local_hashes.insert(path.clone(), git_blob_sha1(&bytes));
            Ok((path, bytes))
        }
        None => {
            let starter =
                b"---\ntitle: Welcome\nstatus: Todo\ntags: krono\n---\n\n# Krono Vault\n".to_vec();
            let _ = write_note_bytes_atomic(vault_dir, "welcome.md", &starter);
            local_hashes.insert("welcome.md".into(), git_blob_sha1(&starter));
            Ok(("welcome.md".to_string(), starter))
        }
    }
}

/// Reads the new head SHA from a Contents-API response, accepting both the
/// GitHub (`commit.sha`) and Gitea/Gitea-like (`commit.id`) shapes.
fn bootstrap_head_sha_from_value(value: &serde_json::Value) -> Option<String> {
    if let Some(sha) = value.get("commit").and_then(|commit| {
        commit
            .get("sha")
            .or_else(|| commit.get("id"))
            .and_then(serde_json::Value::as_str)
    }) {
        return Some(sha.to_string());
    }
    // Gitea's Contents API reports the resulting commit as `last_commit_sha`.
    value
        .get("last_commit_sha")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
}

// ---------------------------------------------------------------------------
// Provider-specific API types and endpoints
// ---------------------------------------------------------------------------

/// Gitea batched multi-file commit (`POST /contents`, repoChangeFiles): all
/// file operations are applied as one atomic commit on the branch.
#[derive(Serialize)]
struct GiteaBatchCommitReq<'a> {
    branch: &'a str,
    message: &'a str,
    files: Vec<GiteaFileChange>,
}

#[derive(Serialize)]
struct GiteaFileChange {
    /// `"create"` | `"update"` | `"delete"` (Gitea's ChangeFileOperation).
    operation: &'static str,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha: Option<String>,
}

#[derive(Deserialize)]
struct GiteaBatchCommitResp {
    #[serde(default)]
    files: Vec<GiteaChangedFile>,
}

#[derive(Deserialize)]
struct GiteaChangedFile {
    #[serde(rename = "last_commit_sha")]
    last_commit_sha: Option<String>,
}

#[derive(Deserialize)]
struct GiteeBranchResp {
    commit: GiteeBranchCommit,
}

#[derive(Deserialize)]
struct GiteeBranchCommit {
    sha: String,
    commit: GiteeBranchInner,
}

#[derive(Deserialize)]
struct GiteeBranchInner {
    tree: GhObject,
}

#[derive(Deserialize)]
struct GitLabBranchResp {
    commit: GitLabBranchCommit,
}

#[derive(Deserialize)]
struct GitLabBranchCommit {
    id: String,
}

#[derive(Deserialize)]
struct GhGitLabRepoResp {
    #[serde(default)]
    path_with_namespace: Option<String>,
    #[serde(default)]
    default_branch: Option<String>,
    #[serde(default)]
    visibility: Option<String>,
}

#[derive(Serialize)]
struct GhContentsUpdateReq<'a> {
    message: &'a str,
    content: &'a str,
    sha: &'a str,
    branch: &'a str,
}

#[derive(Serialize)]
struct GhContentsDeleteReq<'a> {
    message: &'a str,
    sha: &'a str,
    branch: &'a str,
}

#[derive(Serialize)]
struct GlCommitAction {
    action: &'static str,
    file_path: String,
    content: String,
    encoding: &'static str,
}

#[derive(Serialize)]
struct GlCommitReq<'a> {
    branch: &'a str,
    commit_message: &'a str,
    actions: Vec<GlCommitAction>,
}

#[derive(Deserialize)]
struct GitlabTreeEntry {
    id: String,
    path: String,
    #[serde(rename = "type")]
    entry_type: String,
}

/// GitLab raw blob endpoint (no JSON envelope, base64 not used).
fn fetch_blob_gitlab(api: &GitHubApi<'_>, blob_sha: &str) -> Result<Vec<u8>, String> {
    let root = api
        .host
        .gitlab_project_url
        .as_deref()
        .unwrap_or(api.host.api_base.as_str());
    let url = api.host.with_token(
        &format!("{root}/repository/blobs/{blob_sha}/raw"),
        api.token,
    );
    let response = api
        .authed(api.agent.get(&url))
        .call()
        .map_err(|e| format_ureq_err(e, api.lang))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// GitLab recursive tree listing with pagination (entries carry full paths).
fn fetch_remote_tree_gitlab(api: &GitHubApi<'_>, head_sha: &str) -> Result<RemoteTree, String> {
    let root = api
        .host
        .gitlab_project_url
        .as_deref()
        .unwrap_or(api.host.api_base.as_str());
    let mut remote = RemoteTree::default();
    const PER_PAGE: usize = 100;
    let mut page = 1usize;
    loop {
        let url = api.host.with_token(
            &format!(
                "{root}/repository/tree?ref={head_sha}&recursive=true&per_page={PER_PAGE}&page={page}"
            ),
            api.token,
        );
        let entries: Vec<GitlabTreeEntry> =
            api.get_json(&url).map_err(|err| err.format(api.lang))?;
        for entry in entries.iter().take(PER_PAGE) {
            if entry.entry_type == "blob" && is_syncable(&entry.path) {
                if let Ok((clean_path, _)) = validate_vault_path(&entry.path) {
                    remote.hashes.insert(clean_path, entry.id.clone());
                }
            }
        }
        if entries.len() < PER_PAGE || page >= 500 {
            break;
        }
        page += 1;
    }
    Ok(remote)
}

#[derive(Default)]
struct RemoteTree {
    hashes: HashMap<String, String>,
    sizes: HashMap<String, u64>,
}

fn collect_tree_entries(
    prefix: &str,
    entries: Vec<GhTreeEntry>,
    blobs: &mut RemoteTree,
    subtrees: &mut Vec<(String, String)>,
) {
    for entry in entries {
        let full_path = if prefix.is_empty() {
            entry.path
        } else {
            format!("{prefix}/{}", entry.path)
        };
        if entry.entry_type == "blob" && is_syncable(&full_path) {
            if let Ok((clean_path, _kind)) = validate_vault_path(&full_path) {
                if let Some(size) = entry.size {
                    blobs.sizes.insert(entry.sha.clone(), size);
                }
                blobs.hashes.insert(clean_path, entry.sha);
            }
        } else if entry.entry_type == "tree" {
            let name = full_path.rsplit('/').next().unwrap_or("");
            if !name.is_empty() && !name.starts_with('.') {
                subtrees.push((full_path, entry.sha));
            }
        }
    }
}

fn fetch_remote_tree(api: &GitHubApi<'_>, root_tree_sha: &str) -> Result<RemoteTree, String> {
    let lang = api.lang;
    let mut remote = RemoteTree::default();

    if api.host.supports_recursive_tree() {
        let tree_url = api.url(&format!("/git/trees/{root_tree_sha}?recursive=1"));
        let tree_resp: GhTreeResp = api.get_json(&tree_url).map_err(|err| err.format(lang))?;
        if !tree_resp.truncated {
            let mut ignored = Vec::new();
            collect_tree_entries("", tree_resp.tree, &mut remote, &mut ignored);
            return Ok(remote);
        }
    }

    // BFS per directory tree: the only option on providers without a
    // recursive tree endpoint (Gitee/GitCode ignore `recursive=1`), and the
    // fallback when a truncated recursive listing comes back on GitHub/Gitea.
    const MAX_TREE_DEPTH: usize = 64;
    let mut queue: VecDeque<(String, String)> = VecDeque::new();
    let mut visited: HashSet<String> = HashSet::new();
    queue.push_back((String::new(), root_tree_sha.to_string()));
    visited.insert(root_tree_sha.to_string());

    while let Some((prefix, sha)) = queue.pop_front() {
        let dir_url = api.url(&format!("/git/trees/{sha}"));
        let resp: GhTreeResp = api.get_json(&dir_url).map_err(|err| err.format(lang))?;
        if resp.truncated {
            return Err(match lang {
                Lang::Ru => {
                    "Каталог в репозитории слишком велик (API обрезал дерево файлов).".into()
                }
                Lang::En => "Repository directory tree was truncated by the remote API.".into(),
                Lang::Zh => "仓库目录树过大（远程 API 截断了文件树）。".into(),
            });
        }
        let mut subtrees = Vec::new();
        collect_tree_entries(&prefix, resp.tree, &mut remote, &mut subtrees);
        for (sub_prefix, sub_sha) in subtrees {
            if sub_prefix.matches('/').count() <= MAX_TREE_DEPTH && visited.insert(sub_sha.clone())
            {
                queue.push_back((sub_prefix, sub_sha));
            }
        }
    }

    Ok(remote)
}

#[derive(Default)]
struct ByteBudgetGate {
    in_flight: Mutex<u64>,
    available: Condvar,
}

impl ByteBudgetGate {
    fn acquire(&self, bytes: u64, cancelled: &AtomicBool) -> Option<ByteBudgetPermit<'_>> {
        let bytes = bytes.max(1);
        let in_flight = self.in_flight.lock().unwrap_or_else(|err| err.into_inner());
        let mut in_flight = self
            .available
            .wait_while(in_flight, |in_flight| {
                !cancelled.load(Ordering::Acquire)
                    && *in_flight != 0
                    && in_flight.saturating_add(bytes) > MAX_IN_FLIGHT_BLOB_BYTES
            })
            .unwrap_or_else(|err| err.into_inner());
        if cancelled.load(Ordering::Acquire) {
            return None;
        }
        *in_flight += bytes;
        Some(ByteBudgetPermit { gate: self, bytes })
    }

    fn cancel(&self, cancelled: &AtomicBool) {
        // Synchronize with the condvar so waiters cannot miss cancellation.
        let _in_flight = self.in_flight.lock().unwrap_or_else(|err| err.into_inner());
        cancelled.store(true, Ordering::Release);
        self.available.notify_all();
    }
}

struct ByteBudgetPermit<'a> {
    gate: &'a ByteBudgetGate,
    bytes: u64,
}

impl Drop for ByteBudgetPermit<'_> {
    fn drop(&mut self) {
        let mut in_flight = self
            .gate
            .in_flight
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        *in_flight -= self.bytes;
        self.gate.available.notify_all();
    }
}

fn transfer_blobs_parallel<T: Sync, R: Send>(
    items: &[T],
    weight: impl Fn(&T) -> u64 + Sync,
    transfer: impl Fn(&T) -> Result<R, String> + Sync,
) -> Result<Vec<R>, String> {
    let queue = Mutex::new(items.iter());
    let gate = ByteBudgetGate::default();
    let cancelled = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..BLOB_CONCURRENCY.min(items.len()) {
            handles.push(scope.spawn(|| {
                let mut results = Vec::new();
                while !cancelled.load(Ordering::Acquire) {
                    let item = queue.lock().unwrap_or_else(|err| err.into_inner()).next();
                    let Some(item) = item else { break };
                    let Some(_permit) = gate.acquire(weight(item), &cancelled) else {
                        break;
                    };
                    match transfer(item) {
                        Ok(result) => results.push(result),
                        Err(err) => {
                            gate.cancel(&cancelled);
                            return Err(err);
                        }
                    }
                }
                Ok(results)
            }));
        }
        // Join every worker even after an error so scoped panics can be reported as errors.
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err("blob worker panicked".into()))
            })
            .collect();
        let mut out = Vec::with_capacity(items.len());
        for result in results {
            out.extend(result?);
        }
        Ok(out)
    })
}

fn fetch_blobs_parallel(
    shas: &[String],
    sizes: &HashMap<String, u64>,
    staging: &SyncStaging,
    fetch_blob_fn: &(dyn Fn(&str) -> Result<Vec<u8>, String> + Sync),
) -> Result<HashMap<String, PathBuf>, String> {
    let downloaded = transfer_blobs_parallel(
        shas,
        |sha| sizes.get(sha).copied().unwrap_or(UNKNOWN_BLOB_BYTES),
        |sha| {
            let bytes = fetch_blob_fn(sha)?;
            let path = staging.blob_path(sha);
            fs::write(&path, &bytes)
                .map_err(|err| format!("stage downloaded blob {sha}: {err}"))?;
            Ok((sha.clone(), path))
        },
    )?;
    Ok(downloaded.into_iter().collect())
}

fn upload_blobs_parallel(
    api: &GitHubApi<'_>,
    vault_dir: &Path,
    items: &[PushItem],
) -> Result<Vec<(String, String)>, String> {
    if items.is_empty() {
        return Ok(Vec::new());
    }

    // Deduplicate identical local blobs so duplicate files only upload once.
    let mut unique_items: Vec<&PushItem> = Vec::with_capacity(items.len());
    let mut dup_by_sha: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut seen_local_sha: HashMap<&str, &str> = HashMap::new();
    for item in items {
        match &item.payload {
            PushPayload::Local { expected_sha, .. } => {
                if let Some(&primary_path) = seen_local_sha.get(expected_sha.as_str()) {
                    dup_by_sha
                        .entry(primary_path)
                        .or_default()
                        .push(item.rel_path.as_str());
                } else {
                    seen_local_sha.insert(expected_sha.as_str(), item.rel_path.as_str());
                    unique_items.push(item);
                }
            }
            PushPayload::Staged(_) => unique_items.push(item),
        }
    }

    let blob_url = api.url("/git/blobs");
    let uploaded = transfer_blobs_parallel(
        &unique_items,
        |item| {
            let meta = match &item.payload {
                PushPayload::Local { .. } => {
                    crate::storage::vault::full_vault_path(vault_dir, &item.rel_path)
                        .ok()
                        .and_then(|path| fs::metadata(path).ok())
                }
                PushPayload::Staged(blob) => fs::metadata(&blob.path).ok(),
            };
            meta.map_or(UNKNOWN_BLOB_BYTES, |meta| meta.len())
        },
        |item| {
            let bytes = match &item.payload {
                PushPayload::Local {
                    expected_sha,
                    is_binary,
                } => read_local_blob_for_push(
                    vault_dir,
                    &item.rel_path,
                    *is_binary,
                    expected_sha,
                    api.lang,
                )?,
                PushPayload::Staged(blob) => blob.read()?,
            };
            let content = BASE64.encode(bytes);
            let blob_resp: GhShaResp = api.post_json(
                &blob_url,
                &item.rel_path,
                GhCreateBlobReq {
                    content,
                    encoding: "base64",
                },
            )?;
            Ok((item.rel_path.clone(), blob_resp.sha))
        },
    )?;

    let mut out = Vec::with_capacity(items.len());
    for (path, sha) in uploaded {
        if let Some(dups) = dup_by_sha.get(path.as_str()) {
            for dup_path in dups {
                out.push(((*dup_path).to_string(), sha.clone()));
            }
        }
        out.push((path, sha));
    }
    Ok(out)
}

fn fetch_blob(api: &GitHubApi<'_>, blob_sha: &str) -> Result<Vec<u8>, String> {
    let url = api.url(&format!("/git/blobs/{blob_sha}"));
    let blob: GhBlobResp = api.get_json(&url).map_err(|err| err.format(api.lang))?;
    decode_github_blob_content(blob.content, &blob.encoding, blob_sha)
}

fn decode_github_blob_content(
    content: String,
    encoding: &str,
    blob_sha: &str,
) -> Result<Vec<u8>, String> {
    let mut raw = content.into_bytes();
    if encoding != "base64" {
        return Ok(raw);
    }
    raw.retain(|byte| !byte.is_ascii_whitespace());
    BASE64
        .decode(raw)
        .map_err(|err| format!("base64 decode blob {blob_sha}: {err}"))
}

fn collect_local_hashes_from(
    files: &[crate::storage::vault::DiskFileInfo],
) -> Result<HashMap<String, String>, String> {
    let mut local_hashes: HashMap<String, String> = HashMap::new();
    for info in files {
        let raw =
            fs::read(&info.full_path).map_err(|e| format!("read '{}': {e}", info.rel_path))?;
        let prepared = normalize_blob(raw, vault_blob_is_binary(info.kind));
        local_hashes.insert(info.rel_path.clone(), git_blob_sha1(&prepared));
    }
    Ok(local_hashes)
}

#[cfg(test)]
mod tests {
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
        assert!(
            format_ureq_err(ureq::Error::Status(403, denied), Lang::En).contains("Access denied")
        );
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
        let dir =
            std::env::temp_dir().join(format!("krono_sync_canonical_cp_{}", std::process::id()));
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
        assert!(
            reconcile_sync_checkpoint_for_target(&dir, &mut index, "owner/repo", "main").is_err()
        );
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
        write_sync_checkpoint_with_meta(&dir, a_url, " main ", &a, Some("a-head"), Some(23))
            .unwrap();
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
        let dir =
            std::env::temp_dir().join(format!("krono_sync_cp_corrupt_{}", std::process::id()));
        let mut index = crate::storage::index::VaultIndex::open_in_memory();
        let base = HashMap::from([("note.md".into(), "old".into())]);
        index
            .save_sync_state_for_target("owner/repo", "main", &base)
            .unwrap();
        let path = sync_checkpoint_path(&dir);
        crate::config::write_file_atomic(&path, b"{invalid").unwrap();
        assert!(
            reconcile_sync_checkpoint_for_target(&dir, &mut index, "owner/repo", "main").is_err()
        );
        assert!(try_reconcile_pending_checkpoint_for_target(
            &dir,
            &mut index,
            "owner/repo",
            "main"
        )
        .is_err());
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

        let recovered =
            load_sync_checkpoint(&dir).expect("checkpoint must exist after partial step 7");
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
        let dir =
            std::env::temp_dir().join(format!("krono_sync_conflict_race_{}", std::process::id()));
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
        let dir =
            std::env::temp_dir().join(format!("krono_sync_toctou_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_note_bytes_atomic(&dir, "note.md", b"original\r\n").unwrap();
        let scanned_sha = git_blob_sha1(&normalize_lf_bytes(b"original\r\n"));

        // User edits the file after the scan but before the blob upload.
        write_note_bytes_atomic(&dir, "note.md", b"edited\n").unwrap();

        let err =
            read_local_blob_for_push(&dir, "note.md", false, &scanned_sha, Lang::En).unwrap_err();
        assert!(err.contains("changed on disk during sync"), "{err}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn push_reads_and_normalizes_matching_file() {
        let dir =
            std::env::temp_dir().join(format!("krono_sync_push_ok_test_{}", std::process::id()));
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
        let dir =
            std::env::temp_dir().join(format!("krono_sync_staging_test_{}", std::process::id()));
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
        let dir =
            std::env::temp_dir().join(format!("krono_sync_orphan_test_{}", std::process::id()));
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
        let dir =
            std::env::temp_dir().join(format!("krono_staging_iso_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let sibling = dir.join(".krono/sync_staging/99999999_12345");
        fs::create_dir_all(&sibling).unwrap();

        let staging = SyncStaging::create(&dir).unwrap();
        assert!(sibling.exists(), "sibling PID staging dir was deleted");
        drop(staging);
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod repo_prefix_tests {
    use super::{join_repo_path, strip_remote_tree, strip_repo_prefix, RemoteTree};
    use std::collections::HashMap;

    #[test]
    fn empty_prefix_is_identity() {
        assert_eq!(join_repo_path("", "a/b.md"), "a/b.md");
        assert_eq!(
            strip_repo_prefix("", "LightNote/x.md"),
            Some("LightNote/x.md")
        );
        let tree = RemoteTree {
            hashes: HashMap::from([("a.md".to_string(), "s".to_string())]),
            sizes: HashMap::from([("a.md".to_string(), 1u64)]),
        };
        let stripped = strip_remote_tree("", tree);
        assert_eq!(stripped.hashes.get("a.md").map(String::as_str), Some("s"));
    }

    #[test]
    fn prefix_maps_and_filters_remote_paths() {
        assert_eq!(join_repo_path("Krono", "note.md"), "Krono/note.md");
        assert_eq!(strip_repo_prefix("Krono", "Krono/note.md"), Some("note.md"));
        // A sibling directory entry must not be mistaken for the prefix.
        assert_eq!(strip_repo_prefix("Krono", "Kronofoo/x.md"), None);
        assert_eq!(strip_repo_prefix("Krono", "LightNote/tasks.ndjson"), None);

        let tree = RemoteTree {
            hashes: HashMap::from([
                ("Krono/note.md".to_string(), "s1".to_string()),
                ("Krono/assets/img.png".to_string(), "s2".to_string()),
                ("LightNote/tasks.ndjson".to_string(), "s3".to_string()),
            ]),
            sizes: HashMap::from([
                ("Krono/note.md".to_string(), 10u64),
                ("LightNote/tasks.ndjson".to_string(), 20u64),
            ]),
        };
        let stripped = strip_remote_tree("Krono", tree);
        assert_eq!(stripped.hashes.len(), 2);
        assert_eq!(
            stripped.hashes.get("note.md").map(String::as_str),
            Some("s1")
        );
        assert_eq!(
            stripped.hashes.get("assets/img.png").map(String::as_str),
            Some("s2")
        );
        assert_eq!(stripped.sizes.len(), 1);
        assert_eq!(stripped.sizes.get("note.md"), Some(&10u64));
    }
}

#[cfg(test)]
mod commit_resp_tests {
    use super::GhCommitResp;

    #[test]
    fn accepts_github_and_gitea_commit_shapes() {
        let gh: GhCommitResp = serde_json::from_str(r#"{"sha":"a","tree":{"sha":"t1"}}"#).unwrap();
        assert_eq!(gh.tree_sha(), Some("t1"));

        let gitea: GhCommitResp = serde_json::from_str(
            r#"{"sha":"a","url":"u","commit":{"message":"m","tree":{"url":"tu","sha":"t2"}},"files":[]}"#,
        )
        .unwrap();
        assert_eq!(gitea.tree_sha(), Some("t2"));

        let broken: GhCommitResp = serde_json::from_str(r#"{"sha":"a"}"#).unwrap();
        assert_eq!(broken.tree_sha(), None);
    }
}
