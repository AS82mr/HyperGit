use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

static CONFIG_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_override_path(p: PathBuf) {
    let _ = CONFIG_OVERRIDE.set(p);
}

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Pure-Rust FIPS 180-4 SHA-256 digest (hex lowercase) used for isolated `--config` mutex naming.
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

fn default_true_hub() -> bool {
    true
}

fn default_saved_groups() -> Vec<String> {
    vec!["Work".into(), "Personal".into(), "OSS".into()]
}

fn default_font_scale() -> f32 {
    1.0
}

fn default_panel_width() -> f32 {
    414.0
}

fn default_panel_height() -> f32 {
    778.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockMode {
    Right,
    Left,
    Top,
    Float,
}

impl DockMode {
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "left" => Self::Left,
            "top" => Self::Top,
            "float" => Self::Float,
            _ => Self::Right,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
            Self::Top => "top",
            Self::Float => "float",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub track_rustyfiles: bool,
    pub pinned_open: bool,
    pub locked_repo: String,
    pub dock_mode: String,             // "right" | "left" | "top" | "float"
    pub dock_pos_frac: f32,            // 0.0..=1.0 along docked edge
    pub dock_mon_x: i32,               // monitor anchor X for edge-docked modes (-999999 = primary)
    pub dock_mon_y: i32,               // monitor anchor Y for edge-docked modes (-999999 = primary)
    pub auto_hide_pill: bool,          // auto-hide Right/Left/Top capsule like auto-hide taskbar
    pub auto_hide_invisible: bool,     // completely hide edge capsule (zero thin line) until edge hover
    pub float_x: i32,                  // screen X center for floating circle (-999999 = unset)
    pub float_y: i32,                  // screen Y center for floating circle (-999999 = unset)
    pub sync_rustyfiles_theme: bool,
    pub sync_rustyfiles_font: bool,
    #[serde(default)]
    pub custom_font: String,
    #[serde(default = "default_font_scale")]
    pub font_scale: f32,
    #[serde(default = "default_panel_width")]
    pub panel_width_px: f32,
    #[serde(default = "default_panel_height")]
    pub panel_height_px: f32,
    pub pure_black_notch: bool,        // Pure #000000 MacBook-style notch with no edges & indicators only
    pub rustyfiles_theme_pick: String, // "builtin:*" | "custom:<folder>" | "rf:<folder>"
    pub theme_override: String,        // "dark" | "light"
    pub glass_style: String,           // "hyperglass" | "liquid" | "obsidian" | "solid" | "oled"
    pub glass_opacity: f32,            // 0.52..=0.96 (Liquid Glass translucency)
    pub glass_sheen: f32,              // 0.0..=1.0 (Liquid Glass specular refraction sheen)
    pub motion_preset: String,         // "dynamic" | "snappy" | "reduced"
    pub hover_dwell_ms: u64,
    pub collapse_delay_ms: u64,
    pub edge_hotzone_px: f32,
    pub pill_height_px: f32,
    pub auto_refresh_sec: f32,
    pub default_push_set_upstream: bool,
    pub show_untracked: bool,
    pub confirm_discard: bool,
    pub diff_auto_unpin_on_leave: bool,
    pub language_override: String, // "auto" | "en" | "ko" | "es" | "fr" | "de" | "zh" | "ja" | "pt" | "tr" | "ru"
    #[serde(default = "default_true_hub")]
    pub sync_dcislands_hub: bool,
    pub pre_sync_theme_pick: String,
    pub pre_sync_theme_override: String,
    pub recent_repos: Vec<String>,
    pub pinned_repos: Vec<String>,
    pub ignored_repos: Vec<String>,
    pub repo_groups: HashMap<String, String>,
    #[serde(default = "default_saved_groups")]
    pub saved_groups: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            track_rustyfiles: true,
            pinned_open: false,
            locked_repo: String::new(),
            dock_mode: "right".into(),
            dock_pos_frac: 0.5,
            dock_mon_x: -999999,
            dock_mon_y: -999999,
            auto_hide_pill: false,
            auto_hide_invisible: false,
            float_x: -999999,
            float_y: -999999,
            sync_rustyfiles_theme: true,
            sync_rustyfiles_font: true,
            custom_font: String::new(),
            font_scale: 1.0,
            panel_width_px: 414.0,
            panel_height_px: 778.0,
            pure_black_notch: false,
            rustyfiles_theme_pick: "builtin:default".into(),
            theme_override: "dark".into(),
            glass_style: "liquid".into(),
            glass_opacity: 0.78,
            glass_sheen: 0.68,
            motion_preset: "dynamic".into(),
            hover_dwell_ms: 25,
            collapse_delay_ms: 340,
            edge_hotzone_px: 18.0,
            pill_height_px: 138.0,
            auto_refresh_sec: 2.0,
            default_push_set_upstream: true,
            show_untracked: true,
            confirm_discard: true,
            diff_auto_unpin_on_leave: false,
            language_override: "auto".into(),
            sync_dcislands_hub: true,
            pre_sync_theme_pick: String::new(),
            pre_sync_theme_override: String::new(),
            recent_repos: Vec::new(),
            pinned_repos: Vec::new(),
            ignored_repos: Vec::new(),
            repo_groups: HashMap::new(),
            saved_groups: default_saved_groups(),
        }
    }
}

