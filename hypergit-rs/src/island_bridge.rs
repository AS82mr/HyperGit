//! Lightweight fire-and-forget bridge to the **dcIsland** Central Hub (`%APPDATA%\dcisland\hub.json`).
//!
//! Sends JSON-lines over loopback TCP (`127.0.0.1`) with a short connect timeout on a detached
//! worker thread so HyperGit has zero latency or dependency when dcIsland is not running.

use std::fs;
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct HubInfo {
    port: u16,
}

fn hub_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("dcisland").join("hub.json"))
}

fn read_hub_port() -> Option<u16> {
    let p = hub_file_path()?;
    let txt = fs::read_to_string(p).ok()?;
    let info: HubInfo = serde_json::from_str(&txt).ok()?;
    if info.port == 0 {
        None
    } else {
        Some(info.port)
    }
}

fn send_json_line(payload: serde_json::Value) {
    thread::spawn(move || {
        let Some(port) = read_hub_port() else {
            return;
        };
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(150)) else {
            return;
        };
        let _ = stream.set_write_timeout(Some(Duration::from_millis(200)));
        if let Ok(line) = serde_json::to_string(&payload) {
            let _ = stream.write_all(line.as_bytes());
            let _ = stream.write_all(b"\n");
            let _ = stream.flush();
        }
    });
}

/// Register HyperGit with the running dcIsland hub so it shows up in the Addons tab
/// and can be toggled/opened directly from the island.
pub fn register(version: &str, accent_hex: &str) {
    let exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    send_json_line(json!({
        "type": "register",
        "id": "hypergit",
        "name": "HyperGit",
        "version": version,
        "accent": accent_hex,
        "exe": exe,
        "toggle_args": ["--show"]
    }));
}

/// Push live repository / branch / dirty-file count to dcIsland.
pub fn send_activity(repo_name: &str, branch: &str, dirty_count: usize, accent_hex: &str) {
    let active = !repo_name.is_empty();
    let badge = if dirty_count > 0 {
        dirty_count.to_string()
    } else {
        String::new()
    };
    let subtitle = if branch.is_empty() {
        String::new()
    } else if dirty_count == 0 {
        format!("{branch} · clean")
    } else if dirty_count == 1 {
        format!("{branch} · 1 change")
    } else {
        format!("{branch} · {dirty_count} changes")
    };
    send_json_line(json!({
        "type": "activity",
        "id": "hypergit",
        "title": if repo_name.is_empty() { "Idle" } else { repo_name },
        "subtitle": subtitle,
        "badge": badge,
        "accent": accent_hex,
        "active": active
    }));
}

/// Pop a native Dynamic Island notification banner for commit, push, publish, or error events.
pub fn send_notify(title: &str, body: &str, accent_hex: &str) {
    if title.trim().is_empty() {
        return;
    }
    send_json_line(json!({
        "type": "notify",
        "id": "hypergit",
        "app": "HyperGit",
        "title": title,
        "body": body,
        "accent": accent_hex
    }));
}
