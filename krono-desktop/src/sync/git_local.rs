use std::{
    collections::HashMap,
    path::Path,
    process::Command,
    sync::{Mutex, OnceLock},
};

/// Locate a usable git executable: PATH first, then common install locations
/// (including the git bundled with GitHub Desktop).
pub fn find_git_exe() -> Option<std::path::PathBuf> {
    if let Ok(out) = run_plain("git", &["--version"]) {
        if out.starts_with("git version") {
            return Some(std::path::PathBuf::from("git"));
        }
    }
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    for root in ["C:\\", "D:\\"] {
        candidates.push(
            std::path::PathBuf::from(root)
                .join("Program Files")
                .join("Git")
                .join("cmd")
                .join("git.exe"),
        );
        candidates.push(
            std::path::PathBuf::from(root)
                .join("Program Files")
                .join("GitHub")
                .join("GitHub Desktop")
                .join("resources")
                .join("app")
                .join("git")
                .join("cmd")
                .join("git.exe"),
        );
    }
    if let Ok(program_files) = std::env::var("ProgramFiles") {
        candidates.push(
            std::path::PathBuf::from(&program_files)
                .join("Git")
                .join("cmd")
                .join("git.exe"),
        );
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(
            std::path::PathBuf::from(&local)
                .join("Programs")
                .join("GitHub Desktop")
                .join("resources")
                .join("app")
                .join("git")
                .join("cmd")
                .join("git.exe"),
        );
        candidates.push(
            std::path::PathBuf::from(&local)
                .join("Programs")
                .join("Git")
                .join("cmd")
                .join("git.exe"),
        );
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let mut p = std::path::PathBuf::from(&profile);
        p.push("scoop");
        p.push("shims");
        p.push("git.exe");
        candidates.push(p);
    }
    candidates.into_iter().find(|c| c.is_file())
}

/// True when the vault directory (or one of its parents, standard git
/// behaviour) contains a `.git` entry (directory or file).
pub fn has_local_git_repo(vault_dir: &Path) -> bool {
    find_git_root(vault_dir).is_some()
}

/// The repository root for `dir`: the nearest ancestor containing `.git`
/// (winc/Krono vaults may live inside a larger repository, e.g. the vault
/// `local_game_data/Krono` inside repo `local_game_data`). `None` when the
/// directory itself is the repo root, or no `.git` exists above it.
pub fn find_git_root(dir: &Path) -> Option<std::path::PathBuf> {
    let mut current = dir.parent()?;
    loop {
        if current.join(".git").exists() {
            return Some(current.to_path_buf());
        }
        match current.parent() {
            Some(p) => current = p,
            None => return None,
        }
    }
}

/// Rewrite repo-root-relative paths (as emitted by `git status --porcelain`)
/// into paths relative to `work_dir`, so `git add`/`checkout` pathspecs
/// resolve correctly when the vault is a subdirectory of the repository.
/// Paths outside `work_dir` (e.g. a sibling project inside the same repo)
/// are prefixed with `../` segments.
fn to_workdir_paths(work_dir: &Path, paths: &[String]) -> Vec<String> {
    // Canonicalise both sides first: `work_dir` may be relative while
    // porcelain paths are repo-root-relative.
    let Ok(wd) = work_dir.canonicalize() else {
        return paths.to_vec();
    };
    let Some(root) = find_git_root(work_dir) else {
        return paths.to_vec();
    };
    let Ok(root) = root.canonicalize() else {
        return paths.to_vec();
    };
    if root == wd {
        return paths.to_vec();
    }
    // Work on plain strings: on Windows `canonicalize` yields a verbatim
    // path (`\\?\D:\…`) whose `components()` split is awkward to
    // re-join. Count depth component-wise, then build the pathspec by
    // string surgery so the result is always clean `../`-relative form.
    let wd_str = wd.to_string_lossy().replace('\\', "/");
    let root_str = root.to_string_lossy().replace('\\', "/");
    let wd_parts: Vec<&str> = wd_str.split('/').filter(|s| !s.is_empty()).collect();
    let root_parts: Vec<&str> = root_str.split('/').filter(|s| !s.is_empty()).collect();
    if wd_parts.len() <= root_parts.len() || !wd_parts.starts_with(&root_parts) {
        return paths.to_vec();
    }
    let depth = wd_parts.len() - root_parts.len();
    let up: String = "../".repeat(depth);
    // Input paths are repo-root-relative (GitChange::repo_path). git runs
    // with the vault directory as cwd, so:
    //  - paths under the vault  -> strip the vault prefix, use as-is;
    //  - paths outside the vault -> prefix with `../` * depth.
    let vault_pref: Vec<&str> = wd_parts[root_parts.len()..].to_vec();
    paths
        .iter()
        .map(|p| {
            let rel = p.replace('\\', "/");
            let rel_parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
            if !vault_pref.is_empty() && rel_parts.starts_with(&vault_pref) {
                // Inside the vault: vault-relative pathspec, resolved from cwd.
                rel_parts[vault_pref.len()..].join("/")
            } else {
                // Outside the vault: walk up from the vault to the repo root.
                format!("{up}{rel}")
            }
        })
        .collect()
}

fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let _ = cmd;
}

fn run_plain(prog: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(prog);
    cmd.args(args);
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Raw output console (winc's "Show git output"), capped at 500 lines.
fn output_console() -> &'static Mutex<Vec<String>> {
    static CONSOLE: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    CONSOLE.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn console_lines() -> Vec<String> {
    output_console().lock().map(|v| v.clone()).unwrap_or_default()
}

pub fn clear_console() {
    if let Ok(mut v) = output_console().lock() {
        v.clear();
    }
}

fn push_console(line: String) {
    if let Ok(mut v) = output_console().lock() {
        v.push(line);
        if v.len() > 500 {
            let drop = v.len() - 500;
            v.drain(..drop);
        }
    }
}

/// Run a git command inside `work_dir`, returning trimmed stdout or a readable error.
pub fn run_git(work_dir: &Path, args: &[&str]) -> Result<String, String> {
    let git = find_git_exe().ok_or_else(|| "git_not_found".to_string())?;
    let mut cmd = Command::new(&git);
    cmd.args(args)
        .current_dir(work_dir)
        // Never block waiting for an interactive username/password prompt;
        // if credentials are missing, git fails fast and the UI shows an error.
        .env("GIT_TERMINAL_PROMPT", "0");
    hide_window(&mut cmd);
    let out = cmd.output();
    let (stdout, stderr, ok) = match out {
        Ok(o) => (
            // trim_end, NOT trim: `git status --porcelain` encodes the
            // worktree status in a LEADING space of each line, and trim()
            // would eat it from the first line, shifting its pathspec by
            // one byte ("M Foo" -> path "oo Foo" sliced at [3..]).
            String::from_utf8_lossy(&o.stdout).trim_end().to_string(),
            String::from_utf8_lossy(&o.stderr).trim().to_string(),
            o.status.success(),
        ),
        Err(e) => (String::new(), format!("git_spawn_failed: {e}"), false),
    };
    let joined = args.join(" ");
    if ok {
        push_console(format!("$ git {joined}\n{stdout}"));
        Ok(stdout)
    } else {
        push_console(format!("$ git {joined}\n{stderr}\n[exit error]"));
        let base = if stderr.is_empty() { stdout } else { stderr };
        if base.is_empty() {
            Err("git_failed_exit".to_string())
        } else {
            Err(base)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GitRepoStatus {
    pub branch: Option<String>,
    pub head_short: Option<String>,
    pub remote: Option<String>,
    /// Commits ahead / behind the upstream branch.
    pub ahead: usize,
    pub behind: usize,
    /// Tracked changes (index + worktree vs HEAD), winc-style "Changes" group.
    pub changes: Vec<GitChange>,
    /// Untracked files, winc-style "Untracked files" group.
    pub untracked: Vec<GitChange>,
    /// path -> (added_lines, deleted_lines) from `git diff --numstat HEAD`.
    pub numstat: HashMap<String, (usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitChange {
    /// Porcelain XY status codes, e.g. " M", "??", "A ".
    pub codes: String,
    /// Display path: vault-relative when the vault is a subdirectory of
    /// the repository, otherwise repo-root-relative.
    pub path: String,
    /// Raw porcelain path, always repo-root-relative. Used to build
    /// pathspecs for add/checkout/clean regardless of display form.
    pub repo_path: String,
}

impl GitChange {
    /// Single-letter status badge like winc (M / U / A / D / R / C).
    pub fn status_letter(&self) -> &'static str {
        let x = self.codes.chars().next().unwrap_or(' ');
        let y = self.codes.chars().nth(1).unwrap_or(' ');
        match (x, y) {
            ('?', '?') => "U",
            ('!', _) => "!",
            (_, 'D') | ('D', _) => "D",
            ('R', _) => "R",
            ('U', _) | (_, 'U') => "C",
            (_, 'M') | ('M', _) => "M",
            ('A', _) => "A",
            ('C', _) => "C",
            _ => "M",
        }
    }

    #[allow(dead_code)]
    pub fn kind_label(&self) -> &'static str {
        match self.status_letter() {
            "U" => "untracked",
            "D" => "deleted",
            "R" => "renamed",
            "C" => "conflict",
            "A" => "added",
            _ => "modified",
        }
    }
}

pub fn collect_status(work_dir: &Path) -> Result<GitRepoStatus, String> {
    let branch = run_git(work_dir, &["rev-parse", "--abbrev-ref", "HEAD"]).ok();
    let head_short = run_git(work_dir, &["rev-parse", "--short", "HEAD"]).ok();
    let remote = run_git(work_dir, &["remote", "get-url", "origin"]).ok();
    let upstream = run_git(
        work_dir,
        &["rev-list", "--left-right", "--count", "HEAD...@{u}"],
    )
    .ok();
    let (ahead, behind) = match upstream {
        Some(s) => {
            let mut cols = s.split_whitespace();
            let a = cols.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let b = cols.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            (a, b)
        }
        None => (0, 0),
    };
    let porcelain = run_git(
        work_dir,
        &[
            "-c",
            "core.quotepath=false",
            "status",
            "--porcelain",
            "--untracked-files=all",
        ],
    )?;
    // When the vault is a subdirectory of the repository, porcelain paths
    // are repo-root-relative; keep only those under the vault and rewrite
    // them relative to it, so add/discard pathspecs resolve from the cwd.
    let git_root = find_git_root(work_dir);
    let prefix = match &git_root {
        Some(root) => {
            // Compare canonicalised paths: `work_dir` may be relative while
            // the porcelain paths are repo-root-relative.
            let root_c = root.canonicalize().ok();
            let wd_c = work_dir.canonicalize().ok();
            match (root_c, wd_c) {
                (Some(r), Some(w)) if r != w => {
                    let rel = w.strip_prefix(&r).unwrap_or(r.as_path());
                    let mut s = String::new();
                    for comp in rel.components() {
                        use std::path::Component::*;
                        if let Normal(c) = comp {
                            if !s.is_empty() {
                                s.push('/');
                            }
                            s.push_str(&c.display().to_string());
                        }
                    }
                    if s.is_empty() {
                        None
                    } else {
                        // Trailing slash so `strip_prefix` on porcelain
                        // paths ("Krono/daily/…") yields a vault-relative
                        // path without a leading "/" separator.
                        s.push('/');
                        Some(s)
                    }
                }
                _ => None,
            }
        }
        None => None,
    };
    let mut changes = Vec::new();
    let mut untracked = Vec::new();
    for line in porcelain.lines() {
        if line.len() < 4 {
            continue;
        }
        let codes = line[..2].to_string();
        let mut path = line[3..].to_string();
        let repo_path = path.clone();
        // Strip the quoted destination of renames: "old -> new"
        if let Some(pos) = path.find(" -> ") {
            path = path[pos + 4..].trim_matches('"').to_string();
        }
        // Filter/rewrite untracked files outside the vault directory.
        if codes == "??" {
            match &prefix {
                Some(pref) => match path.strip_prefix(pref.as_str()) {
                    Some(rest) if !rest.is_empty() => path = rest.to_string(),
                    _ => continue,
                },
                None => {}
            }
        }
        let change = GitChange {
            codes,
            path,
            repo_path,
        };
        if change.codes == "??" {
            untracked.push(change);
        } else {
            changes.push(change);
        }
    }
    changes.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    untracked.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    let numstat = run_git(work_dir, &["-c", "core.quotepath=false", "diff", "--numstat", "HEAD"])
        .unwrap_or_default();
    let mut stat_map: HashMap<String, (usize, usize)> = HashMap::new();
    for line in numstat.lines() {
        let mut cols = line.split('\t');
        let (Some(adds), Some(dels), Some(path)) = (cols.next(), cols.next(), cols.next()) else {
            continue;
        };
        let adds = adds.parse().unwrap_or(0);
        let dels = dels.parse().unwrap_or(0);
        stat_map.insert(path.trim_matches('"').to_string(), (adds, dels));
    }
    Ok(GitRepoStatus {
        branch,
        head_short,
        remote: remote.filter(|s| !s.is_empty()),
        ahead,
        behind,
        changes,
        untracked,
        numstat: stat_map,
    })
}

/// `git add -- <paths>` then `git commit`. Returns the number of staged files.
pub fn commit_paths(
    work_dir: &Path,
    paths: &[String],
    message: &str,
    amend: bool,
) -> Result<usize, String> {
    if paths.is_empty() {
        return Ok(0);
    }
    // `git add -A --` also picks up deletions; plain add covers untracked too.
    // Status paths are repo-root-relative; rewrite them relative to the
    // vault directory in case the repo root is above it.
    let resolved = to_workdir_paths(work_dir, paths);
    // `-f`: a path already tracked but covered by .gitignore is otherwise
    // silently skipped by `git add`, leaving the panel stuck showing it.
    let mut args: Vec<&str> = vec!["add", "-f", "-A", "--"];
    for p in &resolved {
        args.push(p);
    }
    run_git(work_dir, &args)?;
    let mut cargs: Vec<&str> = vec!["commit", "-m", message];
    if amend {
        cargs.push("--amend");
    }
    run_git(work_dir, &cargs)?;
    Ok(paths.len())
}

/// `git add -A` followed by `git commit -m message`. Returns the number of committed files.
pub fn commit_all(work_dir: &Path, message: &str) -> Result<usize, String> {
    // `-f`: tracked-but-ignored files (e.g. legacy .krono entries) must be
    // stageable, otherwise `git add -A` skips them silently.
    run_git(work_dir, &["add", "-f", "-A"])?;
    let before = run_git(work_dir, &["rev-parse", "HEAD"]).unwrap_or_default();
    run_git(work_dir, &["commit", "-m", message, "--quiet"])?;
    let after = run_git(work_dir, &["rev-parse", "HEAD"]).unwrap_or_default();
    if before != after {
        let count = run_git(
            work_dir,
            &["show", "--name-only", "--pretty=format:", "HEAD"],
        )
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
        Ok(count)
    } else {
        Ok(0)
    }
}

pub fn fetch(work_dir: &Path) -> Result<String, String> {
    run_git(work_dir, &["fetch", "--all", "--prune"])
}

pub fn pull_rebase(work_dir: &Path) -> Result<String, String> {
    run_git(
        work_dir,
        &[
            "-c",
            "rebase.autoStash=true",
            "pull",
            "--rebase",
            "--autostash",
            "origin",
            "HEAD",
        ],
    )
}

pub fn push(work_dir: &Path) -> Result<String, String> {
    run_git(work_dir, &["push"])
}

pub fn has_remote(work_dir: &Path) -> bool {
    run_git(work_dir, &["remote"])
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}

// ── winc-parity operations ──────────────────────────────────────────────

pub fn stash_push(work_dir: &Path, message: &str) -> Result<String, String> {
    run_git(work_dir, &["stash", "push", "-m", message])
}

pub fn stash_list(work_dir: &Path) -> Result<String, String> {
    run_git(work_dir, &["stash", "list"])
}

pub fn stash_apply(work_dir: &Path, index: usize, pop: bool) -> Result<String, String> {
    let slot = format!("stash@{{{index}}}");
    if pop {
        run_git(work_dir, &["stash", "pop", &slot])
    } else {
        run_git(work_dir, &["stash", "apply", &slot])
    }
}

pub fn stash_drop(work_dir: &Path, index: usize) -> Result<String, String> {
    let slot = format!("stash@{{{index}}}");
    run_git(work_dir, &["stash", "drop", &slot])
}

#[derive(Clone, Debug)]
pub struct BranchInfo {
    pub name: String,
    pub current: bool,
}

pub fn list_branches(work_dir: &Path) -> Result<Vec<BranchInfo>, String> {
    let out = run_git(
        work_dir,
        &[
            "-c",
            "core.quotepath=false",
            "branch",
            "--no-color",
            "-vv",
            "--format=%(refname:short)\t%(HEAD)",
        ],
    )?;
    Ok(out
        .lines()
        .filter_map(|line| {
            let mut cols = line.split('\t');
            let name = cols.next()?.trim().to_string();
            let head = cols.next().unwrap_or("").trim() == "*";
            Some(BranchInfo { name, current: head })
        })
        .collect())
}

pub fn checkout(work_dir: &Path, branch: &str) -> Result<String, String> {
    run_git(work_dir, &["checkout", branch])
}

pub fn create_branch(work_dir: &Path, name: &str) -> Result<String, String> {
    run_git(work_dir, &["checkout", "-b", name])
}

pub fn delete_branch(work_dir: &Path, name: &str, force: bool) -> Result<String, String> {
    if force {
        run_git(work_dir, &["branch", "-D", name])
    } else {
        run_git(work_dir, &["branch", "-d", name])
    }
}

pub fn list_tags(work_dir: &Path) -> Result<String, String> {
    run_git(work_dir, &["tag", "--sort=-creatordate"])
}

pub fn list_remotes(work_dir: &Path) -> Result<String, String> {
    run_git(work_dir, &["remote", "-v"])
}

pub fn log(work_dir: &Path, limit: usize) -> Result<String, String> {
    let n_str = format!("--max-count={limit}");
    run_git(
        work_dir,
        &[
            "-c",
            "core.quotepath=false",
            "log",
            "--graph",
            "--decorate",
            "--date=short",
            &n_str,
            "--pretty=format:%C(muted)%h%C(reset) %ad %s%C(auto) %d%C(auto)",
        ],
    )
}

/// Full auto cycle: commit pending changes, then pull --rebase and push.
/// Returns (committed_files, pull_msg, push_msg).
pub fn auto_sync_cycle(work_dir: &Path, message: &str) -> Result<(usize, String, String), String> {
    let committed = commit_all(work_dir, message)?;
    let remote = has_remote(work_dir);
    let pull = if remote {
        pull_rebase(work_dir).unwrap_or_default()
    } else {
        String::new()
    };
    let push_out = if remote {
        push(work_dir).unwrap_or_default()
    } else {
        String::new()
    };
    Ok((committed, pull, push_out))
}


/// winc menu parity: pull from a specific remote/branch (merge, like winc's
/// "Pull from…" dialog default action).
pub fn pull_from(work_dir: &Path, remote: &str, branch: &str) -> Result<String, String> {
    run_git(
        work_dir,
        &[
            "-c",
            "rebase.autoStash=true",
            "pull",
            "--no-rebase",
            "--autostash",
            remote,
            branch,
        ],
    )
}

/// winc menu parity: push the current branch to a specific remote.
pub fn push_to(work_dir: &Path, remote: &str, branch: &str) -> Result<String, String> {
    run_git(work_dir, &["push", remote, branch])
}

/// winc menu parity: fetch updates from one remote without touching branches.
pub fn fetch_remote(work_dir: &Path, remote: &str) -> Result<String, String> {
    run_git(work_dir, &["fetch", remote])
}

/// Names of configured remotes (`git remote`).
pub fn remote_names(work_dir: &Path) -> Vec<String> {
    run_git(work_dir, &["remote"])
        .map(|s| {
            s.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// winc menu parity: `git remote add <name> <url>`.
pub fn remote_add(work_dir: &Path, name: &str, url: &str) -> Result<String, String> {
    run_git(work_dir, &["remote", "add", name, url])
}

/// winc menu parity: `git remote remove <name>`.
pub fn remote_remove(work_dir: &Path, name: &str) -> Result<String, String> {
    run_git(work_dir, &["remote", "remove", name])
}

/// winc menu parity: discard changes. `paths` empty + `all` = discard everything
/// (checkout tracked + clean untracked); otherwise restore/clean the given paths.
pub fn discard(work_dir: &Path, paths: &[String], all: bool) -> Result<String, String> {
    if all {
        let mut msgs = Vec::new();
        match run_git(work_dir, &["checkout", "--", ":/"]) {
            Ok(s) => msgs.push(s),
            Err(e) => msgs.push(e),
        }
        match run_git(work_dir, &["clean", "-fd"]) {
            Ok(s) => msgs.push(s),
            Err(e) => msgs.push(e),
        }
        return Ok(msgs.join("\n"));
    }
    if paths.is_empty() {
        return Ok(String::new());
    }
    let resolved = to_workdir_paths(work_dir, paths);
    let mut args: Vec<&str> = vec!["checkout", "--"];
    for p in &resolved {
        args.push(p);
    }
    run_git(work_dir, &args)
}

// ---------------------------------------------------------------------------
// Enclosing-repository detection (no git CLI required)
// ---------------------------------------------------------------------------

/// Local git repository context for the repository enclosing `vault_dir`.
/// The vault itself may be the repository root (`prefix` empty) or live in a
/// subdirectory of a larger repository (e.g. `local_game_data/Krono` inside
/// repo `local_game_data`), in which case `prefix` is the repo-relative
/// directory of the vault.
pub struct LocalGitContext {
    /// Repo root; currently only used for prefix computation but kept for
    /// callers that need the enclosing repository location.
    #[allow(dead_code)]
    pub repo_root: std::path::PathBuf,
    /// URL of the `origin` remote (or the first configured remote);
    /// empty when the repository has no remote.
    pub remote_url: String,
    /// Current branch parsed from `HEAD`; `None` when detached.
    pub branch: Option<String>,
    /// Repo-relative slash path of the vault, never ending with `/`.
    pub prefix: String,
}

/// Detect the git repository enclosing `vault_dir` by reading `.git` metadata
/// directly (no git executable needed). Returns `None` when no `.git` exists
/// at or above `vault_dir`.
pub fn detect_local_git_context(vault_dir: &Path) -> Option<LocalGitContext> {
    let (gitdir, repo_root) = find_git_dir_with_root(vault_dir)?;
    let config = std::fs::read_to_string(gitdir.join("config")).unwrap_or_default();
    let remote_url = parse_git_config_remote_url(&config);
    let branch = std::fs::read_to_string(gitdir.join("HEAD"))
        .ok()
        .and_then(|head| {
            head.trim()
                .strip_prefix("ref: refs/heads/")
                .map(str::trim)
                .filter(|b| !b.is_empty())
                .map(str::to_string)
        });
    let prefix = relative_subdir(&repo_root, vault_dir);
    Some(LocalGitContext {
        repo_root,
        remote_url,
        branch,
        prefix,
    })
}

/// Locate the `.git` entry at or above `dir`. Handles both a `.git` directory
/// and a `.git` *file* (worktrees/submodules point at the real gitdir).
/// Returns `(gitdir, repo_root)`.
fn find_git_dir_with_root(dir: &Path) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    let mut current = dir.to_path_buf();
    loop {
        let dot_git = current.join(".git");
        if dot_git.is_dir() {
            return Some((dot_git, current));
        }
        if dot_git.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&dot_git) {
                if let Some(target) = raw.trim().strip_prefix("gitdir:") {
                    let target = target.trim();
                    if !target.is_empty() {
                        let gitdir = {
                            let p = Path::new(target);
                            if p.is_absolute() {
                                p.to_path_buf()
                            } else {
                                current.join(p)
                            }
                        };
                        if gitdir.is_dir() {
                            return Some((gitdir, current));
                        }
                    }
                }
            }
        }
        current = current.parent()?.to_path_buf();
    }
}

/// Minimal `.git/config` reader: returns the `origin` remote URL, falling
/// back to the first `[remote "*"]` URL. Empty string when none exists.
fn parse_git_config_remote_url(config_text: &str) -> String {
    let mut section = String::new();
    let mut first: Option<String> = None;
    let mut origin: Option<String> = None;
    for raw in config_text.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix('[') {
            section = rest.trim_end_matches(']').trim().to_ascii_lowercase();
            continue;
        }
        if line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some(value) = git_config_key_value(line, "url") else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        if section.starts_with("remote ") || section.starts_with("remote\t") {
            if section.ends_with("origin\"") {
                origin = Some(value);
            } else if first.is_none() {
                first = Some(value);
            }
        }
    }
    origin.or(first).unwrap_or_default()
}

/// Extract `key = value` (or `key\tvalue`) from one `.git/config` line.
fn git_config_key_value(line: &str, key: &str) -> Option<String> {
    let rest = line.strip_prefix(key)?;
    let mut rest = rest.trim_start();
    if let Some(after) = rest.strip_prefix('=') {
        rest = after.trim_start();
    } else if rest.starts_with([' ', '\t']) {
        rest = rest.trim_start();
    } else {
        return None;
    }
    Some(rest.trim().trim_matches('"').to_string())
}

/// Repo-relative slash path of `dir` under `root`; empty when `dir` is the
/// root itself or not below it. Comparison is case-insensitive on Windows.
fn relative_subdir(root: &Path, dir: &Path) -> String {
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let root_c = canon(root);
    let dir_c = canon(dir);
    let lowered = parts_of(dir_c.clone(), true);
    let original = parts_of(dir_c, false);
    let root_parts = parts_of(root_c, true);
    if root_parts.is_empty()
        || lowered.len() < root_parts.len()
        || lowered[..root_parts.len()] != root_parts[..]
    {
        return String::new();
    }
    original[root_parts.len()..].join("/")
}

fn parts_of(path: std::path::PathBuf, lower: bool) -> Vec<String> {
    path.components()
        .map(|c| {
            let s = c.as_os_str().to_string_lossy().to_string();
            if lower {
                s.to_lowercase()
            } else {
                s
            }
        })
        .collect()
}

/// Repo-relative directory of the vault for path mapping against `repo_input`,
/// but only when the enclosing repository's remote actually points at the
/// configured sync repository (host + owner + repo must match). Returns an
/// empty string for the common vault-is-root case, when there is no enclosing
/// repository, or when the remotes differ.
pub fn resolve_repo_prefix(vault_dir: &Path, repo_input: &str) -> String {
    let configured = match crate::sync::git_host::parse_git_host(repo_input) {
        Some(host) => host,
        None => return String::new(),
    };
    let Some(ctx) = detect_local_git_context(vault_dir) else {
        return String::new();
    };
    if ctx.prefix.is_empty() {
        return String::new();
    }
    match crate::sync::git_host::parse_git_host(&ctx.remote_url) {
        Some(remote) if remote.api_base.eq_ignore_ascii_case(&configured.api_base) => ctx.prefix,
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------------
// .gitignore management for the vault and its enclosing repository
// ---------------------------------------------------------------------------

/// Directories that must never reach a git commit: the Krono internal store
/// and the trash. The sync engine already skips them; this keeps local `git`
/// commits consistent.
pub const GITIGNORE_ENTRIES: [&str; 2] = [".krono/", ".trash/"];

/// Ensure the vault directory has a `.gitignore` covering [`GITIGNORE_ENTRIES`],
/// and do the same in the enclosing repository root when it differs from the
/// vault (the nearest ancestor containing `.git` or `.github`). When no such
/// ancestor exists up to the filesystem root, no second file is created.
/// Missing entries are appended; existing lines are preserved untouched.
pub fn ensure_gitignore_files(vault_dir: &Path) {
    ensure_gitignore_in(vault_dir);
    if let Some(root) = find_repo_marker_root(vault_dir) {
        let same = std::fs::canonicalize(&root)
            .ok()
            .zip(std::fs::canonicalize(vault_dir).ok())
            .is_some_and(|(a, b)| a == b);
        if !same {
            ensure_gitignore_in(&root);
        }
    }
}

/// Append missing [`GITIGNORE_ENTRIES`] lines to `dir/.gitignore`, creating
/// the file (and directory) when absent. Silent on failure: startup must not
/// break because a folder is read-only.
fn ensure_gitignore_in(dir: &Path) {
    let path = dir.join(".gitignore");
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let missing: Vec<&str> = GITIGNORE_ENTRIES
        .iter()
        .copied()
        .filter(|entry| !gitignore_covers(&existing, entry))
        .collect();
    if missing.is_empty() {
        return;
    }
    let mut content = existing;
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    for entry in &missing {
        content.push_str(entry);
        content.push('\n');
    }
    if std::fs::create_dir_all(dir).is_ok() {
        let _ = std::fs::write(&path, content);
    }
}

/// True when `content` already ignores `entry` (any of `.krono`, `.krono/`,
/// `/.krono/`, `/.krono` spellings; comments and blank lines skipped).
fn gitignore_covers(content: &str, entry: &str) -> bool {
    let want = entry.trim_end_matches('/');
    content.lines().any(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return false;
        }
        let line = line.strip_prefix('/').unwrap_or(line);
        let line = line.trim_end_matches('/');
        line.eq_ignore_ascii_case(want)
    })
}

/// The nearest directory at or above `dir` that looks like a repository
/// root: contains `.git` or `.github`. `None` when neither exists anywhere
/// up to the filesystem root.
fn find_repo_marker_root(dir: &Path) -> Option<std::path::PathBuf> {
    let mut current = dir.to_path_buf();
    loop {
        if current.join(".git").exists() || current.join(".github").exists() {
            return Some(current);
        }
        current = current.parent()?.to_path_buf();
    }
}

#[cfg(test)]
mod local_context_tests {
    use super::*;

    fn write(path: &std::path::Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn parses_remote_urls_preferring_origin() {
        let config = "[core]\n\trepositoryformatversion = 0\n\
                      [remote \"other\"]\n\turl = https://example.com/a/b.git\n\
                      [remote \"origin\"]\n\turl = http://175.178.7.193:3456/hy/local_game_data.git\n\
                      [branch \"main\"]\n\tremote = origin\n";
        assert_eq!(
            parse_git_config_remote_url(config),
            "http://175.178.7.193:3456/hy/local_game_data.git"
        );
        let no_origin = "[remote \"upstream\"]\n\turl = git@gitlab.com:group/proj.git\n";
        assert_eq!(
            parse_git_config_remote_url(no_origin),
            "git@gitlab.com:group/proj.git"
        );
        assert_eq!(parse_git_config_remote_url("[core]\n\tpathed = 1\n"), "");
    }

    #[test]
    fn detects_enclosing_repo_and_subdirectory_prefix() {
        let dir = std::env::temp_dir().join(format!("krono_git_ctx_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let vault = dir.join("local_game_data").join("Krono");
        write(
            &dir.join("local_game_data").join(".git").join("config"),
            "[remote \"origin\"]\n\turl = http://175.178.7.193:3456/hy/local_game_data.git\n",
        );
        write(
            &dir.join("local_game_data").join(".git").join("HEAD"),
            "ref: refs/heads/main\n",
        );
        write(&vault.join("note.md"), "# hi\n");

        let ctx = detect_local_git_context(&vault).expect("context");
        assert_eq!(ctx.prefix, "Krono");
        assert_eq!(ctx.branch.as_deref(), Some("main"));
        assert_eq!(
            ctx.remote_url,
            "http://175.178.7.193:3456/hy/local_game_data.git"
        );
        let root_ctx = detect_local_git_context(&dir.join("local_game_data")).unwrap();
        assert!(root_ctx.prefix.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repo_prefix_requires_remote_match() {
        let dir = std::env::temp_dir().join(format!("krono_git_prefix_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let vault = dir.join("repo").join("vault");
        write(
            &dir.join("repo").join(".git").join("config"),
            "[remote \"origin\"]\n\turl = https://gitea.example.com/hy/data.git\n",
        );
        write(&vault.join("a.md"), "x\n");

        assert_eq!(
            resolve_repo_prefix(&vault, "https://gitea.example.com/hy/data.git"),
            "vault"
        );
        assert_eq!(
            resolve_repo_prefix(&vault, "gitea.example.com/hy/data"),
            "vault"
        );
        assert!(resolve_repo_prefix(&vault, "someone/else").is_empty());
        assert!(resolve_repo_prefix(&vault, "https://github.com/hy/other.git").is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gitignore_covers_matches_common_spellings() {
        assert!(gitignore_covers(".krono/\n", ".krono/"));
        assert!(gitignore_covers("/.krono\n", ".krono/"));
        assert!(gitignore_covers("# comment\n.kRONO/\n", ".krono/"));
        assert!(!gitignore_covers("*.log\nnotes/\n", ".krono/"));
        assert!(!gitignore_covers("", ".trash/"));
    }

    #[test]
    fn ensure_gitignore_creates_completes_and_is_idempotent() {
        let dir = std::env::temp_dir().join(format!("krono_gitignore_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Creates the file with both entries.
        ensure_gitignore_in(&dir);
        let content = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert!(gitignore_covers(&content, ".krono/"));
        assert!(gitignore_covers(&content, ".trash/"));

        // Idempotent: no duplicates on a second run.
        ensure_gitignore_in(&dir);
        let content2 = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert_eq!(content, content2);

        // Completes a partial file, preserving existing lines.
        let dir2 = std::env::temp_dir().join(format!("krono_gitignore2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir2);
        std::fs::create_dir_all(&dir2).unwrap();
        std::fs::write(dir2.join(".gitignore"), "*.log\n.trash").unwrap();
        ensure_gitignore_in(&dir2);
        let content3 = std::fs::read_to_string(dir2.join(".gitignore")).unwrap();
        assert!(content3.starts_with("*.log\n.trash\n"));
        assert!(gitignore_covers(&content3, ".krono/"));

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    #[test]
    fn repo_marker_root_accepts_github_dir_and_stops_at_none() {
        let dir = std::env::temp_dir().join(format!("krono_marker_root_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let vault = dir.join("a").join("b");
        std::fs::create_dir_all(vault.join(".github")).unwrap();

        // The vault itself has `.github` -> it is its own repo root.
        assert_eq!(find_repo_marker_root(&vault).as_deref(), Some(vault.as_path()));

        // An ancestor with `.git` wins over nothing; nothing above -> None.
        let dir2 = std::env::temp_dir().join(format!("krono_marker_root2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir2);
        let vault2 = dir2.join("x").join("vault");
        std::fs::create_dir_all(vault2.join("sub")).unwrap();
        assert_eq!(find_repo_marker_root(&vault2), None);
        std::fs::create_dir_all(dir2.join("x").join(".git")).unwrap();
        assert_eq!(
            find_repo_marker_root(&vault2).as_deref(),
            Some(dir2.join("x").as_path())
        );

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }
}
