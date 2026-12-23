use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::git::{OpResult, run_git};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug, Default)]
pub struct AuthStatus {
    pub gcm_available: bool,
    pub gcm_version: String,
    pub effective_helper: String,
    pub using_manager: bool,
    pub global_override_store: bool,
    pub has_plaintext_credentials: bool,
    pub accounts: Vec<String>,
    pub global_github_user: String,
    pub local_github_user: String,
    pub user_name: String,
    pub user_email: String,
    pub ssh_keys: Vec<String>,
}

pub fn find_gcm() -> Option<String> {
    for c in [
        r"C:\Program Files\Git\mingw64\bin\git-credential-manager.exe",
        r"C:\Program Files\Git\mingw32\bin\git-credential-manager.exe",
        r"C:\Program Files (x86)\Git\mingw64\bin\git-credential-manager.exe",
    ] {
        if Path::new(c).is_file() {
            return Some(c.to_string());
        }
    }
    None
}

fn run_gcm(gcm: &str, args: &[&str], interactive: bool, stdin_payload: Option<&str>) -> std::io::Result<std::process::Output> {
    let mut cmd = Command::new(gcm);
    cmd.args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    if interactive {
        cmd.env_remove("GIT_TERMINAL_PROMPT").env("GCM_INTERACTIVE", "always");
    } else {
        cmd.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never");
    }
    if stdin_payload.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn()?;
    if let Some(payload) = stdin_payload {
        if let Some(mut si) = child.stdin.take() {
            let _ = si.write_all(payload.as_bytes());
        }
    }
    child.wait_with_output()
}

pub fn get_status(repo_root: &str) -> AuthStatus {
    let mut st = AuthStatus::default();
    if let Ok(out) = run_git(&["config", "--show-origin", "--get-all", "credential.helper"], None) {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let mut parts = line.splitn(2, '\t');
                let origin = parts.next().unwrap_or("").to_ascii_lowercase().replace('\\', "/");
                let helper = parts.next().unwrap_or("").trim().to_string();
                if !helper.is_empty() {
                    if helper.to_ascii_lowercase().starts_with("store") && origin.contains(".gitconfig") {
                        st.global_override_store = true;
                    }
                    st.effective_helper = helper;
                }
            }
        }
    }
    st.using_manager = st.effective_helper.to_ascii_lowercase().contains("manager");

    if let Some(gcm) = find_gcm() {
        st.gcm_available = true;
        if let Ok(o) = run_gcm(&gcm, &["--version"], false, None) {
            if o.status.success() {
                let v = String::from_utf8_lossy(&o.stdout);
                st.gcm_version = v.trim().split('+').next().unwrap_or("").to_string();
            }
        }
        if let Ok(o) = run_gcm(&gcm, &["github", "list"], false, None) {
            if o.status.success() {
                st.accounts = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
            }
        }
    }

    st.user_name = run_git(&["config", "--global", "user.name"], None)
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    st.user_email = run_git(&["config", "--global", "user.email"], None)
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    st.global_github_user = run_git(&["config", "--global", "credential.https://github.com.username"], None)
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    if !repo_root.is_empty() {
        st.local_github_user = run_git(&["config", "--local", "credential.https://github.com.username"], Some(repo_root))
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
    }

    if let Some(home) = dirs::home_dir() {
        let cred = home.join(".git-credentials");
        if let Ok(raw) = std::fs::read_to_string(cred) {
            st.has_plaintext_credentials = !raw.trim().is_empty();
        }
        if let Ok(rd) = std::fs::read_dir(home.join(".ssh")) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()) == Some("pub") {
                    if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                        st.ssh_keys.push(n.to_string());
                    }
                }
            }
            st.ssh_keys.sort();
        }
    }
    st
}

pub fn fix_credential_helper() -> OpResult {
    if find_gcm().is_none() {
        return OpResult::err("Git Credential Manager not found.", false);
    }
    match run_git(&["config", "--global", "credential.helper", "manager"], None) {
        Ok(o) if o.status.success() => {
            let _ = run_git(&["config", "--global", "credential.https://github.com.provider", "github"], None);
            OpResult::ok("Switched Git to Windows Credential Manager (encrypted vault)!")
        }
        Ok(o) => OpResult::err(String::from_utf8_lossy(&o.stderr).trim(), false),
        Err(e) => OpResult::err(e.to_string(), false),
    }
}

pub fn archive_plaintext_credentials() -> OpResult {
    let Some(home) = dirs::home_dir() else {
        return OpResult::err("Home directory unavailable.", false);
    };
    let cred = home.join(".git-credentials");
    if !cred.exists() {
        return OpResult::ok("No plaintext ~/.git-credentials found.");
    }
    let bak = home.join(".git-credentials.bak");
    let _ = std::fs::remove_file(&bak);
    match std::fs::rename(&cred, &bak) {
        Ok(()) => OpResult::ok("Backed up plaintext credentials to ~/.git-credentials.bak"),
        Err(e) => OpResult::err(e.to_string(), false),
    }
}

