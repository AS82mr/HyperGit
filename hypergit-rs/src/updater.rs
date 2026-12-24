//! Zero-dependency in-app updater powered by GitHub Releases + pure-Rust SHA-256 verification.
//!
//! Checks `https://api.github.com/repos/AS82mr/HyperGit/releases`, verifies downloaded
//! `hypergit.exe` against `SHA256SUMS.txt` when present, swaps the binary atomically,
//! updates RustyFiles' `installed.json` version (when installed via the Add-ons Store),
//! and relaunches the updated binary directly without touching user configs or spawning
//! `explorer.exe`.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_SLUG: &str = "AS82mr/HyperGit";
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    #[allow(dead_code)]
    pub tag: String,
    pub prerelease: bool,
    pub notes_url: String,
    pub exe_url: String,
    pub sha256_url: Option<String>,
}

#[derive(Clone, Debug)]
pub enum CheckResult {
    UpToDate { current: String },
    Available(UpdateInfo),
    Error(String),
}

fn parse_semver(s: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let (core, pre) = match trimmed.split_once('-') {
        Some((c, p)) => (c, Some(p.split('+').next().unwrap_or(p).to_string())),
        None => (trimmed.split('+').next().unwrap_or(trimmed), None),
    };
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u64>().ok()?;
    let min = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let pat = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((maj, min, pat, pre))
}

fn cmp_prerelease(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ia = a.split('.');
    let mut ib = b.split('.');
    loop {
        match (ia.next(), ib.next()) {
            (Some(sa), Some(sb)) => {
                let ord = match (sa.parse::<u64>(), sb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => std::cmp::Ordering::Less,
                    (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
                    (Err(_), Err(_)) => sa.cmp(sb),
                };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (None, None) => return std::cmp::Ordering::Equal,
        }
    }
}

pub fn cmp_semver(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let (amaj, amin, apat, apre) = parse_semver(a)?;
    let (bmaj, bmin, bpat, bpre) = parse_semver(b)?;
    let core = (amaj, amin, apat).cmp(&(bmaj, bmin, bpat));
    if core != std::cmp::Ordering::Equal {
        return Some(core);
    }
    Some(match (apre.as_deref(), bpre.as_deref()) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(pa), Some(pb)) => cmp_prerelease(pa, pb),
    })
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    cmp_semver(candidate, current) == Some(std::cmp::Ordering::Greater)
}

/// Pure-Rust FIPS 180-4 SHA-256 digest (hex lowercase).
pub fn sha256_bytes(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Could not read file for verification: {e}"))?;
    Ok(sha256_bytes(&bytes))
}

fn curl_fetch(url: &str, out_file: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-fsSL",
        "--connect-timeout",
        "10",
        "--max-time",
        "120",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: HyperGit-Updater",
    ]);
    if let Some(out) = out_file {
        cmd.arg("-o").arg(out);
    }
    cmd.arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().map_err(|e| format!("Could not run curl.exe: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() { "Network request failed.".into() } else { err });
    }
    Ok(output.stdout)
}

fn parse_release_entry(val: &serde_json::Value) -> Option<UpdateInfo> {
    if val.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    let tag = val.get("tag_name").and_then(|v| v.as_str())?.trim().to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    parse_semver(&version)?;
    let prerelease = val.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false);
    let notes_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/AS82mr/HyperGit/releases")
        .to_string();

    let assets = val.get("assets")?.as_array()?;
    let mut exe_url = None;
    let mut sha256_url = None;
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let dl = a.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
        if dl.is_empty() {
            continue;
        }
        if name.eq_ignore_ascii_case("hypergit.exe") {
            exe_url = Some(dl.to_string());
        } else if name.eq_ignore_ascii_case("SHA256SUMS.txt") {
            sha256_url = Some(dl.to_string());
        }
    }
    Some(UpdateInfo {
        version,
        tag,
        prerelease,
        notes_url,
        exe_url: exe_url?,
        sha256_url,
    })
}

pub fn check_for_updates(include_beta: bool) -> CheckResult {
    let url = if include_beta {
        format!("https://api.github.com/repos/{REPO_SLUG}/releases?per_page=12")
    } else {
        format!("https://api.github.com/repos/{REPO_SLUG}/releases/latest")
    };

    let raw = match curl_fetch(&url, None) {
        Ok(b) => b,
        Err(e) => return CheckResult::Error(e),
    };
    let json: serde_json::Value = match serde_json::from_slice(&raw) {
        Ok(v) => v,
        Err(e) => return CheckResult::Error(format!("Invalid release metadata: {e}")),
    };

    let best: Option<UpdateInfo> = if include_beta {
        let Some(arr) = json.as_array() else {
            return CheckResult::Error("Unexpected release list format.".into());
        };
        let mut pick: Option<UpdateInfo> = None;
        for entry in arr {
            if let Some(info) = parse_release_entry(entry) {
                let take = match pick.as_ref() {
                    None => true,
                    Some(prev) => is_newer(&info.version, &prev.version),
                };
                if take {
                    pick = Some(info);
                }
            }
        }
        pick
    } else {
        parse_release_entry(&json)
    };

    match best {
        Some(info) if is_newer(&info.version, CURRENT_VERSION) => CheckResult::Available(info),
        _ => CheckResult::UpToDate { current: CURRENT_VERSION.to_string() },
    }
}

