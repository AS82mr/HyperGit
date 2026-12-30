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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoQuickSummary {
    pub branch: String,
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicted: usize,
    pub ahead: usize,
    pub behind: usize,
}

impl RepoQuickSummary {
    pub fn pending_count(&self, include_untracked: bool) -> usize {
        self.staged
            + self.unstaged
            + self.conflicted
            + if include_untracked { self.untracked } else { 0 }
    }

    pub fn needs_attention(&self, include_untracked: bool) -> bool {
        self.pending_count(include_untracked) > 0 || self.ahead > 0 || self.behind > 0
    }

    pub fn from_repo_status(st: &RepoStatus) -> Self {
        Self {
            branch: st.branch.clone(),
            staged: st.staged.len(),
            unstaged: st.unstaged.len(),
            untracked: st.untracked.len(),
            conflicted: st.conflicted.len(),
            ahead: st.ahead,
            behind: st.behind,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BranchInfo {
    pub name: String,
    pub current: bool,
    #[allow(dead_code)]
    pub upstream: String,
    pub remote_only: bool,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitErrorHint {
    None,
    UnrelatedHistories,
    NoTrackingBranch,
    PushRejectedBehind,
    MergeConflict,
    AuthFailed,
    NoUpstream,
    DirtyWorktree,
}

pub fn classify_git_error(raw: &str) -> GitErrorHint {
    let low = raw.to_ascii_lowercase();
    if low.contains("unrelated histories") {
        GitErrorHint::UnrelatedHistories
    } else if low.contains("no tracking information")
        || low.contains("specify which branch you want to rebase against")
        || low.contains("specify which branch you want to merge with")
    {
        GitErrorHint::NoTrackingBranch
    } else if low.contains("non-fast-forward")
        || low.contains("fetch first")
        || low.contains("tip of your current branch is behind")
        || low.contains("[rejected]")
    {
        GitErrorHint::PushRejectedBehind
    } else if low.contains("conflict")
        || low.contains("could not apply")
        || low.contains("unmerged files")
    {
        GitErrorHint::MergeConflict
    } else if low.contains("authentication failed")
        || low.contains("could not read username")
        || low.contains("could not read password")
        || low.contains("permission denied")
        || low.contains("403")
    {
        GitErrorHint::AuthFailed
    } else if low.contains("has no upstream branch") || low.contains("set-upstream") {
        GitErrorHint::NoUpstream
    } else if low.contains("would be overwritten by merge")
        || low.contains("please commit your changes or stash them")
    {
        GitErrorHint::DirtyWorktree
    } else {
        GitErrorHint::None
    }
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
        .arg("-c")
        .arg("core.fsmonitor=false")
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

pub fn run_git_stdin(args: &[&str], cwd: Option<&str>, stdin_data: &str) -> std::io::Result<std::process::Output> {
    use std::io::Write;
    let mut cmd = Command::new(find_git_exe());
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(stdin_data.as_bytes())?;
    }
    child.wait_with_output()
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

pub fn get_repo_quick_summary(root: &str) -> Option<RepoQuickSummary> {
    let out = run_git(&["status", "--porcelain=v2", "--branch", "-uall", "-z"], Some(root)).ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let mut sum = RepoQuickSummary {
        branch: "(detached)".into(),
        ..Default::default()
    };
    let mut tokens = raw.split('\0');
    while let Some(entry) = tokens.next() {
        if entry.is_empty() {
            continue;
        }
        if let Some(rest) = entry.strip_prefix("# branch.head ") {
            sum.branch = rest.trim().to_string();
        } else if let Some(rest) = entry.strip_prefix("# branch.ab ") {
            for p in rest.split_whitespace() {
                if let Some(n) = p.strip_prefix('+') {
                    sum.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = p.strip_prefix('-') {
                    sum.behind = n.parse().unwrap_or(0);
                }
            }
        } else if entry.starts_with("1 ") {
            let parts: Vec<&str> = entry.splitn(9, ' ').collect();
            if parts.len() == 9 {
                let xy = parts[1].as_bytes();
                if xy.len() >= 2 {
                    if xy[0] != b'.' {
                        sum.staged += 1;
                    }
                    if xy[1] != b'.' {
                        sum.unstaged += 1;
                    }
                }
            }
        } else if entry.starts_with("2 ") {
            let _orig = tokens.next();
            let parts: Vec<&str> = entry.splitn(10, ' ').collect();
            if parts.len() == 10 {
                let xy = parts[1].as_bytes();
                if xy.len() >= 2 {
                    if xy[0] != b'.' {
                        sum.staged += 1;
                    }
                    if xy[1] != b'.' {
                        sum.unstaged += 1;
                    }
                }
            }
        } else if entry.starts_with("u ") {
            sum.conflicted += 1;
        } else if entry.starts_with("? ") {
            sum.untracked += 1;
        }
    }
    Some(sum)
}

pub fn get_repos_quick_summaries(paths: Vec<String>) -> Vec<(String, RepoQuickSummary)> {
    let capped: Vec<String> = paths.into_iter().take(24).collect();
    if capped.is_empty() {
        return Vec::new();
    }
    let workers = 4.min(capped.len());
    let chunk_size = (capped.len() + workers - 1) / workers;
    let mut out = Vec::with_capacity(capped.len());
    std::thread::scope(|s| {
        let handles: Vec<_> = capped
            .chunks(chunk_size)
            .map(|chunk| {
                s.spawn(move || {
                    let mut local = Vec::with_capacity(chunk.len());
                    for p in chunk {
                        if let Some(sum) = get_repo_quick_summary(p) {
                            local.push((p.clone(), sum));
                        }
                    }
                    local
                })
            })
            .collect();
        for h in handles {
            if let Ok(mut local) = h.join() {
                out.append(&mut local);
            }
        }
    });
    out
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
    if let Ok(chk) = run_git(&["diff", "--no-ext-diff", "--no-textconv", "--cached", "--quiet"], Some(root)) {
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
        args.push("-F");
        args.push("-");
        return to_op(
            run_git_stdin(&args, Some(root), msg),
            if amend { "Amended last commit" } else { "Committed changes" },
        );
    }
    to_op(run_git(&args, Some(root)), if amend { "Amended last commit" } else { "Committed changes" })
}

pub fn check_unrelated_history(root: &str, branch: &str) -> Option<(usize, usize)> {
    let br = branch.trim();
    if br.is_empty() || br == "(detached)" {
        return None;
    }
    let remote_ref = format!("origin/{br}");
    let has_remote = run_git(&["rev-parse", "--verify", &remote_ref], Some(root))
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !has_remote {
        return None;
    }
    let has_base = run_git(&["merge-base", "HEAD", &remote_ref], Some(root))
        .map(|o| o.status.success())
        .unwrap_or(false);
    if has_base {
        return None;
    }
    let loc = run_git(&["rev-list", "--count", "HEAD"], Some(root))
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<usize>().ok())
        .unwrap_or(0);
    let rem = run_git(&["rev-list", "--count", &remote_ref], Some(root))
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<usize>().ok())
        .unwrap_or(0);
    Some((loc, rem))
}

pub fn push(root: &str, branch: &str, set_upstream: bool) -> OpResult {
    let br = branch.trim();
    let has_up = run_git(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"], Some(root))
        .map(|o| o.status.success())
        .unwrap_or(false);
    let res = if set_upstream && !has_up && !br.is_empty() && br != "(detached)" {
        run_git(&["push", "-u", "origin", br], Some(root))
    } else {
        run_git(&["push"], Some(root))
    };
    let mut op = to_op(res, "Pushed to remote");
    if !op.ok && classify_git_error(&op.message) == GitErrorHint::PushRejectedBehind && !br.is_empty() && br != "(detached)" {
        let _ = run_git(&["fetch", "origin", br], Some(root));
        if let Some((loc, rem)) = check_unrelated_history(root, br) {
            op.message = format!(
                "Unrelated histories detected: local '{br}' ({loc} commits) and 'origin/{br}' ({rem} commits) share no common ancestor.\n\n{}",
                op.message
            );
        }
    }
    op
}

pub fn pull(root: &str) -> OpResult {
    to_op(run_git(&["pull"], Some(root)), "Pulled latest changes")
}

pub fn pull_rebase_and_push(root: &str, branch: &str) -> OpResult {
    let br = branch.trim();
    if !br.is_empty() && br != "(detached)" {
        let _ = run_git(&["fetch", "origin", br], Some(root));
        if let Some((loc, rem)) = check_unrelated_history(root, br) {
            return OpResult::err(
                format!(
                    "Refusing to rebase unrelated histories: local '{br}' ({loc} commits) and 'origin/{br}' ({rem} commits) share no common ancestor."
                ),
                false,
            );
        }
        let rb = run_git(&["pull", "--rebase", "--autostash", "origin", br], Some(root));
        let rb_res = to_op(rb, "Rebased onto remote");
        if !rb_res.ok {
            return rb_res;
        }
        let mut pr = push(root, br, true);
        if pr.ok {
            pr.message = "Rebased & pushed to remote.".into();
        }
        return pr;
    }
    let rb = run_git(&["pull", "--rebase", "--autostash"], Some(root));
    let rb_res = to_op(rb, "Rebased onto remote");
    if !rb_res.ok {
        return rb_res;
    }
    let mut pr = push(root, br, false);
    if pr.ok {
        pr.message = "Rebased & pushed to remote.".into();
    }
    pr
}

pub fn force_push_overwrite(root: &str, branch: &str) -> OpResult {
    let br = branch.trim();
    if br.is_empty() || br == "(detached)" {
        return OpResult::err("Checkout a named branch before overwriting remote.", false);
    }
    let _ = run_git(&["fetch", "origin", br], Some(root));
    to_op(
        run_git(&["push", "-u", "--force-with-lease", "origin", br], Some(root)),
        "Overwrote remote branch & linked upstream.",
    )
}

pub fn push_to_backup_branch(root: &str, branch: &str) -> OpResult {
    let br = branch.trim();
    let target = if br.is_empty() || br == "(detached)" {
        "local-backup".to_string()
    } else {
        format!("{br}-local")
    };
    let co = to_op(
        run_git(&["checkout", "-B", &target], Some(root)),
        &format!("Created local branch {target}"),
    );
    if !co.ok {
        return co;
    }
    to_op(
        run_git(&["push", "-u", "origin", &target], Some(root)),
        &format!("Switched to {target} & pushed to origin/{target}."),
    )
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
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "--no-color", "--unified=4"];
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
    let mut branches: Vec<BranchInfo> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|ln| {
            let mut it = ln.split('|');
            let name = it.next()?.to_string();
            let head = it.next()?.trim() == "*";
            let upstream = it.next().unwrap_or("").to_string();
            Some(BranchInfo { name, current: head, upstream, remote_only: false })
        })
        .collect();
    if let Ok(rem_out) = run_git(
        &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/remotes/origin"],
        Some(root),
    ) {
        if rem_out.status.success() {
            for ln in String::from_utf8_lossy(&rem_out.stdout).lines() {
                let raw = ln.trim();
                let Some(short) = raw.strip_prefix("origin/") else { continue };
                if short.is_empty() || short == "HEAD" || short.ends_with("/HEAD") {
                    continue;
                }
                if branches.iter().any(|b| b.name == short) {
                    continue;
                }
                branches.push(BranchInfo {
                    name: short.to_string(),
                    current: false,
                    upstream: format!("origin/{short}"),
                    remote_only: true,
                });
            }
        }
    }
    branches
}

pub fn checkout_branch(root: &str, branch: &str, create: bool) -> OpResult {
    let b = branch.trim();
    if b.is_empty() {
        return OpResult::err("Branch name is required.", false);
    }
    let res = if create {
        run_git(&["checkout", "-b", b], Some(root))
    } else {
        let local_exists = run_git(&["rev-parse", "--verify", &format!("refs/heads/{b}")], Some(root))
            .map(|o| o.status.success())
            .unwrap_or(false);
        let remote_exists = if !local_exists {
            run_git(&["rev-parse", "--verify", &format!("refs/remotes/origin/{b}")], Some(root))
                .map(|o| o.status.success())
                .unwrap_or(false)
        } else {
            false
        };
        if remote_exists {
            run_git(&["checkout", "--track", &format!("origin/{b}")], Some(root))
        } else {
            run_git(&["checkout", b], Some(root))
        }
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
    match run_git(&["show", "--no-ext-diff", "--no-textconv", "--no-color", "--format=", "--unified=4", hash, "--", path], Some(root)) {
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
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .arg("apply")
        .arg("-R");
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
    let patch_out = match run_git(&["show", "--no-ext-diff", "--no-textconv", "--no-color", "--format=", "--binary", hash, "--", path], Some(root)) {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitignoreTemplate {
    Auto,
    Rust,
    Node,
    Python,
    Java,
    DotNet,
    General,
    None,
}

impl GitignoreTemplate {
    pub const ALL: [GitignoreTemplate; 8] = [
        Self::Auto,
        Self::Rust,
        Self::Node,
        Self::Python,
        Self::Java,
        Self::DotNet,
        Self::General,
        Self::None,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Rust => "Rust",
            Self::Node => "Node",
            Self::Python => "Python",
            Self::Java => "Java",
            Self::DotNet => ".NET",
            Self::General => "General",
            Self::None => "None",
        }
    }
}

pub fn detect_project_template(dir: &str) -> GitignoreTemplate {
    let root = Path::new(dir);
    if root.join("Cargo.toml").is_file() {
        return GitignoreTemplate::Rust;
    }
    if root.join("package.json").is_file() {
        return GitignoreTemplate::Node;
    }
    if root.join("pyproject.toml").is_file()
        || root.join("requirements.txt").is_file()
        || root.join("setup.py").is_file()
    {
        return GitignoreTemplate::Python;
    }
    if root.join("pom.xml").is_file()
        || root.join("build.gradle").is_file()
        || root.join("build.gradle.kts").is_file()
    {
        return GitignoreTemplate::Java;
    }
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            if let Some(ext) = entry.path().extension().and_then(|s| s.to_str()) {
                if ext.eq_ignore_ascii_case("csproj") || ext.eq_ignore_ascii_case("sln") {
                    return GitignoreTemplate::DotNet;
                }
            }
        }
    }
    GitignoreTemplate::General
}

pub fn template_gitignore_content(tpl: GitignoreTemplate) -> &'static str {
    match tpl {
        GitignoreTemplate::Rust => {
            "/target/\nCargo.lock.bak\n**/*.rs.bk\n\n# Environment & Secrets\n.env\n.env.*\n*.pem\n*.key\n\n# IDE & OS\n.vscode/\n.idea/\n.DS_Store\nThumbs.db\n"
        }
        GitignoreTemplate::Node => {
            "node_modules/\ndist/\nbuild/\n.next/\nout/\ncoverage/\n*.log\n\n# Environment & Secrets\n.env\n.env.*\n*.pem\n*.key\n\n# IDE & OS\n.vscode/\n.idea/\n.DS_Store\nThumbs.db\n"
        }
        GitignoreTemplate::Python => {
            "__pycache__/\n*.py[cod]\n*$py.class\n.venv/\nvenv/\nenv/\ndist/\nbuild/\n*.egg-info/\n.pytest_cache/\n\n# Environment & Secrets\n.env\n.env.*\n*.pem\n*.key\n\n# IDE & OS\n.vscode/\n.idea/\n.DS_Store\nThumbs.db\n"
        }
        GitignoreTemplate::Java => {
            "target/\nbuild/\n.gradle/\nout/\n*.class\n*.jar\n*.war\n*.log\n\n# Environment & Secrets\n.env\n.env.*\n*.pem\n*.key\n\n# IDE & OS\n.vscode/\n.idea/\n*.iml\n.DS_Store\nThumbs.db\n"
        }
        GitignoreTemplate::DotNet => {
            "bin/\nobj/\n.vs/\n*.user\n*.suo\n*.cache\nTestResults/\n\n# Environment & Secrets\n.env\n.env.*\n*.pem\n*.key\n\n# IDE & OS\n.vscode/\n.idea/\n.DS_Store\nThumbs.db\n"
        }
        GitignoreTemplate::General | GitignoreTemplate::Auto => {
            "# Environment & Secrets\n.env\n.env.*\n*.pem\n*.key\ncredentials.json\nsecrets.json\n\n# Build & Temp\n*.log\n*.tmp\n*.bak\n\n# IDE & OS\n.vscode/\n.idea/\n.DS_Store\nThumbs.db\n"
        }
        GitignoreTemplate::None => "",
    }
}

#[derive(Clone, Debug)]
pub struct PreflightReport {
    pub warnings: Vec<String>,
    pub has_git: bool,
    pub has_gitignore: bool,
    pub has_readme: bool,
    pub has_license: bool,
    pub has_origin: bool,
    pub detected: GitignoreTemplate,
    pub file_count: usize,
}

impl Default for PreflightReport {
    fn default() -> Self {
        Self {
            warnings: Vec::new(),
            has_git: false,
            has_gitignore: false,
            has_readme: false,
            has_license: false,
            has_origin: false,
            detected: GitignoreTemplate::General,
            file_count: 0,
        }
    }
}

fn is_sensitive_filename(name_low: &str) -> bool {
    matches!(
        name_low,
        ".env"
            | ".env.local"
            | ".env.production"
            | ".env.development"
            | "id_rsa"
            | "id_ed25519"
            | "credentials.json"
            | "secrets.json"
    ) || name_low.ends_with(".pem")
        || name_low.ends_with(".key")
        || name_low.ends_with(".p12")
        || name_low.ends_with(".pfx")
}

pub fn scan_workspace_preflight(dir: &str) -> PreflightReport {
    let root = Path::new(dir);
    if !root.is_dir() {
        return PreflightReport::default();
    }
    let has_git = root.join(".git").exists();
    let has_gitignore = root.join(".gitignore").is_file();
    let has_readme = root.join("README.md").is_file()
        || root.join("README").is_file()
        || root.join("readme.md").is_file();
    let has_license = root.join("LICENSE").is_file() || root.join("LICENSE.md").is_file();
    let has_origin = has_git
        && run_git(&["remote", "get-url", "origin"], Some(dir))
            .map(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
            .unwrap_or(false);
    let detected = detect_project_template(dir);

    let mut warnings = Vec::new();
    let mut file_count = 0usize;
    let mut stack = vec![root.to_path_buf()];
    let mut scanned = 0usize;
    const MAX_SCAN: usize = 3000;
    const LARGE_FILE_BYTES: u64 = 50 * 1024 * 1024;

    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            if scanned >= MAX_SCAN {
                break;
            }
            scanned += 1;
            let p = entry.path();
            let Some(name_os) = p.file_name() else {
                continue;
            };
            let name = name_os.to_string_lossy();
            let name_low = name.to_ascii_lowercase();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                if matches!(
                    name_low.as_str(),
                    ".git"
                        | "node_modules"
                        | "target"
                        | ".venv"
                        | "venv"
                        | "dist"
                        | "build"
                        | ".next"
                        | "bin"
                        | "obj"
                ) {
                    continue;
                }
                stack.push(p);
                continue;
            }
            if ft.is_file() {
                file_count += 1;
                let rel = p
                    .strip_prefix(root)
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| name.to_string());
                if is_sensitive_filename(&name_low) {
                    let msg = format!("Sensitive file: {rel}");
                    if warnings.len() < 6 && !warnings.contains(&msg) {
                        warnings.push(msg);
                    }
                } else if let Ok(meta) = entry.metadata() {
                    if meta.len() >= LARGE_FILE_BYTES {
                        let mb = meta.len() as f64 / (1024.0 * 1024.0);
                        let msg = format!("Large file ({mb:.0} MB): {rel} (GitHub cap is 100 MB)");
                        if warnings.len() < 6 && !warnings.contains(&msg) {
                            warnings.push(msg);
                        }
                    }
                }
            }
        }
        if scanned >= MAX_SCAN {
            break;
        }
    }