pub fn login_browser() -> OpResult {
    let Some(gcm) = find_gcm() else {
        return OpResult::err("Git Credential Manager not found.", false);
    };
    let _ = fix_credential_helper();
    match run_gcm(&gcm, &["github", "login"], true, None) {
        Ok(o) if o.status.success() => OpResult::ok("GitHub account linked in Windows Credential Manager!"),
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            OpResult::err(if err.is_empty() { "Browser sign-in cancelled.".into() } else { err }, false)
        }
        Err(e) => OpResult::err(e.to_string(), false),
    }
}

pub fn save_pat(user: &str, token: &str) -> OpResult {
    let u = user.trim();
    let t = token.trim();
    if u.is_empty() || t.is_empty() {
        return OpResult::err("Enter both GitHub username and token.", false);
    }
    let Some(gcm) = find_gcm() else {
        return OpResult::err("Git Credential Manager not found.", false);
    };
    let _ = fix_credential_helper();
    let payload = format!("protocol=https\nhost=github.com\nusername={u}\npassword={t}\n\n");
    match run_gcm(&gcm, &["store"], false, Some(&payload)) {
        Ok(o) if o.status.success() => OpResult::ok(format!("Saved token securely for @{u} in vault.")),
        Ok(o) => OpResult::err(String::from_utf8_lossy(&o.stderr).trim(), false),
        Err(e) => OpResult::err(e.to_string(), false),
    }
}

pub fn logout(account: &str) -> OpResult {
    let Some(gcm) = find_gcm() else {
        return OpResult::err("Git Credential Manager not found.", false);
    };
    match run_gcm(&gcm, &["github", "logout", account], false, None) {
        Ok(o) if o.status.success() => OpResult::ok(format!("Removed @{account} from vault.")),
        Ok(o) => OpResult::err(String::from_utf8_lossy(&o.stderr).trim(), false),
        Err(e) => OpResult::err(e.to_string(), false),
    }
}

pub fn bind_account(user: &str, local: bool, repo_root: &str) -> OpResult {
    let args = ["config", if local { "--local" } else { "--global" }, "credential.https://github.com.username", user];
    let cwd = if local && !repo_root.is_empty() { Some(repo_root) } else { None };
    match run_git(&args, cwd) {
        Ok(o) if o.status.success() => {
            if local {
                OpResult::ok(format!("This repo will push/pull as @{user}."))
            } else {
                OpResult::ok(format!("Default GitHub account set to @{user}."))
            }
        }
        Ok(o) => OpResult::err(String::from_utf8_lossy(&o.stderr).trim(), false),
        Err(e) => OpResult::err(e.to_string(), false),
    }
}

pub fn save_identity(name: &str, email: &str, local: bool, repo_root: &str) -> OpResult {
    let n = name.trim();
    let e = email.trim();
    if n.is_empty() || e.is_empty() {
        return OpResult::err("Name and email are required.", false);
    }
    let scope = if local { "--local" } else { "--global" };
    let cwd = if local && !repo_root.is_empty() { Some(repo_root) } else { None };
    let r1 = run_git(&["config", scope, "user.name", n], cwd);
    let r2 = run_git(&["config", scope, "user.email", e], cwd);
    if matches!((&r1, &r2), (Ok(a), Ok(b)) if a.status.success() && b.status.success()) {
        OpResult::ok(format!("Saved identity ({}): {n}", if local { "repo" } else { "global" }))
    } else {
        OpResult::err("Failed to save git identity.", false)
    }
}

pub fn test_remote(repo_root: &str) -> OpResult {
    if repo_root.is_empty() {
        return OpResult::err("No active repository.", false);
    }
    match run_git(&["ls-remote", "--heads", "origin"], Some(repo_root)) {
        Ok(o) if o.status.success() => {
            let n = String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.trim().is_empty()).count();
            OpResult::ok(format!("Connected! Remote responded ({n} branches)."))
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            OpResult::err(if err.is_empty() { "Authentication failed.".into() } else { err }, true)
        }
        Err(e) => OpResult::err(e.to_string(), true),
    }
}

pub fn test_ssh() -> OpResult {
    let res = Command::new("ssh")
        .args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "git@github.com"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match res {
        Ok(o) => {
            let txt = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            let trimmed = txt.trim().to_string();
            if trimmed.to_ascii_lowercase().contains("successfully authenticated") {
                OpResult::ok(trimmed)
            } else {
                OpResult::err(if trimmed.is_empty() { "SSH auth failed.".into() } else { trimmed }, true)
            }
        }
        Err(e) => OpResult::err(e.to_string(), false),
    }
}
