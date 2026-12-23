use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug)]
pub struct FileItem {
    pub path: String,
    pub status: char,
    pub section: FileSection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileSection {
    Conflicted,
    Staged,
    Unstaged,
    Untracked,
}

#[derive(Clone, Debug, Default)]
pub struct RepoStatus {
    pub repo_root: String,
    pub repo_name: String,
    pub branch: String,
    pub upstream: String,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<FileItem>,
    pub unstaged: Vec<FileItem>,
    pub untracked: Vec<FileItem>,
    pub conflicted: Vec<FileItem>,
    pub origin_url: String,
    pub is_github: bool,
    pub is_ssh: bool,
    pub in_progress: String,
    pub stash_count: usize,
}

impl RepoStatus {
    pub fn total_changes(&self, include_untracked: bool) -> usize {
        self.staged.len()
            + self.unstaged.len()
            + self.conflicted.len()
            + if include_untracked { self.untracked.len() } else { 0 }
    }
}

#[derive(Clone, Debug)]
pub struct BranchInfo {
    pub name: String,
    pub current: bool,
    #[allow(dead_code)]
    pub upstream: String,
}

#[derive(Clone, Debug)]
pub struct CommitInfo {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub rel: String,
    pub subject: String,
    pub files: Vec<CommitFile>,
}

#[derive(Clone, Debug)]
pub struct CommitFile {
    pub status: char,
    pub path: String,
    #[allow(dead_code)]
    pub old_path: Option<String>,
}

#[derive(Clone, Debug)]
pub struct StashInfo {
    pub reference: String,
    #[allow(dead_code)]
    pub rel: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct OpResult {
    pub ok: bool,
    pub message: String,
    pub auth_error: bool,
}

impl OpResult {
    pub fn ok(msg: impl Into<String>) -> Self {
        Self { ok: true, message: msg.into(), auth_error: false }
    }
    pub fn err(msg: impl Into<String>, auth_error: bool) -> Self {
        Self { ok: false, message: msg.into(), auth_error }
    }
}

pub fn find_git_exe() -> String {
    for candidate in [
        r"C:\Program Files\Git\cmd\git.exe",
        r"C:\Program Files\Git\bin\git.exe",
        r"C:\Program Files (x86)\Git\cmd\git.exe",
    ] {
        if Path::new(candidate).is_file() {
            return candidate.to_string();
        }
    }
    "git".to_string()
}

pub fn run_git(args: &[&str], cwd: Option<&str>) -> std::io::Result<std::process::Output> {
    let mut cmd = Command::new(find_git_exe());
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.output()
}

fn to_op(res: std::io::Result<std::process::Output>, ok_msg: &str) -> OpResult {
    match res {
        Ok(out) => {
            if out.status.success() {
                OpResult::ok(ok_msg)
            } else {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let msg = if !err.is_empty() { err } else if !stdout.is_empty() { stdout } else { "Git command failed.".into() };
                let low = msg.to_ascii_lowercase();
                let auth_err = [
                    "authentication failed",
                    "could not read username",
                    "could not read password",
                    "permission denied",
                    "terminal prompts disabled",
                    "401",
                    "403",
                    "repository not found",
                ]
                .iter()
                .any(|k| low.contains(k));
                OpResult::err(msg, auth_err)
            }
        }
        Err(e) => OpResult::err(e.to_string(), false),
    }
}

pub fn find_repo_root(path: &str) -> Option<String> {
    let p = Path::new(path);
    if !p.exists() {
        return None;
    }
    let start = if p.is_file() { p.parent()? } else { p };
    for dir in start.ancestors() {
        if dir.join(".git").exists() {
            return Some(dir.to_string_lossy().to_string());
        }
    }
    None
}

fn detect_in_progress(root: &str) -> String {
    let mut git_dir = PathBuf::from(root).join(".git");
    if git_dir.is_file() {
        if let Ok(content) = fs_read(&git_dir) {
            if let Some(rest) = content.trim().strip_prefix("gitdir:") {
                git_dir = PathBuf::from(root).join(rest.trim());
            }
        }
    }
    if git_dir.join("MERGE_HEAD").exists() {
        "merge".into()
    } else if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        "rebase".into()
    } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
        "cherry-pick".into()
    } else {
        String::new()
    }
}

