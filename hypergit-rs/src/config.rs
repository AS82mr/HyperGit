use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

static CONFIG_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_override_path(p: PathBuf) {
    let _ = CONFIG_OVERRIDE.set(p);
}

fn default_true() -> bool {
    true
}

fn default_saved_groups() -> Vec<String> {
    vec!["Work".into(), "Personal".into(), "OSS".into()]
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
    pub pure_black_notch: bool,        // Pure #000000 MacBook-style notch with no edges & indicators only
    pub rustyfiles_theme_pick: String, // "builtin:*" | "custom:<folder>" | "rf:<folder>"
    pub theme_override: String,        // "dark" | "light"
    pub glass_style: String,           // "obsidian" | "liquid" | "tinted" | "solid" | "oled"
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
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    pub auto_install_updates: bool,
    pub beta_updates: bool,
    pub pre_sync_theme_pick: String,
    pub pre_sync_theme_override: String,
    pub recent_repos: Vec<String>,
    pub pinned_repos: Vec<String>,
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
            sync_rustyfiles_font: false,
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
            auto_check_updates: true,
            auto_install_updates: false,
            beta_updates: false,
            pre_sync_theme_pick: String::new(),
            pre_sync_theme_override: String::new(),
            recent_repos: Vec::new(),
            pinned_repos: Vec::new(),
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
    // Migrate legacy v0.3–v0.7 surface & theme names to HyperGit's standalone schema
    cfg.glass_style = match cfg.glass_style.trim().to_ascii_lowercase().as_str() {
        "auto" | "mica" | "micaalt" => "obsidian".into(),
        "liquid" | "frosted" | "acrylic" => "liquid".into(),
        "hyperglass" | "glass" | "tint" | "tinted" => "tinted".into(),
        "oledblack" => "oled".into(),
        "obsidian" | "solid" | "oled" => cfg.glass_style.trim().to_ascii_lowercase(),
        _ => "obsidian".into(),
    };
    cfg.glass_opacity = cfg.glass_opacity.clamp(0.52, 0.96);
    cfg.glass_sheen = cfg.glass_sheen.clamp(0.0, 1.0);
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
