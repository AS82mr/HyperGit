//! Live `look.json` reader & watcher following rustyfiles' add-on look contract (`docs/addons.md`).
//!
//! Resolves `look.json` from:
//! 1. `RUSTYFILES_LOOK` environment variable (set by rustyfiles on **Open**)
//! 2. Two folders above the executable (`<addons folder>\look.json`, e.g. `hypergit\1.1.0\hypergit.exe`)
//! 3. `%LOCALAPPDATA%\rustyfiles-addons\look.json` (when started standalone from another folder)
//!
//! Also parses startup `--theme` and `--lang` arguments while quietly ignoring unknown flags.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CliLook {
    pub theme: Option<String>,
    pub lang: Option<String>,
}

static CLI_LOOK: OnceLock<CliLook> = OnceLock::new();

/// Parse `--theme` and `--lang` from CLI arguments; silently ignore all unknown flags.
pub fn parse_cli_args(args: &[String]) -> CliLook {
    let mut theme = None;
    let mut lang = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--theme" {
            if let Some(val) = args.get(i + 1) {
                let t = val.trim().to_ascii_lowercase();
                if !t.is_empty() && !t.starts_with('-') {
                    theme = Some(t);
                    i += 2;
                    continue;
                }
            }
        } else if let Some(val) = arg.strip_prefix("--theme=") {
            let t = val.trim().to_ascii_lowercase();
            if !t.is_empty() {
                theme = Some(t);
            }
        } else if arg == "--lang" {
            if let Some(val) = args.get(i + 1) {
                let l = val.trim().to_string();
                if !l.is_empty() && !l.starts_with('-') {
                    lang = Some(l);
                    i += 2;
                    continue;
                }
            }
        } else if let Some(val) = arg.strip_prefix("--lang=") {
            let l = val.trim().to_string();
            if !l.is_empty() {
                lang = Some(l);
            }
        }
        i += 1;
    }
    CliLook { theme, lang }
}

pub fn init_cli(cli: CliLook) {
    let _ = CLI_LOOK.set(cli);
}