fn fs_read(p: &Path) -> std::io::Result<String> {
    std::fs::read_to_string(p)
}

pub fn get_status(root: &str) -> Option<RepoStatus> {
    let out = run_git(&["status", "--porcelain=v2", "--branch", "-uall", "-z"], Some(root)).ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let mut st = RepoStatus {
        repo_root: root.to_string(),
        repo_name: Path::new(root)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(root)
            .to_string(),
        branch: "(detached)".into(),
        in_progress: detect_in_progress(root),
        ..Default::default()
    };

    let mut tokens = raw.split('\0');
    while let Some(entry) = tokens.next() {
        if entry.is_empty() {
            continue;
        }
        if let Some(rest) = entry.strip_prefix("# branch.head ") {
            st.branch = rest.trim().to_string();
        } else if let Some(rest) = entry.strip_prefix("# branch.upstream ") {
            st.upstream = rest.trim().to_string();
        } else if let Some(rest) = entry.strip_prefix("# branch.ab ") {
            for p in rest.split_whitespace() {
                if let Some(n) = p.strip_prefix('+') {
                    st.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = p.strip_prefix('-') {
                    st.behind = n.parse().unwrap_or(0);
                }
            }
        } else if entry.starts_with("1 ") {
            let parts: Vec<&str> = entry.splitn(9, ' ').collect();
            if parts.len() == 9 {
                let xy = parts[1].as_bytes();
                let path = parts[8].to_string();
                if xy.len() >= 2 {
                    if xy[0] != b'.' {
                        st.staged.push(FileItem { path: path.clone(), status: xy[0] as char, section: FileSection::Staged });
                    }
                    if xy[1] != b'.' {
                        st.unstaged.push(FileItem { path, status: xy[1] as char, section: FileSection::Unstaged });
                    }
                }
            }
        } else if entry.starts_with("2 ") {
            let _orig = tokens.next();
            let parts: Vec<&str> = entry.splitn(10, ' ').collect();
            if parts.len() == 10 {
                let xy = parts[1].as_bytes();
                let path = parts[9].to_string();
                if xy.len() >= 2 {
                    if xy[0] != b'.' {
                        st.staged.push(FileItem { path: path.clone(), status: xy[0] as char, section: FileSection::Staged });
                    }
                    if xy[1] != b'.' {
                        st.unstaged.push(FileItem { path, status: xy[1] as char, section: FileSection::Unstaged });
                    }
                }
            }
        } else if entry.starts_with("u ") {
            let parts: Vec<&str> = entry.splitn(11, ' ').collect();
            if parts.len() == 11 {
                st.conflicted.push(FileItem { path: parts[10].to_string(), status: 'U', section: FileSection::Conflicted });
            }
        } else if let Some(path) = entry.strip_prefix("? ") {
            st.untracked.push(FileItem { path: path.to_string(), status: '?', section: FileSection::Untracked });
        }
    }

    st.staged.sort_by(|a, b| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()));
    st.unstaged.sort_by(|a, b| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()));
    st.untracked.sort_by(|a, b| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()));
    st.conflicted.sort_by(|a, b| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()));

    if let Ok(r) = run_git(&["remote", "get-url", "origin"], Some(root)) {
        if r.status.success() {
            st.origin_url = String::from_utf8_lossy(&r.stdout).trim().to_string();
            st.is_github = st.origin_url.to_ascii_lowercase().contains("github.com");
            st.is_ssh = st.origin_url.starts_with("git@") || st.origin_url.starts_with("ssh://");
        }
    }

    if let Ok(s) = run_git(&["stash", "list"], Some(root)) {
        if s.status.success() {
            st.stash_count = String::from_utf8_lossy(&s.stdout).lines().filter(|l| !l.trim().is_empty()).count();
        }
    }

    Some(st)
}

