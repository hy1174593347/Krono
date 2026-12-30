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
