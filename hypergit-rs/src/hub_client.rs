//! Non-blocking loopback TCP client for the **dcIslands Hub** (`%APPDATA%\dcislands\hub.json`).
//!
//! Forwards HyperGit's registration, live active repo/branch/dirty badge, and toast
//! notifications to dcIslands using protocol v1 JSON-lines. Silently no-ops if dcIslands
//! isn't running — zero UI-thread blocking, zero network outside `127.0.0.1`.

use std::fs;
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct HubInfo {
    port: u16,
}

#[derive(Clone, Debug)]
enum OutMsg {
    Json(String),
}

pub struct HubClient {
    tx: Sender<OutMsg>,
    connected: Arc<AtomicBool>,
}

fn find_hub_port() -> Option<u16> {
    let base = dirs::config_dir()?;
    for dir in ["dcislands", "dcisland"] {
        let p: PathBuf = base.join(dir).join("hub.json");
        if let Ok(raw) = fs::read_to_string(&p) {
            if let Ok(info) = serde_json::from_str::<HubInfo>(&raw) {
                if info.port > 0 {
                    return Some(info.port);
                }
            }
        }
    }
    None
}

fn send_line_to_port(port: u16, line: &str) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(220)) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    writeln!(stream, "{line}").is_ok()
}

impl HubClient {
    pub fn start() -> Self {
        let (tx, rx) = channel::<OutMsg>();
        let connected = Arc::new(AtomicBool::new(false));
        let conn_bg = connected.clone();

        let _ = thread::Builder::new()
            .name("hypergit-hub-client".into())
            .spawn(move || {
                while let Ok(OutMsg::Json(line)) = rx.recv() {
                    if let Some(port) = find_hub_port() {
                        let ok = send_line_to_port(port, &line);
                        conn_bg.store(ok, Ordering::Relaxed);
                    } else {
                        conn_bg.store(false, Ordering::Relaxed);
                    }
                }
            });

        Self { tx, connected }
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn register(&self, version: &str, accent_hex: &str) {
        let exe = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let payload = serde_json::json!({
            "type": "register",
            "id": "hypergit",
            "name": "HyperGit",
            "version": version,
            "accent": accent_hex,
            "exe": exe,
            "toggle_args": ["--show"],
        });
        let _ = self.tx.send(OutMsg::Json(payload.to_string()));
    }

    pub fn activity(&self, repo_name: &str, branch: &str, dirty_count: usize, accent_hex: &str, active: bool) {
        let badge = if dirty_count > 0 { dirty_count.to_string() } else { String::new() };
        let payload = serde_json::json!({
            "type": "activity",
            "id": "hypergit",
            "title": if repo_name.is_empty() { "HyperGit" } else { repo_name },
            "subtitle": branch,
            "badge": badge,
            "accent": accent_hex,
            "active": active,
        });
        let _ = self.tx.send(OutMsg::Json(payload.to_string()));
    }

    pub fn notify(&self, title: &str, body: &str, accent_hex: &str) {
        let payload = serde_json::json!({
            "type": "notify",
            "id": "hypergit",
            "app": "HyperGit",
            "title": title,
            "body": body,
            "accent": accent_hex,
        });
        let _ = self.tx.send(OutMsg::Json(payload.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    #[test]
    fn sends_valid_hub_protocol_v1_json_line() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = thread::spawn(move || {
            let (sock, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(sock).read_line(&mut line).unwrap();
            line
        });

        let payload = serde_json::json!({
            "type": "notify",
            "id": "hypergit",
            "app": "HyperGit",
            "title": "Shipped to main!",
            "body": "All commits live.",
            "accent": "#34D399"
        });
        assert!(send_line_to_port(port, &payload.to_string()));
        let got = srv.join().unwrap();
        assert!(got.contains("\"type\":\"notify\""));
        assert!(got.contains("Shipped to main!"));
    }
}