pub fn cli_look() -> CliLook {
    CLI_LOOK.get().cloned().unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LookGlass {
    pub frost: u32,
    pub tint: u32,
    pub refraction: u32,
    pub saturation: u32,
    pub surface: u32,
}

impl Default for LookGlass {
    fn default() -> Self {
        Self {
            frost: 52,
            tint: 50,
            refraction: 67,
            saturation: 62,
            surface: 50,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LookColors {
    pub window: String,
    pub sidebar: String,
    pub content: String,
    pub card: String,
    pub text: String,
    pub text_secondary: String,
    pub text_tertiary: String,
    pub border: String,
    pub divider: String,
    pub accent: String,
    pub accent_text: String,
    pub hover: String,
    pub pressed: String,
    pub selection: String,
    pub danger: String,
}

fn default_text_percent() -> u32 {
    100
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LookFile {
    pub version: u32,
    pub theme: String,
    pub theme_setting: String,
    pub language: String,
    pub accent: String,
    pub font: String,
    #[serde(default = "default_text_percent")]
    pub text_percent: u32,
    pub material: String,
    pub glass: Option<LookGlass>,
    pub colors: LookColors,
}

impl Default for LookFile {
    fn default() -> Self {
        Self {
            version: 1,
            theme: "dark".into(),
            theme_setting: "system".into(),
            language: "en".into(),
            accent: String::new(),
            font: String::new(),
            text_percent: 100,
            material: "solid".into(),
            glass: None,
            colors: LookColors::default(),
        }
    }
}

/// Given an executable path like `<addons>\hypergit\1.1.0\hypergit.exe`, returns `<addons>\look.json`.
pub fn two_folders_above(exe: &Path) -> Option<PathBuf> {
    Some(exe.parent()?.parent()?.parent()?.join("look.json"))
}

/// Returns the candidate `look.json` path to watch.
pub fn resolve_look_path() -> Option<PathBuf> {
    if let Some(env_val) = std::env::var_os("RUSTYFILES_LOOK") {
        if !env_val.is_empty() {
            return Some(PathBuf::from(env_val));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = two_folders_above(&exe) {
            if p.is_file() {
                return Some(p);
            }
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        let p = local.join("rustyfiles-addons").join("look.json");
        if p.is_file() {
            return Some(p);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| two_folders_above(&exe))
}

pub fn load_look_from_path(path: &Path) -> Option<LookFile> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<LookFile>(&raw).ok()
}

pub fn load_current_look() -> Option<LookFile> {
    let path = resolve_look_path()?;
    load_look_from_path(&path)
}

pub struct LookWatcher {
    path: Option<PathBuf>,
    last_sig: Option<(Option<SystemTime>, u64)>,
    last_look: Option<LookFile>,
}

impl LookWatcher {
    pub fn new() -> Self {
        let path = resolve_look_path();
        let (last_sig, last_look) = match path.as_deref() {
            Some(p) => match fs::metadata(p) {
                Ok(meta) => {
                    let sig = (meta.modified().ok(), meta.len());
                    (Some(sig), load_look_from_path(p))
                }
                Err(_) => (None, None),
            },
            None => (None, None),
        };
        Self {
            path,
            last_sig,
            last_look,
        }
    }

    pub fn current(&self) -> Option<&LookFile> {
        self.last_look.as_ref()
    }

    /// Checks file metadata without locking `look.json` (so atomic renames always succeed).
    /// Returns `Some(new_look)` only when the parsed `LookFile` actually changed.
    pub fn poll_changed(&mut self) -> Option<Option<LookFile>> {
        let candidate = resolve_look_path();
        if candidate != self.path {
            self.path = candidate;
            self.last_sig = None;
        }
        let Some(ref p) = self.path else {
            if self.last_look.is_some() {
                self.last_look = None;
                self.last_sig = None;
                return Some(None);
            }
            return None;
        };

        let meta_sig = fs::metadata(p)
            .ok()
            .map(|m| (m.modified().ok(), m.len()));

        if meta_sig == self.last_sig {
            return None;
        }
        self.last_sig = meta_sig;

        let next = if meta_sig.is_some() {
            // If an atomic swap momentarily left invalid JSON, keep previous look rather than flashing.
            match load_look_from_path(p) {
                Some(lf) => Some(lf),
                None => {
                    self.last_sig = None;
                    return None;
                }
            }
        } else {
            None
        };

        if next != self.last_look {
            self.last_look = next.clone();
            return Some(next);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docs_addons_md_glass_sample_and_ignores_unknown_fields() {
        let raw = r##"{
          "version": 1,
          "theme": "dark",
          "theme_setting": "system",
          "language": "en",
          "accent": "#29F7FF",
          "font": "Segoe UI Variable Text",
          "text_percent": 100,
          "material": "glass",
          "glass": { "frost": 50, "tint": 50, "refraction": 50, "saturation": 50, "surface": 50 },
          "future_field": { "ignored": true },
          "colors": {
            "window": "#20202066",
            "sidebar": "#00000000",
            "content": "#14141473",
            "card": "#2C2C2C",
            "text": "#FFFFFFF0",
            "text_secondary": "#FFFFFFB3",
            "text_tertiary": "#FFFFFF75",
            "border": "#FFFFFF14",
            "divider": "#FFFFFF12",
            "accent": "#29F7FF",
            "accent_text": "#000000E6",
            "hover": "#FFFFFF0F",
            "pressed": "#FFFFFF1A",
            "selection": "#FFFFFF16",
            "danger": "#FF99A4",
            "new_color": "#123456"
          }
        }"##;
        let lf: LookFile = serde_json::from_str(raw).unwrap();
        assert_eq!(lf.version, 1);
        assert_eq!(lf.theme, "dark");
        assert_eq!(lf.material, "glass");
        assert_eq!(lf.text_percent, 100);
        assert_eq!(lf.font, "Segoe UI Variable Text");
        assert_eq!(lf.accent, "#29F7FF");
        assert_eq!(lf.glass, Some(LookGlass { frost: 50, tint: 50, refraction: 50, saturation: 50, surface: 50 }));
        assert_eq!(lf.colors.window, "#20202066");
        assert_eq!(lf.colors.accent_text, "#000000E6");
        assert_eq!(lf.colors.danger, "#FF99A4");
    }

    #[test]
    fn parses_black_solid_with_null_glass() {
        let raw = r##"{
          "version": 1,
          "theme": "black",
          "theme_setting": "black",
          "language": "tr",
          "accent": "#FFD000",
          "font": "Inter",
          "text_percent": 112,
          "material": "solid",
          "glass": null,
          "colors": { "window": "#000000", "text": "#FFFFFF" }
        }"##;
        let lf: LookFile = serde_json::from_str(raw).unwrap();
        assert_eq!(lf.theme, "black");
        assert_eq!(lf.material, "solid");
        assert!(lf.glass.is_none());
        assert_eq!(lf.text_percent, 112);
        assert_eq!(lf.language, "tr");
    }

    #[test]
    fn cli_args_ignore_unknown_flags_quietly() {
        let args: Vec<String> = [
            "--unknown-test",
            "foo",
            "--theme",
            "black",
            "--bar=123",
            "--lang",
            "de",
            "--another",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let parsed = parse_cli_args(&args);
        assert_eq!(parsed.theme.as_deref(), Some("black"));
        assert_eq!(parsed.lang.as_deref(), Some("de"));

        let eq_args: Vec<String> = ["--theme=light", "--lang=fr"].into_iter().map(String::from).collect();
        let parsed_eq = parse_cli_args(&eq_args);
        assert_eq!(parsed_eq.theme.as_deref(), Some("light"));
        assert_eq!(parsed_eq.lang.as_deref(), Some("fr"));
    }

    #[test]
    fn resolves_look_json_two_folders_above_exe() {
        let exe = Path::new(r"C:\addons\hypergit\1.1.0\hypergit.exe");
        assert_eq!(two_folders_above(exe), Some(PathBuf::from(r"C:\addons\look.json")));
    }
}