pub fn stage_file(root: &str, path: &str) -> OpResult {
    to_op(run_git(&["add", "--", path], Some(root)), &format!("Staged {path}"))
}

pub fn stage_all(root: &str) -> OpResult {
    to_op(run_git(&["add", "-A"], Some(root)), "Staged all changes")
}

pub fn unstage_file(root: &str, path: &str) -> OpResult {
    let has_head = run_git(&["rev-parse", "--verify", "HEAD"], Some(root))
        .map(|o| o.status.success())
        .unwrap_or(false);
    let res = if has_head {
        run_git(&["restore", "--staged", "--", path], Some(root))
    } else {
        run_git(&["rm", "--cached", "-f", "--", path], Some(root))
    };
    to_op(res, &format!("Unstaged {path}"))
}

pub fn unstage_all(root: &str) -> OpResult {
    let has_head = run_git(&["rev-parse", "--verify", "HEAD"], Some(root))
        .map(|o| o.status.success())
        .unwrap_or(false);
    let res = if has_head {
        run_git(&["restore", "--staged", ":/"], Some(root))
    } else {
        run_git(&["rm", "--cached", "-r", "-f", "."], Some(root))
    };
    to_op(res, "Unstaged all changes")
}

pub fn discard_file(root: &str, path: &str, untracked: bool) -> OpResult {
    let res = if untracked {
        run_git(&["clean", "-fd", "--", path], Some(root))
    } else {
        run_git(&["restore", "--worktree", "--", path], Some(root))
    };
    to_op(res, &format!("Discarded {path}"))
}

pub fn discard_all(root: &str) -> OpResult {
    let r = to_op(run_git(&["restore", "--worktree", ":/"], Some(root)), "");
    if !r.ok {
        return r;
    }
    to_op(run_git(&["clean", "-fd"], Some(root)), "Discarded all unstaged changes")
}

pub fn commit(root: &str, message: &str, amend: bool) -> OpResult {
    let msg = message.trim();
    if msg.is_empty() && !amend {
        return OpResult::err("Enter a commit message first.", false);
    }
    // Auto-stage all if nothing is staged yet (VS Code smart commit behavior)
    if let Ok(chk) = run_git(&["diff", "--cached", "--quiet"], Some(root)) {
        if chk.status.success() {
            let add = to_op(run_git(&["add", "-A"], Some(root)), "");
            if !add.ok {
                return add;
            }
        }
    }
    let mut args = vec!["commit"];
    if amend {
        args.push("--amend");
        if msg.is_empty() {
            args.push("--no-edit");
        }
    }
    if !msg.is_empty() {
        args.push("-m");
        args.push(msg);
    }
    to_op(run_git(&args, Some(root)), if amend { "Amended last commit" } else { "Committed changes" })
}

