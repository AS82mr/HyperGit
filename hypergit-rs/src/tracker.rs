use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

use crate::git::find_repo_root;

#[derive(Clone, Debug, Deserialize)]
struct HistoryEntry {
    path: String,
    #[serde(default)]
    last_ms: u64,
}

#[derive(Clone, Debug)]
pub struct RecentRepo {
    pub name: String,
    pub path: String,
}

pub struct RustyFilesTracker {
    default_history_path: PathBuf,
    history_path: PathBuf,
    last_mtime: Option<SystemTime>,
    cached: Vec<HistoryEntry>,
}

impl RustyFilesTracker {
    pub fn new() -> Self {
        let default_history_path = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rustyfiles")
            .join("folder_history.json");
        Self {
            history_path: default_history_path.clone(),
            default_history_path,
            last_mtime: None,
            cached: Vec::new(),
        }
    }

    fn resolve_history_path(&self, exe_path: Option<&Path>) -> PathBuf {
        if let Some(exe) = exe_path {
            for candidate in portable_history_candidates(exe) {
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
        if self.default_history_path.is_file() {
            return self.default_history_path.clone();
        }
        self.history_path.clone()
    }

    fn load_history(&mut self, exe_path: Option<&Path>) -> &[HistoryEntry] {
        let resolved = self.resolve_history_path(exe_path);
        if resolved != self.history_path {
            self.history_path = resolved;
            self.last_mtime = None;
        }
        let Ok(meta) = fs::metadata(&self.history_path) else {
            return &self.cached;
        };
        let mtime = meta.modified().ok();
        if mtime.is_some() && mtime == self.last_mtime {
            return &self.cached;
        }
        if let Ok(raw) = fs::read_to_string(&self.history_path) {
            if let Ok(mut list) = serde_json::from_str::<Vec<HistoryEntry>>(&raw) {
                list.sort_by(|a, b| b.last_ms.cmp(&a.last_ms));
                self.cached = list;
                self.last_mtime = mtime;
            }
        }
        &self.cached
    }

    fn match_title(raw_title: &str, history: &[HistoryEntry]) -> Option<String> {
        let name = strip_rf_suffix(raw_title)?.trim();
        if name.is_empty() {
            return None;
        }
        if name.len() >= 3 && name.as_bytes()[1] == b':' && Path::new(name).is_dir() {
            return Some(name.to_string());
        }
        if let Some(drive) = extract_drive_root(name) {
            if Path::new(&drive).is_dir() {
                return Some(drive);
            }
        }
        let low = name.to_ascii_lowercase();
        for e in history {
            let p = Path::new(&e.path);
            let base = p
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_else(|| e.path.to_ascii_lowercase());
            if base == low && p.is_dir() {
                return Some(e.path.clone());
            }
        }
        if let Some(home) = dirs::home_dir() {
            let candidate = match low.as_str() {
                "desktop" => Some(home.join("Desktop")),
                "downloads" => Some(home.join("Downloads")),
                "documents" => Some(home.join("Documents")),
                "pictures" => Some(home.join("Pictures")),
                "music" => Some(home.join("Music")),
                "videos" => Some(home.join("Videos")),
                _ => None,
            };
            if let Some(c) = candidate {
                if c.is_dir() {
                    return Some(c.to_string_lossy().to_string());
                }
            }
        }
        None
    }

    pub fn active_directory(&mut self) -> (Option<String>, &'static str) {
        let (fg_title, all_titles, exe_path) = enum_rustyfiles_titles();
        let history = self.load_history(exe_path.as_deref());

        if let Some(ref fg) = fg_title {
            if let Some(m) = Self::match_title(fg, history) {
                return (Some(m), "rustyfiles-focus");
            }
        }
        if let Some(first) = all_titles.first() {
            if let Some(m) = Self::match_title(first, history) {
                return (Some(m), "rustyfiles");
            }
        }
        for e in history.iter().take(5) {
            if Path::new(&e.path).is_dir() {
                return (Some(e.path.clone()), "rustyfiles-history");
            }
        }
        (None, "none")
    }

    pub fn recent_git_repos(&mut self, extra: &[String], limit: usize) -> Vec<RecentRepo> {
        let history = self.load_history(None);
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        let iter = extra.iter().map(|s| s.as_str()).chain(history.iter().map(|e| e.path.as_str()));
        for candidate in iter {
            let Some(root) = find_repo_root(candidate) else {
                continue;
            };
            let key = root.to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let name = Path::new(&root)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&root)
                .to_string();
            out.push(RecentRepo { name, path: root });
            if out.len() >= limit {
                break;
            }
        }
        out
    }
}

fn strip_rf_suffix(title: &str) -> Option<&str> {
    for sep in [" - rustyfiles", " — rustyfiles", " – rustyfiles"] {
        if title.len() >= sep.len() {
            let tail = &title[title.len() - sep.len()..];
            if tail.eq_ignore_ascii_case(sep) {
                return Some(&title[..title.len() - sep.len()]);
            }
        }
    }
    None
}

fn extract_drive_root(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if let Some(open) = trimmed.rfind('(') {
        if let Some(close) = trimmed[open..].find(')') {
            let inner = &trimmed[open + 1..open + close];
            if inner.len() == 2 && inner.as_bytes()[1] == b':' {
                return Some(format!("{}\\", inner.to_ascii_uppercase()));
            }
        }
    }
    None
}

fn portable_history_candidates(exe_path: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = exe_path.parent() {
        out.push(dir.join("data").join("folder_history.json"));
        if let Some(parent) = dir.parent() {
            out.push(parent.join("data").join("folder_history.json"));
        }
        out.push(dir.join("folder_history.json"));
    }
    out
}

#[cfg(windows)]
fn enum_rustyfiles_titles() -> (Option<String>, Vec<String>, Option<PathBuf>) {
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible,
    };
    use windows::core::{BOOL, PWSTR};

