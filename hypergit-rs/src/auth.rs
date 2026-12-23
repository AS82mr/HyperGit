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
                let mut seen = Vec::<String>::new();
                for line in String::from_utf8_lossy(&o.stdout).lines() {
                    let acct = line.trim();
                    if !acct.is_empty() && !seen.iter().any(|s| s.eq_ignore_ascii_case(acct)) {
                        seen.push(acct.to_string());
                    }
                }
                st.accounts = seen;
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

/// Surgically delete duplicate Windows Credential Manager entries for a single GitHub account.
/// GCM can hold BOTH `git:https://github.com` (legacy/un-usernamed) AND
/// `git:https://<account>@github.com` for the same user, which previously made
/// `gcm github logout <account>` require two clicks to fully unlink.
#[cfg(windows)]
fn delete_github_vault_entries(account: &str) {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Security::Credentials::{
        CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredEnumerateW, CredFree,
    };
    use windows::core::PCWSTR;

    let acct_low = account.trim().to_ascii_lowercase();
    if acct_low.is_empty() {
        return;
    }
    let usernamed_target = format!("git:https://{acct_low}@github.com");

    unsafe {
        let mut count = 0u32;
        let mut creds_ptr: *mut *mut CREDENTIALW = std::ptr::null_mut();
        if CredEnumerateW(None, Default::default(), &mut count, &mut creds_ptr).is_err() || creds_ptr.is_null() {
            return;
        }
        let slice = std::slice::from_raw_parts(creds_ptr, count as usize);
        let mut to_delete: Vec<Vec<u16>> = Vec::new();
        for &entry_ptr in slice {
            if entry_ptr.is_null() {
                continue;
            }
            let entry = &*entry_ptr;
            if entry.Type != CRED_TYPE_GENERIC || entry.TargetName.is_null() {
                continue;
            }
            let target = wide_ptr_to_string(entry.TargetName.0);
            let target_low = target.trim().to_ascii_lowercase();
            let user_low = if entry.UserName.is_null() {
                String::new()
            } else {
                wide_ptr_to_string(entry.UserName.0).trim().to_ascii_lowercase()
            };
            let match_usernamed = target_low == usernamed_target || target_low.starts_with(&format!("{usernamed_target}/"));
            let match_legacy_same_user =
                (target_low == "git:https://github.com" || target_low.starts_with("git:https://github.com/"))
                    && user_low == acct_low;
            if match_usernamed || match_legacy_same_user {
                let mut w: Vec<u16> = target.encode_utf16().collect();
                w.push(0);
                to_delete.push(w);
            }
        }
        CredFree(creds_ptr as *const _);

        for wtarget in to_delete {
            let _ = CredDeleteW(PCWSTR(wtarget.as_ptr()), CRED_TYPE_GENERIC, None);
        }
    }

    unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
        let mut len = 0usize;
        while unsafe { *ptr.add(len) } != 0 {
            len += 1;
        }
        OsString::from_wide(unsafe { std::slice::from_raw_parts(ptr, len) })
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(not(windows))]
fn delete_github_vault_entries(_account: &str) {}

fn unset_matching_binding(account: &str, local: bool, repo_root: &str) {
    let scope = if local { "--local" } else { "--global" };
    let cwd = if local { Some(repo_root) } else { None };
    if local && repo_root.is_empty() {
        return;
    }
    if let Ok(out) = run_git(&["config", scope, "credential.https://github.com.username"], cwd) {
        if out.status.success() {
            let cur = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if cur.eq_ignore_ascii_case(account) {
                let _ = run_git(&["config", scope, "--unset-all", "credential.https://github.com.username"], cwd);
            }
        }
    }
}

pub fn logout(account: &str, repo_root: &str) -> OpResult {
    let acct = account.trim();
    if acct.is_empty() {
        return OpResult::err("Missing account name.", false);
    }
    let Some(gcm) = find_gcm() else {
        return OpResult::err("Git Credential Manager not found.", false);
    };

    // 1. Run GCM logout in a bounded loop (GCM removes only one matching vault target per call).
    for _ in 0..3 {
        let _ = run_gcm(&gcm, &["github", "logout", acct], false, None);
        let still_listed = run_gcm(&gcm, &["github", "list"], false, None)
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .any(|l| l.trim().eq_ignore_ascii_case(acct))
            })
            .unwrap_or(false);
        if !still_listed {
            break;
        }
    }

    // 2. Surgically sweep any leftover duplicate Windows Credential Manager entry for this exact user
    //    (e.g., both `git:https://github.com` and `git:https://<user>@github.com`).
    delete_github_vault_entries(acct);

    // 3. Clear stale default / repo username bindings that pointed to the removed account.
    unset_matching_binding(acct, false, "");
    unset_matching_binding(acct, true, repo_root);

    // 4. Verify the account is actually gone before reporting success.
    let remaining = run_gcm(&gcm, &["github", "list"], false, None)
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.trim().eq_ignore_ascii_case(acct))
        })
        .unwrap_or(false);

    if remaining {
        OpResult::err(format!("@{acct} is still present in Credential Manager. Check Windows Credential Manager."), false)
    } else {
        OpResult::ok(format!("Removed @{acct} completely from vault."))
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