pub fn push(root: &str, branch: &str, set_upstream: bool) -> OpResult {
    let has_up = run_git(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"], Some(root))
        .map(|o| o.status.success())
        .unwrap_or(false);
    let res = if set_upstream && !has_up && !branch.is_empty() && branch != "(detached)" {
        run_git(&["push", "-u", "origin", branch], Some(root))
    } else {
        run_git(&["push"], Some(root))
    };
    to_op(res, "Pushed to remote")
}

pub fn pull(root: &str) -> OpResult {
    to_op(run_git(&["pull"], Some(root)), "Pulled latest changes")
}

pub fn fetch(root: &str) -> OpResult {
    to_op(run_git(&["fetch", "--all", "--prune"], Some(root)), "Fetched remotes")
}

pub fn undo_last_commit(root: &str) -> OpResult {
    to_op(run_git(&["reset", "--soft", "HEAD~1"], Some(root)), "Undid last commit (kept staged)")
}

pub fn init_repo(dir: &str) -> OpResult {
    let r = to_op(run_git(&["init", "-b", "main"], Some(dir)), "Initialized Git repo");
    if r.ok { r } else { to_op(run_git(&["init"], Some(dir)), "Initialized Git repo") }
}

pub fn get_diff(root: &str, path: &str, staged: bool, untracked: bool) -> String {
    if untracked {
        let full = Path::new(root).join(path);
        if let Ok(bytes) = std::fs::read(&full) {
            if bytes.iter().take(4096).any(|&b| b == 0) {
                return "Binary file — preview unavailable.".into();
            }
            let slice = &bytes[..bytes.len().min(90_000)];
            let text = String::from_utf8_lossy(slice);
            let lines: Vec<&str> = text.lines().collect();
            let mut out = format!("new file: {path}\n@@ -0,0 +1,{} @@\n", lines.len());
            for ln in lines {
                out.push('+');
                out.push_str(ln);
                out.push('\n');
            }
            return out;
        }
        return "Could not read untracked file.".into();
    }
    let mut args = vec!["diff", "--no-color", "--unified=4"];
    if staged {
        args.push("--cached");
    }
    args.push("--");
    args.push(path);
    match run_git(&args, Some(root)) {
        Ok(o) if o.status.success() => {
            let txt = String::from_utf8_lossy(&o.stdout);
            if txt.is_empty() {
                "No diff content.".into()
            } else {
                txt.chars().take(120_000).collect()
            }
        }
        _ => "Could not compute diff.".into(),
    }
}

pub fn list_branches(root: &str) -> Vec<BranchInfo> {
    let Ok(out) = run_git(
        &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)|%(HEAD)|%(upstream:short)", "refs/heads"],
        Some(root),
    ) else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|ln| {
            let mut it = ln.split('|');
            let name = it.next()?.to_string();
            let head = it.next()?.trim() == "*";
            let upstream = it.next().unwrap_or("").to_string();
            Some(BranchInfo { name, current: head, upstream })
        })
        .collect()
}

pub fn checkout_branch(root: &str, branch: &str, create: bool) -> OpResult {
    let b = branch.trim();
    if b.is_empty() {
        return OpResult::err("Branch name is required.", false);
    }
    let res = if create {
        run_git(&["checkout", "-b", b], Some(root))
    } else {
        run_git(&["checkout", b], Some(root))
    };
    to_op(res, &format!("Switched to {b}"))
}

fn parse_name_status_line(ln: &str) -> Option<CommitFile> {
    let trimmed = ln.trim_end_matches('\r');
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('\t').collect();
    let code = parts.first()?.trim();
    let ch = code.chars().next()?;
    match ch {
        'R' if parts.len() >= 3 => Some(CommitFile {
            status: 'R',
            path: parts[2].to_string(),
            old_path: Some(parts[1].to_string()),
        }),
        'C' if parts.len() >= 3 => Some(CommitFile {
            status: 'A',
            path: parts[2].to_string(),
            old_path: Some(parts[1].to_string()),
        }),
        _ if parts.len() >= 2 => Some(CommitFile {
            status: ch,
            path: parts[1].to_string(),
            old_path: None,
        }),
        _ => None,
    }
}

pub fn get_log(root: &str, limit: usize) -> Vec<CommitInfo> {
    let arg_n = format!("-n{limit}");
    let Ok(out) = run_git(
        &[
            "log",
            &arg_n,
            "--name-status",
            "-M",
            "--pretty=format:\x1e%H\x1f%h\x1f%an\x1f%ar\x1f%s",
        ],
        Some(root),
    ) else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .split('\x1e')
        .filter_map(|block| {
            let mut lines = block.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty());
            let header = lines.next()?;
            let parts: Vec<&str> = header.splitn(5, '\x1f').collect();
            if parts.len() != 5 {
                return None;
            }
            let files: Vec<CommitFile> = lines.filter_map(parse_name_status_line).collect();
            Some(CommitInfo {
                hash: parts[0].into(),
                short: parts[1].into(),
                author: parts[2].into(),
                rel: parts[3].into(),
                subject: parts[4].into(),
                files,
            })
        })
        .collect()
}