fn parse_expected_sha256(sums_text: &str, filename: &str) -> Option<String> {
    let target = filename.to_ascii_lowercase();
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next().unwrap_or("").trim_start_matches('*').to_ascii_lowercase();
        if name == target && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn sync_rustyfiles_installed_json(exe_dir: &Path, new_version: &str) {
    let inst = exe_dir.join("installed.json");
    if !inst.is_file() {
        return;
    }
    let Ok(raw) = fs::read_to_string(&inst) else {
        return;
    };
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    if let Some(obj) = val.as_object_mut() {
        obj.insert("version".to_string(), serde_json::Value::String(new_version.to_string()));
        if let Ok(pretty) = serde_json::to_string_pretty(&val) {
            let tmp = inst.with_extension("json.tmp");
            if fs::write(&tmp, pretty).is_ok() {
                let _ = fs::rename(&tmp, &inst);
            }
        }
    }
}

pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let old = dir.join("hypergit.exe.old");
            if old.exists() {
                let _ = fs::remove_file(&old);
            }
            let tmp = dir.join("hypergit.exe.new");
            if tmp.exists() {
                let _ = fs::remove_file(&tmp);
            }
        }
    }
}

/// Download, verify SHA-256, atomically swap `hypergit.exe`, update RustyFiles `installed.json`
/// if present, and spawn the updated binary directly with `--wait-pid <pid> --show`.
pub fn download_and_install(info: &UpdateInfo) -> Result<String, String> {
    let exe_path = std::env::current_exe().map_err(|e| format!("Could not resolve executable path: {e}"))?;
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| "Executable has no parent folder.".to_string())?;
    let new_path = exe_dir.join("hypergit.exe.new");
    let old_path = exe_dir.join("hypergit.exe.old");

    if new_path.exists() {
        let _ = fs::remove_file(&new_path);
    }
    curl_fetch(&info.exe_url, Some(&new_path))?;

    let meta = fs::metadata(&new_path).map_err(|e| format!("Downloaded binary unreadable: {e}"))?;
    if meta.len() < 1_000_000 {
        let _ = fs::remove_file(&new_path);
        return Err("Downloaded file is unexpectedly small — aborted.".into());
    }
    {
        use std::io::Read;
        let mut magic = [0u8; 2];
        let ok_mz = fs::File::open(&new_path)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_ok()
            && &magic == b"MZ";
        if !ok_mz {
            let _ = fs::remove_file(&new_path);
            return Err("Downloaded file is not a valid Windows executable — aborted.".into());
        }
    }

    if let Some(ref sums_url) = info.sha256_url {
        let sums_raw = curl_fetch(sums_url, None)?;
        let sums_txt = String::from_utf8_lossy(&sums_raw);
        if let Some(expected) = parse_expected_sha256(&sums_txt, "hypergit.exe") {
            let actual = sha256_file(&new_path)?;
            if actual != expected {
                let _ = fs::remove_file(&new_path);
                return Err("SHA-256 verification failed — update discarded for safety.".into());
            }
        }
    }

    if old_path.exists() {
        let _ = fs::remove_file(&old_path);
    }
    fs::rename(&exe_path, &old_path)
        .map_err(|e| format!("Could not move current binary aside (check permissions): {e}"))?;
    if let Err(e) = fs::rename(&new_path, &exe_path) {
        let _ = fs::rename(&old_path, &exe_path);
        return Err(format!("Could not install new binary (rolled back): {e}"));
    }

    // Keep RustyFiles Add-ons Store metadata in sync when installed under RustyFiles
    sync_rustyfiles_installed_json(exe_dir, &info.version);

    // Direct spawn — NEVER explorer.exe so RustyFiles never pops open a stray window!
    Command::new(&exe_path)
        .args(["--wait-pid", &std::process::id().to_string(), "--show"])
        .spawn()
        .map_err(|e| format!("Updated to v{}, please relaunch manually: {e}", info.version))?;

    Ok(info.version.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering() {
        assert!(is_newer("1.0.2", "1.0.1"));
        assert!(is_newer("v1.1.0", "1.0.9"));
        assert!(is_newer("1.0.2", "1.0.2-beta.1"));
        assert!(is_newer("1.0.2-beta.10", "1.0.2-beta.2"));
        assert!(!is_newer("1.0.1", "1.0.1"));
        assert!(!is_newer("1.0.0-beta.1", "1.0.0"));
        assert!(!is_newer("0.9.1", "1.0.1"));
    }

    #[test]
    fn sha256_nist_vectors() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