impl Config {
    pub fn dock(&self) -> DockMode {
        DockMode::from_str(&self.dock_mode)
    }

    pub fn norm_repo_key(path: &str) -> String {
        path.trim().trim_end_matches(['\\', '/']).to_ascii_lowercase()
    }

    pub fn is_repo_pinned(&self, path: &str) -> bool {
        let key = Self::norm_repo_key(path);
        !key.is_empty() && self.pinned_repos.iter().any(|p| Self::norm_repo_key(p) == key)
    }

    pub fn is_repo_ignored(&self, path: &str) -> bool {
        let key = Self::norm_repo_key(path);
        !key.is_empty() && self.ignored_repos.iter().any(|p| Self::norm_repo_key(p) == key)
    }

    pub fn toggle_repo_ignored(&mut self, path: &str) -> bool {
        let key = Self::norm_repo_key(path);
        if key.is_empty() {
            return false;
        }
        if let Some(pos) = self.ignored_repos.iter().position(|p| Self::norm_repo_key(p) == key) {
            self.ignored_repos.remove(pos);
            false
        } else {
            self.ignored_repos.insert(0, path.trim().to_string());
            true
        }
    }

    pub fn toggle_repo_pin(&mut self, path: &str) -> bool {
        let key = Self::norm_repo_key(path);
        if key.is_empty() {
            return false;
        }
        if let Some(pos) = self.pinned_repos.iter().position(|p| Self::norm_repo_key(p) == key) {
            self.pinned_repos.remove(pos);
            false
        } else {
            self.pinned_repos.insert(0, path.trim().to_string());
            true
        }
    }

    pub fn repo_group(&self, path: &str) -> Option<&str> {
        let key = Self::norm_repo_key(path);
        self.repo_groups.get(&key).map(|s| s.as_str()).filter(|s| !s.is_empty())
    }

    pub fn cycle_repo_group(&mut self, path: &str) -> Option<String> {
        let key = Self::norm_repo_key(path);
        if key.is_empty() {
            return None;
        }
        if self.saved_groups.is_empty() {
            self.saved_groups = default_saved_groups();
        }
        let next = match self.repo_groups.get(&key).map(|s| s.as_str()) {
            None => Some(self.saved_groups[0].clone()),
            Some(cur) => {
                if let Some(idx) = self.saved_groups.iter().position(|g| g.eq_ignore_ascii_case(cur)) {
                    if idx + 1 < self.saved_groups.len() {
                        Some(self.saved_groups[idx + 1].clone())
                    } else {
                        None
                    }
                } else {
                    Some(self.saved_groups[0].clone())
                }
            }
        };
        match next.clone() {
            Some(g) => {
                self.repo_groups.insert(key, g);
            }
            None => {
                self.repo_groups.remove(&key);
            }
        }
        next
    }
}