/// Convert an HTTPS or SSH `origin` remote URL + full commit hash into a clickable web URL.
/// Supports GitHub, GitLab, Bitbucket, Codeberg, Gitea, and Forgejo.
pub fn commit_web_url(origin_url: &str, hash: &str) -> Option<String> {
    let raw = origin_url.trim();
    let h = hash.trim();
    if raw.is_empty() || h.is_empty() {
        return None;
    }
    let (host, path) = if let Some(rest) = raw.strip_prefix("ssh://") {
        let rest = rest.split('@').last().unwrap_or(rest);
        let (host_port, p) = rest.split_once('/')?;
        let host = host_port.split(':').next().unwrap_or(host_port);
        (host.to_string(), p.to_string())
    } else if let Some(rest) = raw.strip_prefix("https://").or_else(|| raw.strip_prefix("http://")) {
        let (auth_host, p) = rest.split_once('/')?;
        let host_port = auth_host.split('@').last().unwrap_or(auth_host);
        let host = host_port.split(':').next().unwrap_or(host_port);
        (host.to_string(), p.to_string())
    } else if let Some(at_pos) = raw.find('@') {
        let after_at = &raw[at_pos + 1..];
        let (host, p) = after_at.split_once(':')?;
        (host.to_string(), p.to_string())
    } else {
        return None;
    };

    let clean_path = path
        .trim_matches('/')
        .trim_end_matches(".git")
        .trim_end_matches('/');
    if host.is_empty() || clean_path.is_empty() {
        return None;
    }
    let host_low = host.to_ascii_lowercase();
    let seg = if host_low.contains("gitlab") {
        "/-/commit/"
    } else if host_low.contains("bitbucket") {
        "/commits/"
    } else {
        "/commit/"
    };
    Some(format!("https://{host}/{clean_path}{seg}{h}"))
}

#[allow(dead_code)]
pub fn get_commit_files(root: &str, hash: &str) -> Vec<CommitFile> {
    let Ok(out) = run_git(&["diff-tree", "--no-commit-id", "--name-status", "-r", "-M", "--root", hash], Some(root)) else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(parse_name_status_line)
        .collect()
}

pub fn get_commit_file_diff(root: &str, hash: &str, path: &str) -> String {
    match run_git(&["show", "--no-color", "--format=", "--unified=4", hash, "--", path], Some(root)) {
        Ok(o) if o.status.success() => {
            let txt = String::from_utf8_lossy(&o.stdout);
            if txt.trim().is_empty() {
                "Binary or empty diff.".into()
            } else {
                txt.chars().take(120_000).collect()
            }
        }
        _ => "Could not compute commit file diff.".into(),
    }
}

fn run_git_apply_reverse(root: &str, patch: &[u8], three_way: bool) -> Result<(), String> {
    use std::io::Write;
    let mut cmd = Command::new(find_git_exe());
    cmd.arg("-c").arg("core.quotepath=false").arg("apply").arg("-R");
    if three_way {
        cmd.arg("--3way");
    }
    cmd.arg("-")
        .current_dir(root)
        .env("LC_ALL", "C.UTF-8")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(patch);
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if !err.is_empty() { err } else if !stdout.is_empty() { stdout } else { "Failed to reverse-apply patch.".into() })
    }
}