    PreflightReport {
        warnings,
        has_git,
        has_gitignore,
        has_readme,
        has_license,
        has_origin,
        detected,
        file_count,
    }
}

pub fn is_valid_remote_url(raw: &str) -> bool {
    let u = raw.trim();
    if u.is_empty() {
        return false;
    }
    if let Some(rest) = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")) {
        return rest.contains('/') && rest.len() > 4;
    }
    if let Some(rest) = u.strip_prefix("ssh://") {
        return rest.contains('/') && rest.len() > 4;
    }
    if let Some(rest) = u.strip_prefix("git@") {
        return rest.contains(':') && rest.len() > 4;
    }
    Path::new(u).is_dir()
}

fn mit_license_text(author: &str) -> String {
    let who = if author.trim().is_empty() { "Author" } else { author.trim() };
    format!(
        "MIT License\n\nCopyright (c) 2026 {who}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software and associated documentation files (the \"Software\"), to deal\nin the Software without restriction, including without limitation the rights\nto use, copy, modify, merge, publish, distribute, sublicense, and/or sell\ncopies of the Software, and to permit persons to whom the Software is\nfurnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all\ncopies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\nIMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\nFITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\nAUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\nLIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\nOUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\nSOFTWARE.\n"
    )
}

#[allow(clippy::too_many_arguments)]
pub fn publish_folder_to_remote(
    dir: &str,
    remote_url: &str,
    branch: &str,
    commit_msg: &str,
    tpl: GitignoreTemplate,
    create_gitignore: bool,
    create_readme: bool,
    create_license: bool,
) -> OpResult {
    let root = Path::new(dir);
    if !root.is_dir() {
        return OpResult::err("Target folder does not exist.", false);
    }
    let url = remote_url.trim();
    if !is_valid_remote_url(url) {
        return OpResult::err("Enter a valid remote URL (https://…, git@…, ssh://… or local bare repo path).", false);
    }
    let br = if branch.trim().is_empty() { "main" } else { branch.trim() };
    let msg = if commit_msg.trim().is_empty() { "Initial commit" } else { commit_msg.trim() };

    // Step 1: Initialize repository if missing
    if !root.join(".git").exists() {
        let init = run_git(&["init", "-b", br], Some(dir));
        let ok = init.as_ref().map(|o| o.status.success()).unwrap_or(false);
        if !ok {
            let fb = to_op(run_git(&["init"], Some(dir)), "");
            if !fb.ok {
                return fb;
            }
            let _ = run_git(&["checkout", "-B", br], Some(dir));
        }
    }

    // Step 2: Scaffold essentials without EVER overwriting existing files
    if create_gitignore && !root.join(".gitignore").exists() {
        let resolved = if tpl == GitignoreTemplate::Auto {
            detect_project_template(dir)
        } else {
            tpl
        };
        let content = template_gitignore_content(resolved);
        if !content.is_empty() {
            if let Err(e) = std::fs::write(root.join(".gitignore"), content) {
                return OpResult::err(format!("Could not write .gitignore: {e}"), false);
            }
        }
    }
    if create_readme
        && !root.join("README.md").exists()
        && !root.join("README").exists()
        && !root.join("readme.md").exists()
    {
        let name = root.file_name().and_then(|s| s.to_str()).unwrap_or("Project");
        let body = format!("# {name}\n\nProject description.\n");
        if let Err(e) = std::fs::write(root.join("README.md"), body) {
            return OpResult::err(format!("Could not write README.md: {e}"), false);
        }
    }
    if create_license && !root.join("LICENSE").exists() && !root.join("LICENSE.md").exists() {
        let author = run_git(&["config", "user.name"], Some(dir))
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        if let Err(e) = std::fs::write(root.join("LICENSE"), mit_license_text(&author)) {
            return OpResult::err(format!("Could not write LICENSE: {e}"), false);
        }
    }

    // Step 3: Set origin remote
    let rem = set_remote(dir, url);
    if !rem.ok {
        return rem;
    }

    // Step 4: Ensure active branch name matches requested branch
    let has_head = run_git(&["rev-parse", "--verify", "HEAD"], Some(dir))
        .map(|o| o.status.success())
        .unwrap_or(false);
    if has_head {
        let _ = run_git(&["branch", "-M", br], Some(dir));
    } else {
        let sym = format!("refs/heads/{br}");
        let _ = run_git(&["symbolic-ref", "HEAD", &sym], Some(dir));
    }

    // Step 5: Stage all and commit if needed (cleanly skips empty commit when HEAD exists and tree is clean)
    let add = to_op(run_git(&["add", "-A"], Some(dir)), "");
    if !add.ok {
        return add;
    }
    let staged_clean = run_git(&["diff", "--no-ext-diff", "--no-textconv", "--cached", "--quiet"], Some(dir))
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !has_head || !staged_clean {
        let cm = to_op(run_git(&["commit", "-m", msg], Some(dir)), "");
        if !cm.ok {
            return cm;
        }
    }

    // Step 6: Push upstream
    to_op(run_git(&["push", "-u", "origin", br], Some(dir)), &format!("Published to {br}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("hypergit_test_{tag}_{nanos}"));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn detect_templates_accurately() {
        let r_dir = make_temp_dir("rust");
        std::fs::write(r_dir.join("Cargo.toml"), "[package]\nname='x'\n").unwrap();
        assert_eq!(detect_project_template(r_dir.to_str().unwrap()), GitignoreTemplate::Rust);
        let _ = std::fs::remove_dir_all(&r_dir);

        let n_dir = make_temp_dir("node");
        std::fs::write(n_dir.join("package.json"), "{}").unwrap();
        assert_eq!(detect_project_template(n_dir.to_str().unwrap()), GitignoreTemplate::Node);
        let _ = std::fs::remove_dir_all(&n_dir);

        let p_dir = make_temp_dir("py");
        std::fs::write(p_dir.join("pyproject.toml"), "").unwrap();
        assert_eq!(detect_project_template(p_dir.to_str().unwrap()), GitignoreTemplate::Python);
        let _ = std::fs::remove_dir_all(&p_dir);

        let g_dir = make_temp_dir("gen");
        std::fs::write(g_dir.join("notes.txt"), "hi").unwrap();
        assert_eq!(detect_project_template(g_dir.to_str().unwrap()), GitignoreTemplate::General);
        let _ = std::fs::remove_dir_all(&g_dir);
    }

    #[test]
    fn preflight_detects_secrets_and_existing_files() {
        let d = make_temp_dir("preflight");
        std::fs::write(d.join(".env"), "API_KEY=secret").unwrap();
        std::fs::write(d.join("README.md"), "# Hi").unwrap();
        std::fs::write(d.join("Cargo.toml"), "[package]\nname='demo'\n").unwrap();
        let rep = scan_workspace_preflight(d.to_str().unwrap());
        assert_eq!(rep.detected, GitignoreTemplate::Rust);
        assert!(rep.has_readme);
        assert!(!rep.has_gitignore);
        assert!(!rep.has_git);
        assert!(rep.warnings.iter().any(|w| w.contains(".env")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn publish_folder_end_to_end_to_bare_remote() {
        let bare = make_temp_dir("bare");
        let work = make_temp_dir("work");
        let bare_s = bare.to_str().unwrap();
        let work_s = work.to_str().unwrap();

        let init_bare = run_git(&["init", "--bare"], Some(bare_s)).unwrap();
        assert!(init_bare.status.success());

        std::fs::write(work.join("Cargo.toml"), "[package]\nname='demo'\n").unwrap();
        std::fs::write(work.join("README.md"), "# Existing Custom Readme\n").unwrap();

        let res = publish_folder_to_remote(
            work_s,
            bare_s,
            "main",
            "Initial publish test",
            GitignoreTemplate::Auto,
            true,
            true,
            true,
        );
        // Ensure local git identity exists in case CI/sandbox lacks global user.name/email
        if !res.ok && res.message.to_ascii_lowercase().contains("author identity") {
            let _ = run_git(&["config", "user.name", "HyperGit Test"], Some(work_s));
            let _ = run_git(&["config", "user.email", "test@example.com"], Some(work_s));
            let retry = publish_folder_to_remote(
                work_s,
                bare_s,
                "main",
                "Initial publish test",
                GitignoreTemplate::Auto,
                true,
                true,
                true,
            );
            assert!(retry.ok, "publish failed on retry: {}", retry.message);
        } else {
            assert!(res.ok, "publish failed: {}", res.message);
        }

        // Essentials scaffolded WITHOUT overwriting existing README.md
        assert!(work.join(".gitignore").is_file());
        assert!(work.join("LICENSE").is_file());
        let readme = std::fs::read_to_string(work.join("README.md")).unwrap();
        assert_eq!(readme, "# Existing Custom Readme\n");
        let gi = std::fs::read_to_string(work.join(".gitignore")).unwrap();
        assert!(gi.contains("/target/"));

        // Verify commit actually reached bare remote on branch `main`
        let log = run_git(&["--git-dir", bare_s, "log", "-n", "1", "--pretty=%s", "refs/heads/main"], None).unwrap();
        assert!(log.status.success());
        assert_eq!(String::from_utf8_lossy(&log.stdout).trim(), "Initial publish test");

        let _ = std::fs::remove_dir_all(&work);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn disables_hostile_fsmonitor_and_ext_diff_hooks() {
        let repo = make_temp_dir("hostile_cfg");
        let repo_s = repo.to_str().unwrap();
        let sentinel = repo.join("sentinel_ran.txt");
        let sentinel_posix = sentinel.to_string_lossy().replace('\\', "/");

        assert!(run_git(&["init", "-b", "main"], Some(repo_s)).unwrap().status.success());
        let _ = run_git(&["config", "user.name", "HyperGit Test"], Some(repo_s));
        let _ = run_git(&["config", "user.email", "test@example.com"], Some(repo_s));

        std::fs::write(repo.join("hello.txt"), "one\n").unwrap();
        assert!(run_git(&["add", "hello.txt"], Some(repo_s)).unwrap().status.success());
        assert!(run_git(&["commit", "-m", "init"], Some(repo_s)).unwrap().status.success());
        let head = String::from_utf8_lossy(&run_git(&["rev-parse", "HEAD"], Some(repo_s)).unwrap().stdout)
            .trim()
            .to_string();

        // Modify file so diff & status actually run against working tree changes
        std::fs::write(repo.join("hello.txt"), "two\n").unwrap();

        // Inject hostile fsmonitor + ext-diff commands that would create sentinel_ran.txt if invoked
        let hook_cmd = format!("sh -c 'echo pwned > \"{sentinel_posix}\"'");
        assert!(run_git(&["config", "core.fsmonitor", &hook_cmd], Some(repo_s)).unwrap().status.success());
        assert!(run_git(&["config", "diff.external", &hook_cmd], Some(repo_s)).unwrap().status.success());

        let status = run_git(&["status", "--porcelain"], Some(repo_s)).unwrap();
        assert!(status.status.success());
        let wdiff = get_diff(repo_s, "hello.txt", false, false);
        assert!(wdiff.contains("-one") && wdiff.contains("+two"), "unexpected diff: {wdiff}");
        let cdiff = get_commit_file_diff(repo_s, &head, "hello.txt");
        assert!(cdiff.contains("+one"), "unexpected commit diff: {cdiff}");

        assert!(!sentinel.exists(), "hostile core.fsmonitor or diff.external executed!");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn commit_preserves_multiline_body_with_bullets() {
        let repo = make_temp_dir("multiline_commit");
        let repo_s = repo.to_str().unwrap();
        assert!(run_git(&["init", "-b", "main"], Some(repo_s)).unwrap().status.success());
        let _ = run_git(&["config", "user.name", "HyperGit Test"], Some(repo_s));
        let _ = run_git(&["config", "user.email", "test@example.com"], Some(repo_s));

        std::fs::write(repo.join("notes.md"), "hello\n").unwrap();
        let body = concat!(
            "feat(npc): migrate LowerCity NPCs\n\n",
            "- Add shared 20Hz infra\n",
            "- Migrate Casino & Club services\n",
            "- Quote check: \"hello\" & 'world'\n",
            "- Slab transition <=0.62m\n",
            "- Sync docs wiki"
        );
        let res = commit(repo_s, body, false);
        assert!(res.ok, "commit failed: {}", res.message);

        let log = run_git(&["log", "-1", "--format=%B"], Some(repo_s)).unwrap();
        assert!(log.status.success());
        let got = String::from_utf8_lossy(&log.stdout).replace("\r\n", "\n");
        assert_eq!(got.trim(), body);

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn repo_quick_summary_pending_and_attention_flags() {
        let clean = RepoQuickSummary {
            branch: "main".into(),
            ..Default::default()
        };
        assert_eq!(clean.pending_count(true), 0);
        assert_eq!(clean.pending_count(false), 0);
        assert!(!clean.needs_attention(true));

        let untracked_only = RepoQuickSummary {
            branch: "main".into(),
            untracked: 3,
            ..Default::default()
        };
        assert_eq!(untracked_only.pending_count(true), 3);
        assert_eq!(untracked_only.pending_count(false), 0);
        assert!(untracked_only.needs_attention(true));
        assert!(!untracked_only.needs_attention(false));

        let ahead_only = RepoQuickSummary {
            branch: "feat".into(),
            ahead: 2,
            ..Default::default()
        };
        assert_eq!(ahead_only.pending_count(true), 0);
        assert!(ahead_only.needs_attention(true));
        assert!(ahead_only.needs_attention(false));

        let dirty = RepoQuickSummary {
            branch: "dev".into(),
            staged: 1,
            unstaged: 4,
            untracked: 2,
            conflicted: 1,
            behind: 1,
            ahead: 0,
        };
        assert_eq!(dirty.pending_count(true), 8);
        assert_eq!(dirty.pending_count(false), 6);
        assert!(dirty.needs_attention(true));
        assert!(dirty.needs_attention(false));
    }

    #[test]
    fn classify_git_error_identifies_common_recovery_hints() {
        let non_ff = "To https://github.com/AS82mr/BurgerClubES.git\n ! [rejected] main -> main (non-fast-forward)\nhint: Updates were rejected because the tip of your current branch is behind";
        assert_eq!(classify_git_error(non_ff), GitErrorHint::PushRejectedBehind);
        assert_eq!(classify_git_error("fatal: Authentication failed for 'https://github.com/a/b.git'"), GitErrorHint::AuthFailed);
        assert_eq!(classify_git_error("fatal: The current branch feat has no upstream branch."), GitErrorHint::NoUpstream);
        assert_eq!(classify_git_error("CONFLICT (content): Merge conflict in src/app.rs"), GitErrorHint::MergeConflict);
        assert_eq!(classify_git_error("error: Your local changes to the following files would be overwritten by merge"), GitErrorHint::DirtyWorktree);
        assert_eq!(classify_git_error("something totally unknown"), GitErrorHint::None);
        assert_eq!(
            classify_git_error("Unrelated histories detected: local 'main' (25 commits) and 'origin/main' (5 commits) share no common ancestor."),
            GitErrorHint::UnrelatedHistories
        );
        assert_eq!(
            classify_git_error("There is no tracking information for the current branch. Please specify which branch you want to rebase against."),
            GitErrorHint::NoTrackingBranch
        );
    }

    #[test]
    fn detects_unrelated_histories_and_recovers_via_backup_or_force_lease() {
        let bare = make_temp_dir("unrel_bare");
        let bare_s = bare.to_str().unwrap();
        assert!(run_git(&["init", "--bare", "-b", "main"], Some(bare_s)).unwrap().status.success());

        // Repo A populates origin/main with 1 root commit
        let a = make_temp_dir("unrel_a");
        let a_s = a.to_str().unwrap();
        assert!(run_git(&["init", "-b", "main"], Some(a_s)).unwrap().status.success());
        let _ = run_git(&["config", "user.name", "T"], Some(a_s));
        let _ = run_git(&["config", "user.email", "t@e.com"], Some(a_s));
        std::fs::write(a.join("remote.txt"), "remote\n").unwrap();
        assert!(run_git(&["add", "."], Some(a_s)).unwrap().status.success());
        assert!(run_git(&["commit", "-m", "remote root"], Some(a_s)).unwrap().status.success());
        assert!(run_git(&["remote", "add", "origin", bare_s], Some(a_s)).unwrap().status.success());
        assert!(run_git(&["push", "-u", "origin", "main"], Some(a_s)).unwrap().status.success());

        // Repo B creates 2 unrelated local commits & points origin to bare
        let b = make_temp_dir("unrel_b");
        let b_s = b.to_str().unwrap();
        assert!(run_git(&["init", "-b", "main"], Some(b_s)).unwrap().status.success());
        let _ = run_git(&["config", "user.name", "T"], Some(b_s));
        let _ = run_git(&["config", "user.email", "t@e.com"], Some(b_s));
        std::fs::write(b.join("local.txt"), "one\n").unwrap();
        assert!(run_git(&["add", "."], Some(b_s)).unwrap().status.success());
        assert!(run_git(&["commit", "-m", "local root"], Some(b_s)).unwrap().status.success());
        std::fs::write(b.join("local.txt"), "two\n").unwrap();
        assert!(run_git(&["add", "."], Some(b_s)).unwrap().status.success());
        assert!(run_git(&["commit", "-m", "local second"], Some(b_s)).unwrap().status.success());
        assert!(run_git(&["remote", "add", "origin", bare_s], Some(b_s)).unwrap().status.success());

        // 1. Push must diagnose UnrelatedHistories
        let p_res = push(b_s, "main", true);
        assert!(!p_res.ok);
        assert_eq!(classify_git_error(&p_res.message), GitErrorHint::UnrelatedHistories, "msg={}", p_res.message);

        // 2. Pull & Push must refuse cleanly with zero active rebase state
        let prb = pull_rebase_and_push(b_s, "main");
        assert!(!prb.ok);
        assert_eq!(classify_git_error(&prb.message), GitErrorHint::UnrelatedHistories, "msg={}", prb.message);
        assert!(!b.join(".git").join("rebase-merge").exists());

        // 3. Safe backup push switches to local main-local & pushes origin/main-local cleanly
        let bak = push_to_backup_branch(b_s, "main");
        assert!(bak.ok, "backup push failed: {}", bak.message);
        assert!(run_git(&["rev-parse", "--verify", "refs/heads/main-local"], Some(bare_s)).unwrap().status.success());
        assert!(run_git(&["rev-parse", "--verify", "refs/heads/main-local"], Some(b_s)).unwrap().status.success());
        let brs = list_branches(b_s);
        assert!(brs.iter().any(|br| br.name == "main-local" && br.current && !br.remote_only), "branches={brs:?}");

        // Switch back to main and ensure remote-only branch surfaces in list_branches
        assert!(run_git(&["checkout", "main"], Some(b_s)).unwrap().status.success());
        assert!(run_git(&["branch", "-D", "main-local"], Some(b_s)).unwrap().status.success());
        let brs2 = list_branches(b_s);
        assert!(brs2.iter().any(|br| br.name == "main-local" && br.remote_only), "remote-only missing: {brs2:?}");
        let co_rem = checkout_branch(b_s, "main-local", false);
        assert!(co_rem.ok, "remote checkout failed: {}", co_rem.message);
        assert!(run_git(&["checkout", "main"], Some(b_s)).unwrap().status.success());

        // 4. Force-with-lease overwrite succeeds cleanly
        let ov = force_push_overwrite(b_s, "main");
        assert!(ov.ok, "overwrite failed: {}", ov.message);
        assert_eq!(check_unrelated_history(b_s, "main"), None);

        let _ = std::fs::remove_dir_all(&bare);
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }
}