pub fn config_path() -> PathBuf {
    if let Some(p) = CONFIG_OVERRIDE.get() {
        return p.clone();
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("hypergit")
        .join("config.json")
}

fn sanitize_loaded(mut cfg: Config) -> Config {
    if cfg.hover_dwell_ms >= 60 {
        cfg.hover_dwell_ms = 25;
    }
    // Migrate legacy surface & theme names to HyperGit's current schema
    cfg.glass_style = match cfg.glass_style.trim().to_ascii_lowercase().as_str() {
        "hyperglass" | "glass" => "hyperglass".into(),
        "liquid" | "frosted" | "acrylic" | "tint" | "tinted" => "liquid".into(),
        "auto" | "mica" | "micaalt" | "obsidian" => "obsidian".into(),
        "solid" => "solid".into(),
        "oled" | "oledblack" => "oled".into(),
        _ => "liquid".into(),
    };
    cfg.glass_opacity = cfg.glass_opacity.clamp(0.52, 0.96);
    cfg.glass_sheen = cfg.glass_sheen.clamp(0.0, 1.0);
    cfg.font_scale = cfg.font_scale.clamp(0.80, 1.50);
    cfg.panel_width_px = cfg.panel_width_px.clamp(360.0, 660.0);
    cfg.panel_height_px = cfg.panel_height_px.clamp(520.0, 1080.0);
    cfg.custom_font = cfg.custom_font.trim().to_string();
    if cfg.theme_override == "auto" {
        cfg.theme_override = "dark".into();
    }
    if matches!(cfg.rustyfiles_theme_pick.as_str(), "auto" | "none" | "") {
        cfg.rustyfiles_theme_pick = "builtin:default".into();
    } else if !cfg.rustyfiles_theme_pick.contains(':') {
        cfg.rustyfiles_theme_pick = format!("rf:{}", cfg.rustyfiles_theme_pick);
    }
    cfg
}

pub fn load() -> Config {
    let p = config_path();
    let bak = p.with_extension("json.bak");
    for candidate in [&p, &bak] {
        if let Ok(raw) = fs::read_to_string(candidate) {
            if let Ok(cfg) = serde_json::from_str::<Config>(&raw) {
                return sanitize_loaded(cfg);
            }
        }
    }
    Config::default()
}

pub fn save(cfg: &Config) {
    let p = config_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let tmp = p.with_extension("json.tmp");
        let bak = p.with_extension("json.bak");
        if fs::write(&tmp, json).is_ok() {
            if p.is_file() {
                let _ = fs::copy(&p, &bak);
            }
            let _ = fs::rename(&tmp, &p);
        }
    }
}

pub fn add_recent_repo(cfg: &mut Config, repo: &str) {
    let trimmed = repo.trim();
    if trimmed.is_empty() {
        return;
    }
    let norm = trimmed.to_ascii_lowercase();
    cfg.recent_repos.retain(|p| p.to_ascii_lowercase() != norm);
    cfg.recent_repos.insert(0, trimmed.to_string());
    cfg.recent_repos.truncate(40);
}

#[cfg(test)]
mod tests {
    use super::Config;

    #[test]
    fn toggle_repo_ignored_normalizes_case_and_trailing_slashes() {
        let mut cfg = Config::default();
        assert!(!cfg.is_repo_ignored(r"C:\Users\Dev\MyRepo\"));
        assert!(cfg.toggle_repo_ignored(r"C:\Users\Dev\MyRepo\"));
        assert!(cfg.is_repo_ignored(r"c:\users\dev\myrepo"));
        assert!(!cfg.toggle_repo_ignored(r"c:\users\dev\myrepo/"));
        assert!(!cfg.is_repo_ignored(r"C:\Users\Dev\MyRepo"));
    }

    #[test]
    fn sanitizes_font_scale_and_panel_dimensions() {
        let mut cfg = Config::default();
        cfg.font_scale = 9.0;
        cfg.panel_width_px = 100.0;
        cfg.panel_height_px = 5000.0;
        cfg.custom_font = "  JetBrains Mono  ".into();
        let out = super::sanitize_loaded(cfg);
        assert_eq!(out.font_scale, 1.50);
        assert_eq!(out.panel_width_px, 360.0);
        assert_eq!(out.panel_height_px, 1080.0);
        assert_eq!(out.custom_font, "JetBrains Mono");
    }
}