/// Surgically revert a single file's changes from an older commit into the working tree
/// (kept unstaged so you can review, commit, or discard cleanly).
pub fn revert_commit_file(root: &str, hash: &str, path: &str, status: char) -> OpResult {
    let short = &hash[..7.min(hash.len())];
    let ok_msg = format!("Reverted {path} from {short}");

    // Step A & B: Capture binary-safe patch and reverse-apply into working tree
    let patch_out = match run_git(&["show", "--no-color", "--format=", "--binary", hash, "--", path], Some(root)) {
        Ok(o) if o.status.success() => o.stdout,
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            return OpResult::err(if err.is_empty() { "Could not read commit patch.".into() } else { err }, false);
        }
        Err(e) => return OpResult::err(e.to_string(), false),
    };

    if !patch_out.is_empty() && run_git_apply_reverse(root, &patch_out, false).is_ok() {
        return OpResult::ok(ok_msg);
    }

    // Step C: If `hash` is the latest commit touching `path`, restore directly from `<hash>^` (or delete if newly added)
    let latest_touch = run_git(&["log", "-n", "1", "--format=%H", "--", path], Some(root))
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    if !latest_touch.is_empty() && (latest_touch == hash || latest_touch.starts_with(hash) || hash.starts_with(&latest_touch)) {
        let parent_ref = format!("{hash}^");
        let has_parent = run_git(&["rev-parse", "--verify", &parent_ref], Some(root))
            .map(|o| o.status.success())
            .unwrap_or(false);
        if status == 'A' {
            let full = Path::new(root).join(path);
            if full.exists() {
                if let Err(e) = std::fs::remove_file(&full) {
                    return OpResult::err(format!("Could not remove {path}: {e}"), false);
                }
                return OpResult::ok(ok_msg);
            }
        } else if has_parent {
            let res = run_git(&["restore", "--source", &parent_ref, "--worktree", "--", path], Some(root));
            return to_op(res, &ok_msg);
        }
    }

    // Step D: Fallback to 3-way reverse apply for older commits where adjacent lines moved
    if !patch_out.is_empty() {
        match run_git_apply_reverse(root, &patch_out, true) {
            Ok(()) => return OpResult::ok(ok_msg),
            Err(e) => return OpResult::err(format!("Could not cleanly revert {path}: {e}"), false),
        }
    }

    OpResult::err(format!("No revertible diff found for {path} in {short}."), false)
}

pub fn revert_commit(root: &str, hash: &str) -> OpResult {
    let short = &hash[..7.min(hash.len())];
    to_op(run_git(&["revert", "--no-edit", hash], Some(root)), &format!("Reverted commit {short}"))
}

pub fn get_stashes(root: &str) -> Vec<StashInfo> {
    let Ok(out) = run_git(&["stash", "list", "--pretty=format:%gd\x1f%ar\x1f%s"], Some(root)) else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|ln| {
            let parts: Vec<&str> = ln.splitn(3, '\x1f').collect();
            if parts.len() == 3 {
                Some(StashInfo { reference: parts[0].into(), rel: parts[1].into(), message: parts[2].into() })
            } else {
                None
            }
        })
        .collect()
}

pub fn stash_push(root: &str, msg: &str) -> OpResult {
    let m = msg.trim();
    let res = if m.is_empty() {
        run_git(&["stash", "push", "-u"], Some(root))
    } else {
        run_git(&["stash", "push", "-u", "-m", m], Some(root))
    };
    to_op(res, "Stashed changes")
}

pub fn stash_pop(root: &str, r: &str) -> OpResult {
    to_op(run_git(&["stash", "pop", r], Some(root)), &format!("Popped {r}"))
}

pub fn stash_drop(root: &str, r: &str) -> OpResult {
    to_op(run_git(&["stash", "drop", r], Some(root)), &format!("Dropped {r}"))
}

pub fn set_remote(root: &str, url: &str) -> OpResult {
    let u = url.trim();
    if u.is_empty() {
        return OpResult::err("Remote URL is required.", false);
    }
    let exists = run_git(&["remote", "get-url", "origin"], Some(root))
        .map(|o| o.status.success())
        .unwrap_or(false);
    let res = if exists {
        run_git(&["remote", "set-url", "origin", u], Some(root))
    } else {
        run_git(&["remote", "add", "origin", u], Some(root))
    };
    to_op(res, "Updated origin remote")
}

pub fn switch_remote_https(root: &str, origin_url: &str) -> OpResult {
    if let Some(slug) = origin_url.strip_prefix("git@github.com:") {
        set_remote(root, &format!("https://github.com/{slug}"))
    } else if let Some(slug) = origin_url.strip_prefix("ssh://git@github.com/") {
        set_remote(root, &format!("https://github.com/{slug}"))
    } else {
        OpResult::err("Origin is not a GitHub SSH remote.", false)
    }
}