    struct Ctx {
        fg: HWND,
        fg_title: Option<String>,
        fg_exe: Option<PathBuf>,
        any_exe: Option<PathBuf>,
        titles: Vec<String>,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return BOOL(1);
            }
            let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return BOOL(1);
            };
            let mut buf = [0u16; 512];
            let mut sz = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(proc_h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut sz);
            let _ = CloseHandle(proc_h);
            if ok.is_err() {
                return BOOL(1);
            }
            let exe_raw = String::from_utf16_lossy(&buf[..sz as usize]);
            let exe = exe_raw.to_ascii_lowercase();
            if !exe.ends_with("\\rustyfiles.exe") && exe != "rustyfiles.exe" {
                return BOOL(1);
            }
            let ctx = &mut *(lparam.0 as *mut Ctx);
            let exe_path = PathBuf::from(&exe_raw);
            if hwnd == ctx.fg {
                ctx.fg_exe = Some(exe_path.clone());
            }
            if ctx.any_exe.is_none() {
                ctx.any_exe = Some(exe_path);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut tbuf = vec![0u16; (len + 1) as usize];
            let got = GetWindowTextW(hwnd, &mut tbuf);
            if got <= 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&tbuf[..got as usize]).trim().to_string();
            if strip_rf_suffix(&title).is_some() {
                if hwnd == ctx.fg {
                    ctx.fg_title = Some(title.clone());
                }
                ctx.titles.push(title);
            }
            BOOL(1)
        }
    }

    unsafe {
        let mut ctx = Ctx {
            fg: GetForegroundWindow(),
            fg_title: None,
            fg_exe: None,
            any_exe: None,
            titles: Vec::new(),
        };
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
        (ctx.fg_title, ctx.titles, ctx.fg_exe.or(ctx.any_exe))
    }
}

#[cfg(not(windows))]
fn enum_rustyfiles_titles() -> (Option<String>, Vec<String>, Option<PathBuf>) {
    (None, Vec::new(), None)
}
