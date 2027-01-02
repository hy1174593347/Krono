//! 同步计划：本地与远端哈希对比，生成上传/下载/冲突清单。（AI 补充的中文注释）
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
/// 枚举：同步 Op。
pub enum SyncOp {
    Push(String),
    Pull { path: String, remote_sha: String },
    DeleteLocal(String),
    DeleteRemote(String),
    Conflict { path: String, remote_sha: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// 结构体：同步 Plan。
pub struct SyncPlan {
    pub ops: Vec<SyncOp>,
    pub unchanged: HashMap<String, String>,
}

/// Deterministic 3-way sync planner across (base_sha, local_sha, remote_sha).
pub fn plan_sync(
    base: &HashMap<String, String>,
    local: &HashMap<String, String>,
    remote: &HashMap<String, String>,
) -> SyncPlan {
    let mut all_paths = BTreeSet::new();
    for k in base.keys().chain(local.keys()).chain(remote.keys()) {
        all_paths.insert(k.clone());
    }

    let mut plan = SyncPlan::default();

    for path in all_paths {
        let b = base.get(&path).map(String::as_str);
        let l = local.get(&path).map(String::as_str);
        let r = remote.get(&path).map(String::as_str);

        match (l, r) {
            (Some(l_sha), Some(r_sha)) => {
                if l_sha == r_sha {
                    plan.unchanged.insert(path, l_sha.to_string());
                } else if b == Some(r_sha) {
                    plan.ops.push(SyncOp::Push(path));
                } else if b == Some(l_sha) {
                    plan.ops.push(SyncOp::Pull {
                        path,
                        remote_sha: r_sha.to_string(),
                    });
                } else {
                    plan.ops.push(SyncOp::Conflict {
                        path,
                        remote_sha: r_sha.to_string(),
                    });
                }
            }
            (Some(l_sha), None) => {
                if b == Some(l_sha) {
                    plan.ops.push(SyncOp::DeleteLocal(path));
                } else {
                    // Either new locally (b == None) or modified locally while remote deleted (b != l)
                    plan.ops.push(SyncOp::Push(path));
                }
            }
            (None, Some(r_sha)) => {
                if b == Some(r_sha) {
                    plan.ops.push(SyncOp::DeleteRemote(path));
                } else {
                    // Either new remotely (b == None) or modified remotely while local deleted (b != r)
                    plan.ops.push(SyncOp::Pull {
                        path,
                        remote_sha: r_sha.to_string(),
                    });
                }
            }
            (None, None) => {
                // Deleted on both sides: omit from unchanged/new_base.
            }
        }
    }

    plan
}

/// Counts local changes (new, modified, deleted files) relative to the last synced `base` hashes.
pub fn count_local_changes(
    base: &HashMap<String, String>,
    local: &HashMap<String, String>,
) -> usize {
    let mut changes = 0usize;
    for (path, l_sha) in local {
        if base.get(path) != Some(l_sha) {
            changes += 1;
        }
    }
    for path in base.keys() {
        if !local.contains_key(path) {
            changes += 1;
        }
    }
    changes
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// 结构体：Transfer Optimization。
pub struct TransferOptimization {
    /// `Push(path)` -> existing remote blob SHA-1 that can be reused directly in `POST /git/trees` without uploading.
    pub reusable_push_shas: HashMap<String, String>,
    /// `Pull { path, remote_sha }` -> existing local path with identical SHA-1 that can be copied/staged locally without downloading.
    pub local_copy_pulls: HashMap<String, String>,
}

/// Detects renames/duplicates so identical blobs are neither re-uploaded nor re-downloaded.
pub fn optimize_plan_transfers(
    plan: &SyncPlan,
    local: &HashMap<String, String>,
    remote: &HashMap<String, String>,
) -> TransferOptimization {
    let remote_shas: HashSet<&str> = remote.values().map(String::as_str).collect();
    let mut local_by_sha: HashMap<&str, &str> = HashMap::with_capacity(local.len());
    for (path, sha) in local {
        local_by_sha
            .entry(sha.as_str())
            .and_modify(|existing| {
                if path.as_str() < *existing {
                    *existing = path.as_str();
                }
            })
            .or_insert(path.as_str());
    }

    let mut out = TransferOptimization::default();
    for op in &plan.ops {
        match op {
            SyncOp::Push(path) => {
                if let Some(sha) = local.get(path) {
                    if remote_shas.contains(sha.as_str()) {
                        out.reusable_push_shas.insert(path.clone(), sha.clone());
                    }
                }
            }
            SyncOp::Pull { path, remote_sha } => {
                if let Some(&src_path) = local_by_sha.get(remote_sha.as_str()) {
                    if src_path != path.as_str() {
                        out.local_copy_pulls
                            .insert(path.clone(), src_path.to_string());
                    }
                }
            }
            SyncOp::DeleteLocal(_) | SyncOp::DeleteRemote(_) | SyncOp::Conflict { .. } => {}
        }
    }
    out
}

#[cfg(test)]
#[path = "../tests/unit/krono_core__sync_plan__tests.rs"]
mod tests;
