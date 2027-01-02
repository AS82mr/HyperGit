use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use gpui_kit::{Hsla, rgb, rgba};

use crate::config::Config;
use crate::look::{self, LookFile, LookGlass};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMaterial {
    Glass,
    Mica,
    MicaAlt,
    Acrylic,
    Solid,
}

impl WindowMaterial {
    pub fn from_look_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "glass" => Self::Glass,
            "acrylic" => Self::Acrylic,
            "mica_alt" | "mica-alt" | "micaalt" => Self::MicaAlt,
            "mica" => Self::Mica,
            _ => Self::Solid,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Glass => "HyperGlass",
            Self::Mica => "Mica",
            Self::MicaAlt => "Mica Alt",
            Self::Acrylic => "Acrylic",
            Self::Solid => "Solid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeSource {
    BuiltIn,
    Custom,
    RustyFiles,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeEntry {
    pub id: String, // "builtin:default", "custom:<folder>", "rf:<folder>"
    pub label: String,
    pub source: ThemeSource,
    pub bg_hex: u32,
    pub accent_hex: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_hover: Hsla,
    pub accent_border: Hsla,
    pub accent_glow: Hsla,
    pub accent_fg: Hsla,
    pub panel_bg: Hsla,
    pub panel_header_tint: Hsla,
    pub specular_rim: Hsla,
    pub inner_rim: Hsla,
    pub liquid_lens_bg: Hsla,
    pub liquid_lens_rim: Hsla,
    pub liquid_lens_caustic: Hsla,
    pub liquid_caustic: Hsla,
    pub pill_bg: Hsla,
    pub input_bg: Hsla,
    pub surface: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub card_bg: Hsla,
    pub popover_bg: Hsla,
    pub tab_pill_bg: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_dim: Hsla,
    pub text_muted: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub warn: Hsla,
    pub warn_bg: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
    pub hunk: Hsla,
    pub accent_hex: String,
    pub rf_theme: String,
    pub rf_theme_folder: String,
    pub active_theme_id: String,
    pub active_theme_label: String,
    pub active_surface: String,
    pub active_surface_label: String,
    pub rf_font: String,
    pub rf_found: bool,
    pub is_liquid: bool,
    pub is_tinted: bool,
    pub is_oled: bool,
    pub font_family: Option<String>,
    pub material: WindowMaterial,
    pub glass_params: Option<LookGlass>,
    pub text_scale: f32,
    pub look_active: bool,
    pub language: String,
}

impl Palette {
    pub fn tr(&self, source: &'static str) -> &'static str {
        crate::i18n::tr(&self.language, source)
    }

    pub fn tr_format(&self, source: &str, arguments: &[&str]) -> String {
        crate::i18n::format(&self.language, source, arguments)
    }

    pub fn fs(&self, base: f32) -> gpui_kit::Pixels {
        gpui_kit::px((base * self.text_scale * 2.0).round() * 0.5)
    }
}

fn rustyfiles_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("rustyfiles")
}

pub fn hypergit_themes_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("hypergit")
        .join("themes")
}

pub fn ensure_themes_dir() -> PathBuf {
    let dir = hypergit_themes_dir();
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn clean_font_family_name(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_string();
    for suffix in ["(TrueType)", "(OpenType)", "(All res)"] {
        if let Some(pos) = s.find(suffix) {
            s.truncate(pos);
        }
    }
    if let Some(pos) = s.find(" & ") {
        s.truncate(pos);
    }
    let mut s = s.trim().to_string();
    if s.is_empty() || s.starts_with('@') {
        return None;
    }
    const STYLE_WORDS: &[&str] = &[
        "italic", "oblique", "bold", "semibold", "semi-bold", "demibold", "extrabold", "extra-bold",
        "ultrabold", "extralight", "extra-light", "ultralight", "light", "medium", "regular",
        "thin", "black", "heavy", "condensed", "narrow", "compressed", "expanded",
    ];
    loop {
        let trimmed = s.trim();
        let Some((head, tail)) = trimmed.rsplit_once(' ') else { break };
        if STYLE_WORDS.contains(&tail.to_ascii_lowercase().as_str()) && !head.trim().is_empty() {
            s = head.trim().to_string();
        } else {
            break;
        }
    }
    let out = s.trim().to_string();
    (!out.is_empty()).then_some(out)
}

pub fn list_system_fonts() -> Vec<String> {
    static FONTS: OnceLock<Vec<String>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut list: Vec<String> = Vec::new();
        #[cfg(windows)]
        unsafe {
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            use windows::Win32::System::Registry::{
                HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
            };
            use windows::core::{PCWSTR, PWSTR};

            let subkey: Vec<u16> = OsStr::new(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts")
                .encode_wide()
                .chain(Some(0))
                .collect();
            for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
                let mut hkey = Default::default();
                if RegOpenKeyExW(root, PCWSTR(subkey.as_ptr()), Some(0), KEY_READ, &mut hkey).is_err() {
                    continue;
                }
                let mut idx = 0u32;
                let mut name_buf = [0u16; 512];
                loop {
                    let mut name_len = name_buf.len() as u32;
                    let res = RegEnumValueW(
                        hkey,
                        idx,
                        Some(PWSTR(name_buf.as_mut_ptr())),
                        &mut name_len,
                        None,
                        None,
                        None,
                        None,
                    );
                    if res.is_err() {
                        break;
                    }
                    idx += 1;
                    let raw_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                    if let Some(fam) = clean_font_family_name(&raw_name) {
                        if seen.insert(fam.to_ascii_lowercase()) {
                            list.push(fam);
                        }
                    }
                }
                let _ = RegCloseKey(hkey);
            }
        }
        list.sort_by_key(|a| a.to_ascii_lowercase());
        list
    }).clone()
}

pub fn quick_fonts() -> Vec<String> {
    const PREFERRED: &[&str] = &[
        "Segoe UI Variable",
        "Segoe UI",
        "Inter",
        "JetBrains Mono",
        "Cascadia Code",
        "Cascadia Mono",
        "Consolas",
        "Fira Code",
        "Roboto",
        "SF Pro Display",
        "Bahnschrift",
        "Arial",
        "Verdana",
    ];
    let all = list_system_fonts();
    let mut out = Vec::new();
    for want in PREFERRED {
        if let Some(hit) = all.iter().find(|f| f.eq_ignore_ascii_case(want) || f.to_ascii_lowercase().starts_with(&want.to_ascii_lowercase())) {
            if !out.iter().any(|x: &String| x.eq_ignore_ascii_case(hit)) {
                out.push(hit.clone());
                if out.len() >= 8 {
                    break;
                }
            }
        }
    }
    out
}

pub fn pretty_theme_name(folder: &str) -> String {
    let clean = folder.split("--").last().unwrap_or(folder);
    clean
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chs = w.chars();
            match chs.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chs.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// HyperGit's surface finishes (HyperGlass uses rustyfiles' `rf-glass` backdrop shader).
pub fn normalize_surface(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
        "hyperglass" | "glass" => "hyperglass",
        "liquid" | "frosted" | "acrylic" | "tinted" | "tint" => "liquid",
        "solid" => "solid",
        "oled" | "oledblack" => "oled",
        _ => "obsidian",
    }
}

pub fn pretty_surface_name(s: &str) -> &'static str {
    match normalize_surface(s) {
        "hyperglass" => "HyperGlass",
        "obsidian" => "Obsidian",
        "liquid" => "Liquid",
        "solid" => "Solid",
        "oled" => "OLED",
        _ => "Obsidian",
    }
}

/// Parse `#RRGGBB` or `#RRGGBBAA` (with or without leading `#`) into `(rgb24, alpha8)`.
pub fn parse_hex_rgba(s: &str) -> Option<(u32, u8)> {
    let h = s.trim().trim_start_matches('#');
    if h.len() == 6 {
        let rgb24 = u32::from_str_radix(h, 16).ok()?;
        Some((rgb24, 0xFF))
    } else if h.len() == 8 {
        let rgb24 = u32::from_str_radix(&h[0..6], 16).ok()?;
        let a = u8::from_str_radix(&h[6..8], 16).ok()?;
        Some((rgb24, a))
    } else {
        None
    }
}

fn with_alpha(c: u32, a: u8) -> Hsla {
    rgba((c << 8) | (a as u32)).into()
}

fn blend_rgb(base: u32, tint: u32, amount: f32) -> u32 {
    let t = amount.clamp(0.0, 1.0);
    let br = ((base >> 16) & 0xFF) as f32;
    let bg = ((base >> 8) & 0xFF) as f32;
    let bb = (base & 0xFF) as f32;
    let tr = ((tint >> 16) & 0xFF) as f32;
    let tg = ((tint >> 8) & 0xFF) as f32;
    let tb = (tint & 0xFF) as f32;
    let r = (br + (tr - br) * t).round().clamp(0.0, 255.0) as u32;
    let g = (bg + (tg - bg) * t).round().clamp(0.0, 255.0) as u32;
    let b = (bb + (tb - bb) * t).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

fn luminance(c: u32) -> f32 {
    let r = ((c >> 16) & 0xFF) as f32;
    let g = ((c >> 8) & 0xFF) as f32;
    let b = (c & 0xFF) as f32;
    0.299 * r + 0.587 * g + 0.114 * b
}

fn builtin_themes(dark: bool) -> Vec<ThemeEntry> {
    vec![
        ThemeEntry {
            id: "builtin:oled".into(),
            label: "OLED".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: 0x000000,
            accent_hex: 0x00B7C3,
        },
        ThemeEntry {
            id: "builtin:pitch".into(),
            label: "Pitch Black".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: if dark { 0x050507 } else { 0xFAF8F2 },
            accent_hex: if dark { 0xFACC15 } else { 0xCA8A04 },
        },
        ThemeEntry {
            id: "builtin:default".into(),
            label: "Default".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: if dark { 0x0B0F15 } else { 0xEDF1F7 },
            accent_hex: 0x00B7C3,
        },
        ThemeEntry {
            id: "builtin:midnight".into(),
            label: "Midnight".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: if dark { 0x0B0E1D } else { 0xEEF0FA },
            accent_hex: 0x7C8CFF,
        },
        ThemeEntry {
            id: "builtin:amber".into(),
            label: "Amber".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: if dark { 0x12100E } else { 0xF7F4EF },
            accent_hex: 0xF59E0B,
        },
        ThemeEntry {
            id: "builtin:emerald".into(),
            label: "Emerald".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: if dark { 0x091310 } else { 0xECF6F2 },
            accent_hex: 0x10B981,
        },
        ThemeEntry {
            id: "builtin:rose".into(),
            label: "Rose".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: if dark { 0x140B10 } else { 0xFDF2F5 },
            accent_hex: 0xF43F5E,
        },
        ThemeEntry {
            id: "builtin:nord".into(),
            label: "Nord".into(),
            source: ThemeSource::BuiltIn,
            bg_hex: if dark { 0x11161F } else { 0xEEF3F8 },
            accent_hex: 0x38BDF8,
        },
    ]
}

fn scan_theme_dir(dir: PathBuf, source: ThemeSource, prefix: &str, dark: bool) -> Vec<ThemeEntry> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            let toml_path = p.join("theme.toml");
            if p.is_dir() && toml_path.is_file() {
                if let Some(folder) = p.file_name().and_then(|s| s.to_str()) {
                    let mut bg_hex = if dark { 0x151B24 } else { 0xEFF3F8 };
                    let mut accent_hex = 0x00B7C3;
                    if let Ok(raw) = fs::read_to_string(&toml_path) {
                        if let Ok(tv) = toml::from_str::<toml::Value>(&raw) {
                            let sect = tv
                                .get(if dark { "dark" } else { "light" })
                                .or_else(|| tv.get("dark"))
                                .unwrap_or(&tv);
                            if let Some((c, _)) = sect.get("window_bg").and_then(|v| v.as_str()).and_then(parse_hex_rgba) {
                                bg_hex = c;
                            }
                            if let Some((c, _)) = sect.get("accent").and_then(|v| v.as_str()).and_then(parse_hex_rgba) {
                                accent_hex = c;
                            }
                        }
                    }
                    out.push(ThemeEntry {
                        id: format!("{prefix}:{folder}"),
                        label: pretty_theme_name(folder),
                        source,
                        bg_hex,
                        accent_hex,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.label.to_ascii_lowercase().cmp(&b.label.to_ascii_lowercase()));
    out
}

/// Lists built-in themes + custom user themes (`%APPDATA%\hypergit\themes\*`) + RustyFiles theme packs (`%APPDATA%\rustyfiles\themes\*`).
pub fn list_all_themes(dark: bool) -> Vec<ThemeEntry> {
    let mut out = builtin_themes(dark);
    out.extend(scan_theme_dir(hypergit_themes_dir(), ThemeSource::Custom, "custom", dark));
    out.extend(scan_theme_dir(rustyfiles_dir().join("themes"), ThemeSource::RustyFiles, "rf", dark));
    out
}

fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && (ch == ' ' || ch == '-' || ch == '_') {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').chars().take(40).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomThemeDraft {
    pub accent: u32,
    pub window_bg: u32,
    pub card_bg: u32,
    pub input_bg: u32,
    pub text: u32,
    pub border: u32,
}

impl Default for CustomThemeDraft {
    fn default() -> Self {
        Self::harmonize(0xFACC15, 0x0A0B0F)
    }
}

impl CustomThemeDraft {
    pub fn harmonize(accent: u32, window_bg: u32) -> Self {
        let light = luminance(window_bg) > 150.0;
        let card_bg = if light {
            blend_rgb(window_bg, 0xFFFFFF, 0.85)
        } else {
            blend_rgb(window_bg, 0xFFFFFF, 0.06)
        };
        let input_bg = if light {
            blend_rgb(window_bg, 0x0F172A, 0.06)
        } else {
            blend_rgb(window_bg, 0x000000, 0.25)
        };
        let text = if light { 0x0F172A } else { 0xF2F5FA };
        let border = if light {
            blend_rgb(window_bg, 0x0F172A, 0.16)
        } else {
            blend_rgb(window_bg, accent, 0.18)
        };
        Self { accent, window_bg, card_bg, input_bg, text, border }
    }

    pub fn token(&self, idx: usize) -> u32 {
        match idx {
            0 => self.accent,
            1 => self.window_bg,
            2 => self.card_bg,
            3 => self.input_bg,
            4 => self.text,
            _ => self.border,
        }
    }

    pub fn set_token(&mut self, idx: usize, rgb24: u32) {
        match idx {
            0 => self.accent = rgb24,
            1 => self.window_bg = rgb24,
            2 => self.card_bg = rgb24,
            3 => self.input_bg = rgb24,
            4 => self.text = rgb24,
            _ => self.border = rgb24,
        }
    }
}

pub fn hsv_to_rgb(h_deg: f32, s: f32, v: f32) -> u32 {
    let h = h_deg.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (rp, gp, bp) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let r = ((rp + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((gp + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((bp + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

pub fn rgb_to_hsv(rgb24: u32) -> (f32, f32, f32) {
    let r = ((rgb24 >> 16) & 0xFF) as f32 / 255.0;
    let g = ((rgb24 >> 8) & 0xFF) as f32 / 255.0;
    let b = (rgb24 & 0xFF) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-5 {
        0.0
    } else if (max - r).abs() < 1e-5 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-5 {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let s = if max < 1e-5 { 0.0 } else { d / max };
    (h, s, max)
}

pub fn save_custom_theme_full(name: &str, draft: &CustomThemeDraft) -> Result<String, String> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("Enter a theme name first.".into());
    }
    let slug = slugify(trimmed_name);
    if slug.is_empty() {
        return Err("Theme name needs letters or numbers.".into());
    }
    let is_light = luminance(draft.window_bg) > 150.0;
    let (d_bg, d_card, d_inp, d_txt, d_bdr, l_bg, l_card, l_inp, l_txt, l_bdr) = if is_light {
        let dg = blend_rgb(0x0D1118, draft.accent, 0.08);
        (
            dg,
            blend_rgb(dg, 0xFFFFFF, 0.06),
            blend_rgb(dg, 0x000000, 0.22),
            0xF2F5FA,
            blend_rgb(dg, draft.accent, 0.18),
            draft.window_bg,
            draft.card_bg,
            draft.input_bg,
            draft.text,
            draft.border,
        )
    } else {
        let lg = blend_rgb(0xF3F6FB, draft.accent, 0.06);
        (
            draft.window_bg,
            draft.card_bg,
            draft.input_bg,
            draft.text,
            draft.border,
            lg,
            blend_rgb(lg, 0xFFFFFF, 0.85),
            blend_rgb(lg, 0x0F172A, 0.05),
            0x0F172A,
            blend_rgb(lg, 0x0F172A, 0.14),
        )
    };
    let acc = draft.accent;
    let acc_text = if luminance(acc) > 138.0 { "#081016" } else { "#FFFFFF" };
    let d_hover = blend_rgb(d_card, 0xFFFFFF, 0.08);
    let l_hover = blend_rgb(l_card, 0x0F172A, 0.07);
    let toml_body = format!(
        "# Custom HyperGit theme: {trimmed_name}\n\
         # Edit directly or share this folder inside %APPDATA%\\hypergit\\themes\n\n\
         [dark]\n\
         window_bg = \"#{d_bg:06X}\"\n\
         content_bg = \"#{d_inp:06X}\"\n\
         card_bg = \"#{d_card:06X}\"\n\
         tile_hover = \"#{d_hover:06X}\"\n\
         border = \"#{d_bdr:06X}66\"\n\
         text = \"#{d_txt:06X}\"\n\
         text_secondary = \"#{d_txt:06X}BA\"\n\
         text_tertiary = \"#{d_txt:06X}82\"\n\
         accent = \"#{acc:06X}\"\n\
         accent_text = \"{acc_text}\"\n\
         hover = \"#FFFFFF1A\"\n\
         pressed = \"#FFFFFF28\"\n\
         selection = \"#{acc:06X}34\"\n\
         selection_border = \"#{acc:06X}\"\n\
         danger = \"#F87171\"\n\n\
         [light]\n\
         window_bg = \"#{l_bg:06X}\"\n\
         content_bg = \"#{l_inp:06X}\"\n\
         card_bg = \"#{l_card:06X}\"\n\
         tile_hover = \"#{l_hover:06X}\"\n\
         border = \"#{l_bdr:06X}55\"\n\
         text = \"#{l_txt:06X}\"\n\
         text_secondary = \"#{l_txt:06X}B8\"\n\
         text_tertiary = \"#{l_txt:06X}7A\"\n\
         accent = \"#{acc:06X}\"\n\
         accent_text = \"{acc_text}\"\n\
         hover = \"#0F172A14\"\n\
         pressed = \"#0F172A22\"\n\
         selection = \"#{acc:06X}24\"\n\
         selection_border = \"#{acc:06X}\"\n\
         danger = \"#DC2626\"\n"
    );
    let folder = ensure_themes_dir().join(&slug);
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create theme folder: {e}"))?;
    fs::write(folder.join("theme.toml"), toml_body).map_err(|e| format!("Could not write theme.toml: {e}"))?;
    Ok(format!("custom:{slug}"))
}

#[allow(dead_code)]
pub fn save_custom_theme(name: &str, accent_hex: &str, bg_hex: &str) -> Result<String, String> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("Enter a theme name first.".into());
    }
    let slug = slugify(trimmed_name);
    if slug.is_empty() {
        return Err("Theme name needs letters or numbers.".into());
    }
    let (acc, _) = parse_hex_rgba(accent_hex).ok_or_else(|| "Accent must be a hex color like #7C8CFF.".to_string())?;
    let (bg, _) = parse_hex_rgba(bg_hex).ok_or_else(|| "Background must be a hex color like #10141E.".to_string())?;

    let is_light_bg = luminance(bg) > 150.0;
    let (dark_bg, light_bg) = if is_light_bg {
        (blend_rgb(0x0D1118, acc, 0.08), bg)
    } else {
        (bg, blend_rgb(0xF3F6FB, acc, 0.06))
    };
    let dark_card = blend_rgb(dark_bg, 0xFFFFFF, 0.06);
    let dark_content = blend_rgb(dark_bg, 0x000000, 0.18);
    let dark_hover = blend_rgb(dark_bg, 0xFFFFFF, 0.12);
    let dark_border = blend_rgb(dark_bg, 0xFFFFFF, 0.14);

    let light_card = blend_rgb(light_bg, 0xFFFFFF, 0.85);
    let light_content = blend_rgb(light_bg, 0x0F172A, 0.05);
    let light_hover = blend_rgb(light_bg, 0x0F172A, 0.09);
    let light_border = blend_rgb(light_bg, 0x0F172A, 0.14);

    let acc_text = if luminance(acc) > 138.0 { "#081016" } else { "#FFFFFF" };
    let toml_body = format!(
        "# Custom HyperGit theme: {trimmed_name}\n\
         # Edit directly or share this folder inside %APPDATA%\\hypergit\\themes\n\n\
         [dark]\n\
         window_bg = \"#{dark_bg:06X}\"\n\
         content_bg = \"#{dark_content:06X}\"\n\
         card_bg = \"#{dark_card:06X}\"\n\
         tile_hover = \"#{dark_hover:06X}\"\n\
         border = \"#{dark_border:06X}55\"\n\
         text = \"#F2F5FA\"\n\
         text_secondary = \"#D4DFECBA\"\n\
         text_tertiary = \"#B6C5D882\"\n\
         accent = \"#{acc:06X}\"\n\
         accent_text = \"{acc_text}\"\n\
         hover = \"#FFFFFF1A\"\n\
         pressed = \"#FFFFFF28\"\n\
         selection = \"#{acc:06X}34\"\n\
         selection_border = \"#{acc:06X}\"\n\
         danger = \"#F87171\"\n\n\
         [light]\n\
         window_bg = \"#{light_bg:06X}\"\n\
         content_bg = \"#{light_content:06X}\"\n\
         card_bg = \"#{light_card:06X}\"\n\
         tile_hover = \"#{light_hover:06X}\"\n\
         border = \"#{light_border:06X}55\"\n\
         text = \"#0F172A\"\n\
         text_secondary = \"#0F172AB8\"\n\
         text_tertiary = \"#0F172A7A\"\n\
         accent = \"#{acc:06X}\"\n\
         accent_text = \"{acc_text}\"\n\
         hover = \"#0F172A14\"\n\
         pressed = \"#0F172A22\"\n\
         selection = \"#{acc:06X}24\"\n\
         selection_border = \"#{acc:06X}\"\n\
         danger = \"#DC2626\"\n"
    );

    let folder = ensure_themes_dir().join(&slug);
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create theme folder: {e}"))?;
    fs::write(folder.join("theme.toml"), toml_body).map_err(|e| format!("Could not write theme.toml: {e}"))?;
    Ok(format!("custom:{slug}"))
}

pub fn delete_custom_theme(id: &str) -> Result<(), String> {
    let folder = id
        .strip_prefix("custom:")
        .ok_or_else(|| "Only custom themes can be deleted.".to_string())?;
    if folder.is_empty() || folder.contains("..") || folder.contains('/') || folder.contains('\\') {
        return Err("Invalid theme folder name.".into());
    }
    let dir = hypergit_themes_dir().join(folder);
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|e| format!("Could not delete theme: {e}"))?;
    }
    Ok(())
}

#[derive(Default)]
struct CustomThemeTokens {
    window_bg: Option<u32>,
    content_bg: Option<u32>,
    card_bg: Option<u32>,
    tile_hover: Option<u32>,
    border: Option<(u32, u8)>,
    text: Option<u32>,
    text_secondary: Option<(u32, u8)>,
    text_tertiary: Option<(u32, u8)>,
    accent: Option<u32>,
    accent_text: Option<u32>,
    hover: Option<(u32, u8)>,
    pressed: Option<(u32, u8)>,
    selection: Option<(u32, u8)>,
    selection_border: Option<(u32, u8)>,
    danger: Option<u32>,
}

fn read_toml_tokens(path: PathBuf, dark: bool) -> Option<CustomThemeTokens> {
    let raw = fs::read_to_string(path).ok()?;
    let tv = toml::from_str::<toml::Value>(&raw).ok()?;
    let sect = tv
        .get(if dark { "dark" } else { "light" })
        .or_else(|| tv.get("dark"))
        .unwrap_or(&tv);

    let get_rgba = |k: &str| sect.get(k).and_then(|v| v.as_str()).and_then(parse_hex_rgba);
    let get_rgb = |k: &str| get_rgba(k).map(|(c, _)| c);

    Some(CustomThemeTokens {
        window_bg: get_rgb("window_bg"),
        content_bg: get_rgb("content_bg"),
        card_bg: get_rgb("card_bg").or_else(|| get_rgb("tile_bg")),
        tile_hover: get_rgb("tile_hover"),
        border: get_rgba("border").or_else(|| get_rgba("divider")),
        text: get_rgb("text"),
        text_secondary: get_rgba("text_secondary"),
        text_tertiary: get_rgba("text_tertiary"),
        accent: get_rgb("accent"),
        accent_text: get_rgb("accent_text"),
        hover: get_rgba("hover"),
        pressed: get_rgba("pressed"),
        selection: get_rgba("selection"),
        selection_border: get_rgba("selection_border"),
        danger: get_rgb("danger"),
    })
}

fn resolve_theme_tokens(id: &str, dark: bool) -> (String, CustomThemeTokens) {
    if let Some(slug) = id.strip_prefix("builtin:") {
        if slug == "pitch" {
            return (
                "Pitch Black".to_string(),
                CustomThemeTokens {
                    window_bg: Some(if dark { 0x050507 } else { 0xFAF8F2 }),
                    card_bg: Some(if dark { 0x0D0D11 } else { 0xFFFFFF }),
                    content_bg: Some(if dark { 0x08080B } else { 0xF3EFE4 }),
                    accent: Some(if dark { 0xFACC15 } else { 0xCA8A04 }),
                    accent_text: Some(if dark { 0x09090B } else { 0xFFFFFF }),
                    selection: Some(if dark { (0xFACC15, 0x2E) } else { (0xCA8A04, 0x26) }),
                    selection_border: Some(if dark { (0xFACC15, 0xA8) } else { (0xCA8A04, 0x90) }),
                    border: Some(if dark { (0xFACC15, 0x20) } else { (0x0F172A, 0x22) }),
                    ..Default::default()
                },
            );
        }
        if slug == "oled" {
            return (
                "OLED".to_string(),
                CustomThemeTokens {
                    window_bg: Some(0x000000),
                    card_bg: Some(0x0B0C10),
                    content_bg: Some(0x06070A),
                    accent: Some(0x00B7C3),
                    border: Some((0xFFFFFF, 0x1A)),
                    ..Default::default()
                },
            );
        }
        let (label, bg, acc) = match slug {
            "midnight" => ("Midnight", if dark { 0x0B0E1D } else { 0xEEF0FA }, 0x7C8CFF),
            "amber" => ("Amber", if dark { 0x12100E } else { 0xF7F4EF }, 0xF59E0B),
            "emerald" => ("Emerald", if dark { 0x091310 } else { 0xECF6F2 }, 0x10B981),
            "rose" => ("Rose", if dark { 0x140B10 } else { 0xFDF2F5 }, 0xF43F5E),
            "nord" => ("Nord", if dark { 0x11161F } else { 0xEEF3F8 }, 0x38BDF8),
            _ => ("Default", if dark { 0x0B0F15 } else { 0xEDF1F7 }, 0x00B7C3),
        };
        return (
            label.to_string(),
            CustomThemeTokens {
                window_bg: Some(bg),
                accent: Some(acc),
                ..Default::default()
            },
        );
    }
    if let Some(folder) = id.strip_prefix("custom:") {
        let p = hypergit_themes_dir().join(folder).join("theme.toml");
        if let Some(tok) = read_toml_tokens(p, dark) {
            return (pretty_theme_name(folder), tok);
        }
    }
    if let Some(folder) = id.strip_prefix("rf:") {
        let p = rustyfiles_dir().join("themes").join(folder).join("theme.toml");
        if let Some(tok) = read_toml_tokens(p, dark) {
            return (pretty_theme_name(folder), tok);
        }
    }
    // Back-compat: bare RustyFiles folder name
    if !id.is_empty() && !id.contains(':') {
        let p = rustyfiles_dir().join("themes").join(id).join("theme.toml");
        if let Some(tok) = read_toml_tokens(p, dark) {
            return (pretty_theme_name(id), tok);
        }
    }
    ("Default".to_string(), CustomThemeTokens::default())
}

fn parse_opt_hsla(raw: &str) -> Option<Hsla> {
    let (rgb24, a) = parse_hex_rgba(raw)?;
    Some(with_alpha(rgb24, a))
}

fn palette_from_look(cfg: &Config, lf: &LookFile) -> Palette {
    let is_black = lf.theme.eq_ignore_ascii_case("black");
    let dark = if is_black {
        true
    } else {
        !lf.theme.eq_ignore_ascii_case("light")
    };
    let material = if is_black {
        WindowMaterial::Solid
    } else {
        WindowMaterial::from_look_str(&lf.material)
    };
    let glass_params = if material == WindowMaterial::Glass {
        Some(lf.glass.unwrap_or_default())
    } else {
        None
    };
    let is_glass_like = matches!(material, WindowMaterial::Glass | WindowMaterial::Acrylic);
    let is_liquid = material == WindowMaterial::Glass;
    let is_oled = is_black;

    let user_scale = cfg.font_scale.clamp(0.80, 1.50);
    let rf_scale = if lf.text_percent > 0 {
        (lf.text_percent as f32 / 100.0).clamp(0.85, 1.30)
    } else {
        1.0
    };
    let text_scale = (rf_scale * user_scale).clamp(0.75, 1.75);
    let language = if !cfg.language_override.trim().is_empty() && !cfg.language_override.eq_ignore_ascii_case("auto") {
        cfg.language_override.trim().to_string()
    } else if !lf.language.trim().is_empty() {
        lf.language.trim().to_string()
    } else {
        look::cli_look().lang.unwrap_or_else(|| "en".into())
    };
    let rf_font = lf.font.trim().to_string();
    let custom_font = cfg.custom_font.trim().to_string();
    let font_family = if cfg.sync_rustyfiles_font && !rf_font.is_empty() {
        Some(rf_font.clone())
    } else if !custom_font.is_empty() {
        Some(custom_font)
    } else {
        None
    };

    let c = &lf.colors;
    let (acc_u, _) = parse_hex_rgba(&c.accent)
        .or_else(|| parse_hex_rgba(&lf.accent))
        .unwrap_or((0x00B7C3, 0xFF));
    let accent_hex = format!("#{acc_u:06X}");
    let accent: Hsla = rgb(acc_u).into();
    let accent_fg = parse_opt_hsla(&c.accent_text).unwrap_or_else(|| {
        if luminance(acc_u) > 138.0 {
            rgb(0x061418).into()
        } else {
            rgb(0xFFFFFF).into()
        }
    });

    let (win_rgb, win_a) = parse_hex_rgba(&c.window).unwrap_or((
        if is_black {
            0x000000
        } else if dark {
            0x202020
        } else {
            0xF3F3F3
        },
        0xFF,
    ));

    let base_hex = if is_black {
        0x000000
    } else if material == WindowMaterial::MicaAlt && luminance(win_rgb) > 20.0 && luminance(win_rgb) < 245.0 {
        blend_rgb(win_rgb, acc_u, if dark { 0.08 } else { 0.05 })
    } else {
        win_rgb
    };

    let panel_alpha: u8 = if is_black {
        0xFF
    } else {
        match material {
            WindowMaterial::Glass => {
                let surf = glass_params.map(|g| g.surface.min(100)).unwrap_or(50) as f32 / 100.0;
                let a_f = if win_a < 0xFF {
                    ((win_a as f32 / 255.0) * (0.45 + 1.10 * surf)).clamp(0.12, 0.78)
                } else {
                    0.14 + 0.54 * surf
                };
                (a_f * 255.0).round() as u8
            }
            WindowMaterial::Acrylic => {
                let a_f = if win_a < 0xFF {
                    (win_a as f32 / 255.0).clamp(0.56, 0.84)
                } else {
                    0.76
                };
                (a_f * 255.0).round() as u8
            }
            WindowMaterial::Mica | WindowMaterial::MicaAlt => {
                if win_a < 0xFF {
                    win_a.max(0xEA)
                } else {
                    0xF4
                }
            }
            WindowMaterial::Solid => 0xFF,
        }
    };

    let card_alpha_min: u8 = match material {
        WindowMaterial::Glass => 0x62,
        WindowMaterial::Acrylic => 0x88,
        WindowMaterial::Mica | WindowMaterial::MicaAlt => 0xD2,
        WindowMaterial::Solid => 0xF2,
    };

    let (card_rgb, card_a) = parse_hex_rgba(&c.card).unwrap_or((
        if is_black {
            0x0B0D10
        } else if dark {
            blend_rgb(base_hex, 0xFFFFFF, 0.06)
        } else {
            0xFFFFFF
        },
        0xFF,
    ));
    let (content_rgb, content_a) = parse_hex_rgba(&c.content).unwrap_or((
        if is_black {
            0x07080A
        } else if dark {
            0x141414
        } else {
            0xF8FAFC
        },
        if is_glass_like { 0x73 } else { 0xE6 },
    ));

    let border = parse_opt_hsla(&c.border).unwrap_or_else(|| {
        if dark {
            rgba(0xFFFFFF18).into()
        } else {
            rgba(0x0F172A1A).into()
        }
    });
    let border_strong = parse_opt_hsla(&c.divider)
        .map(|mut h| {
            h.a = (h.a + 0.16).clamp(0.18, 0.55);
            h
        })
        .unwrap_or_else(|| {
            if dark {
                rgba(0xFFFFFF32).into()
            } else {
                rgba(0x0F172A30).into()
            }
        });

    let surface_hover = parse_opt_hsla(&c.hover).unwrap_or_else(|| {
        if dark {
            rgba(0xFFFFFF14).into()
        } else {
            rgba(0x0F172A10).into()
        }
    });
    let surface_active = parse_opt_hsla(&c.pressed).unwrap_or_else(|| {
        if dark {
            rgba(0xFFFFFF22).into()
        } else {
            rgba(0x0F172A1E).into()
        }
    });
    let accent_soft = with_alpha(acc_u, if dark { 0x2E } else { 0x22 });
    let accent_hover = with_alpha(acc_u, if dark { 0x44 } else { 0x34 });
    let accent_border = with_alpha(acc_u, if dark { 0x8C } else { 0x7C });
    let accent_glow = with_alpha(acc_u, if dark { 0x1E } else { 0x14 });

    let text = parse_opt_hsla(&c.text).unwrap_or_else(|| {
        if dark {
            rgb(0xF1F5FA).into()
        } else {
            rgb(0x0F172A).into()
        }
    });
    let text_dim = parse_opt_hsla(&c.text_secondary).unwrap_or_else(|| {
        if dark {
            rgba(0xFFFFFFB3).into()
        } else {
            rgba(0x0F172AB8).into()
        }
    });
    let text_muted = parse_opt_hsla(&c.text_tertiary).unwrap_or_else(|| {
        if dark {
            rgba(0xFFFFFF75).into()
        } else {
            rgba(0x0F172A7A).into()
        }
    });
    let danger_u = parse_hex_rgba(&c.danger)
        .map(|(x, _)| x)
        .unwrap_or(if dark { 0xFF99A4 } else { 0xDC2626 });

    let mode_label = if is_black {
        "Black"
    } else if dark {
        "Dark"
    } else {
        "Light"
    };
    let active_surface_label = material.label().to_string();
    let active_theme_label = format!("rustyfiles · {mode_label} · {active_surface_label}");

    let surf_color = if is_black {
        rgba(0xFFFFFF0B).into()
    } else if is_glass_like {
        with_alpha(card_rgb, card_a.min(card_alpha_min))
    } else {
        with_alpha(card_rgb, card_a.max(0xCC))
    };
    let input_bg = if is_black {
        rgba(0xFFFFFF08).into()
    } else if is_glass_like {
        with_alpha(content_rgb, content_a.clamp(0x38, 0x8A))
    } else {
        with_alpha(content_rgb, content_a.max(0xD4))
    };

    let liquid_lens_bg = if is_liquid {
        with_alpha(if dark { 0xFFFFFF } else { 0xFFFFFF }, if dark { 0x26 } else { 0xB8 })
    } else {
        with_alpha(acc_u, if dark { 0x2C } else { 0x22 })
    };
    let liquid_lens_rim = if is_liquid {
        with_alpha(0xFFFFFF, if dark { 0x7A } else { 0xF0 })
    } else {
        accent_border
    };
    let liquid_lens_caustic = if is_liquid {
        with_alpha(blend_rgb(0x7DE8FF, acc_u, 0.45), 0x62)
    } else {
        Hsla::from(rgba(0))
    };

    let pop_alpha = if is_black {
        0xFF
    } else if is_glass_like {
        0xE4
    } else {
        0xFA
    };

    Palette {
        dark,
        accent,
        accent_soft,
        accent_hover,
        accent_border,
        accent_glow,
        accent_fg,
        panel_bg: with_alpha(base_hex, panel_alpha),
        panel_header_tint: if is_black || material == WindowMaterial::Solid {
            Hsla::from(rgba(0))
        } else {
            with_alpha(acc_u, if dark { 0x10 } else { 0x0C })
        },
        specular_rim: if is_black {
            rgba(0xFFFFFF16).into()
        } else if material == WindowMaterial::Solid {
            Hsla::from(rgba(0))
        } else if is_liquid {
            rgba(0xFFFFFF78).into()
        } else if dark {
            rgba(0xFFFFFF22).into()
        } else {
            rgba(0xFFFFFFD0).into()
        },
        inner_rim: if is_liquid {
            with_alpha(if dark { 0xC8F0FF } else { 0xFFFFFF }, if dark { 0x28 } else { 0x80 })
        } else {
            Hsla::from(rgba(0))
        },
        liquid_lens_bg,
        liquid_lens_rim,
        liquid_lens_caustic,
        liquid_caustic: if is_liquid {
            with_alpha(0xFFFFFF, if dark { 0x16 } else { 0x44 })
        } else {
            Hsla::from(rgba(0))
        },
        pill_bg: if is_black {
            rgb(0x000000).into()
        } else {
            with_alpha(base_hex, panel_alpha.max(if is_glass_like { 0x90 } else { 0xE6 }))
        },
        input_bg,
        surface: surf_color,
        surface_hover,
        surface_active,
        card_bg: with_alpha(card_rgb, if is_glass_like { card_a.min(0xA6) } else { 0xF2 }),
        popover_bg: with_alpha(card_rgb, pop_alpha),
        tab_pill_bg: liquid_lens_bg,
        border,
        border_strong,
        text,
        text_dim,
        text_muted,
        ok: rgb(if dark { 0x34D399 } else { 0x059669 }).into(),
        ok_bg: rgba(if dark { 0x34D39926 } else { 0x10B98124 }).into(),
        warn: rgb(if dark { 0xFBBF24 } else { 0xD97706 }).into(),
        warn_bg: rgba(if dark { 0xFBBF2424 } else { 0xF59E0B24 }).into(),
        danger: rgb(danger_u).into(),
        danger_bg: with_alpha(danger_u, 0x24),
        hunk: rgb(if dark { 0x7DD3FC } else { 0x0369A1 }).into(),
        accent_hex,
        rf_theme: lf.theme.clone(),
        rf_theme_folder: String::new(),
        active_theme_id: "rf:look".into(),
        active_theme_label,
        active_surface: match material {
            WindowMaterial::Glass => "hyperglass".into(),
            WindowMaterial::Solid if is_black => "oled".into(),
            WindowMaterial::Solid => "solid".into(),
            WindowMaterial::Acrylic => "liquid".into(),
            WindowMaterial::Mica | WindowMaterial::MicaAlt => "obsidian".into(),
        },
        active_surface_label,
        rf_font,
        rf_found: true,
        is_liquid,
        is_tinted: material == WindowMaterial::Acrylic,
        is_oled,
        font_family,
        material,
        glass_params,
        text_scale,
        look_active: true,
        language,
    }
}

pub fn load_palette(cfg: &Config) -> Palette {
    let look = look::load_current_look();
    load_palette_with_look(cfg, look.as_ref())
}

pub fn load_palette_with_look(cfg: &Config, look_file: Option<&LookFile>) -> Palette {
    if cfg.sync_rustyfiles_theme {
        if let Some(lf) = look_file {
            return palette_from_look(cfg, lf);
        }
    }

    let mut accent_hex = "#00B7C3".to_string();
    let mut rf_theme = "dark".to_string();
    let mut rf_theme_folder = String::new();
    let mut rf_font = String::new();
    let mut rf_found = false;
    let mut dark = true;
    let mut cli_black = false;

    let cli = look::cli_look();
    let cli_lang = if !cfg.language_override.trim().is_empty() && !cfg.language_override.eq_ignore_ascii_case("auto") {
        cfg.language_override.trim().to_string()
    } else {
        cli.lang.unwrap_or_else(|| "en".into())
    };

    let settings_path = rustyfiles_dir().join("settings.toml");
    if settings_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&settings_path) {
            if let Ok(val) = toml::from_str::<toml::Value>(&raw) {
                rf_found = true;
                if let Some(t) = val.get("theme").and_then(|v| v.as_str()) {
                    rf_theme = t.trim().to_string();
                    if cfg.sync_rustyfiles_theme {
                        dark = match rf_theme.to_ascii_lowercase().as_str() {
                            "light" => false,
                            "black" => {
                                cli_black = true;
                                true
                            }
                            "system" | "auto" => !crate::win::platform::apps_use_light_theme(),
                            _ => true,
                        };
                    }
                }
                if let Some(tf) = val.get("theme_folder").and_then(|v| v.as_str()) {
                    rf_theme_folder = tf.trim().to_string();
                }
                if let Some(a) = val.get("accent_color").and_then(|v| v.as_str()) {
                    let trimmed = a.trim();
                    if cfg.sync_rustyfiles_theme && parse_hex_rgba(trimmed).is_some() {
                        accent_hex = trimmed[..7.min(trimmed.len())].to_uppercase();
                    }
                }
                if let Some(f) = val.get("font").and_then(|v| v.as_str()) {
                    rf_font = f.trim().to_string();
                }
            }
        }
    }

    // Standalone mode (or when RustyFiles is not installed): honor CLI --theme if syncing, else user override.
    if cfg.sync_rustyfiles_theme && !rf_found {
        dark = match cli.theme.as_deref() {
            Some("light") => false,
            Some("black") => {
                cli_black = true;
                true
            }
            Some("dark") => true,
            Some("system") | None => !crate::win::platform::apps_use_light_theme(),
            _ => !crate::win::platform::apps_use_light_theme(),
        };
    } else if !cfg.sync_rustyfiles_theme {
        dark = cfg.theme_override != "light";
    }

    // Surface finish is HyperGit's own style picker when not driven by look.json.
    let active_surface = if cli_black {
        "oled".to_string()
    } else {
        normalize_surface(&cfg.glass_style).to_string()
    };
    let is_hyperglass = active_surface == "hyperglass";
    let is_liquid = active_surface == "liquid" || is_hyperglass;
    let is_tinted = false;
    let is_oled = active_surface == "oled";
    let active_surface_label = pretty_surface_name(&active_surface).to_string();
    let op = cfg.glass_opacity.clamp(0.52, 0.96);
    let sh = cfg.glass_sheen.clamp(0.0, 1.0);
    let material = if is_hyperglass {
        WindowMaterial::Glass
    } else {
        WindowMaterial::Solid
    };
    let glass_params = if is_hyperglass {
        let frost = (((op - 0.52) / (0.96 - 0.52)) * 80.0 + 15.0).round().clamp(15.0, 95.0) as u32;
        let tint = (((op - 0.52) / (0.96 - 0.52)) * 50.0 + 20.0).round().clamp(20.0, 70.0) as u32;
        let refraction = (sh * 85.0 + 15.0).round().clamp(15.0, 100.0) as u32;
        Some(LookGlass {
            frost,
            tint,
            refraction,
            saturation: 110,
            surface: 50,
        })
    } else {
        None
    };

    if is_oled {
        dark = true;
    }

    // Resolve active theme ID (1:1 from RustyFiles when syncing & installed, else user pick / built-in fallback)
    let active_theme_id = if cfg.sync_rustyfiles_theme && rf_found {
        if !rf_theme_folder.is_empty() {
            format!("rf:{rf_theme_folder}")
        } else {
            "builtin:default".to_string()
        }
    } else if matches!(cfg.rustyfiles_theme_pick.as_str(), "auto" | "none" | "") {
        "builtin:default".to_string()
    } else {
        cfg.rustyfiles_theme_pick.clone()
    };

    let (theme_name, custom) = resolve_theme_tokens(&active_theme_id, dark);
    let mode_tag = if is_oled { "OLED" } else if dark { "Dark" } else { "Light" };
    let active_theme_label = format!("{theme_name} · {mode_tag}");

    let acc_u = custom
        .accent
        .unwrap_or_else(|| parse_hex_rgba(&accent_hex).map(|(c, _)| c).unwrap_or(0x00B7C3));
    accent_hex = format!("#{acc_u:06X}");
    let accent: Hsla = rgb(acc_u).into();

    let accent_soft = custom
        .selection
        .map(|(c, a)| with_alpha(c, a.min(0x46)))
        .unwrap_or_else(|| with_alpha(acc_u, if dark { 0x2A } else { 0x22 }));
    let accent_hover = with_alpha(acc_u, if dark { 0x42 } else { 0x34 });
    let accent_border = custom
        .selection_border
        .map(|(c, _)| with_alpha(c, if dark { 0x90 } else { 0x80 }))
        .unwrap_or_else(|| with_alpha(acc_u, if dark { 0x80 } else { 0x74 }));
    let accent_glow = with_alpha(acc_u, if dark { 0x1A } else { 0x14 });

    let accent_fg: Hsla = if let Some(at) = custom.accent_text {
        rgb(at).into()
    } else if luminance(acc_u) > 138.0 {
        rgb(0x061418).into()
    } else {
        rgb(0xFFFFFF).into()
    };

    let user_scale = cfg.font_scale.clamp(0.80, 1.50);
    let custom_font = cfg.custom_font.trim().to_string();
    let font_family = if cfg.sync_rustyfiles_font && rf_found && !rf_font.is_empty() {
        Some(rf_font.clone())
    } else if !custom_font.is_empty() {
        Some(custom_font)
    } else {
        None
    };

    let danger_u = custom.danger.unwrap_or(if dark { 0xF87171 } else { 0xDC2626 });

    if dark {
        let mut base_hex = if is_oled {
            0x000000
        } else {
            custom.window_bg.unwrap_or(0x0B0F15)
        };
        if is_liquid {
            base_hex = blend_rgb(base_hex, acc_u, 0.10 * sh);
            base_hex = blend_rgb(base_hex, 0x162636, 0.14 * sh);
        } else if is_tinted {
            base_hex = blend_rgb(base_hex, acc_u, 0.14);
        }

        let bg_alpha: u8 = match active_surface.as_str() {
            "solid" | "oled" => 0xFF,
            "hyperglass" => (op * 78.0).round().clamp(36.0, 86.0) as u8,
            "liquid" => (op * 255.0).round().clamp(132.0, 246.0) as u8,
            _ => 0xF6, // obsidian
        };

        let card_hex = if is_oled {
            0x080A0D
        } else {
            custom.card_bg.unwrap_or_else(|| blend_rgb(base_hex, 0xFFFFFF, 0.05))
        };
        let pop_hex = if is_oled {
            0x0A0D12
        } else {
            custom.tile_hover.unwrap_or_else(|| blend_rgb(card_hex, 0xFFFFFF, 0.05))
        };
        let card_alpha: u8 = match active_surface.as_str() {
            "solid" | "oled" => 0xF2,
            "hyperglass" => (op * 90.0).round().clamp(44.0, 104.0) as u8,
            "liquid" => ((op * 0.78) * 255.0).round().clamp(96.0, 210.0) as u8,
            _ => 0xCA,
        };
        let input_bg = if is_oled {
            rgba(0xFFFFFF08).into()
        } else if is_hyperglass {
            with_alpha(0x060D16, (0x24 as f32 + 0x1E as f32 * op) as u8)
        } else if is_liquid {
            with_alpha(0x060D16, (0x44 as f32 + 0x24 as f32 * op) as u8)
        } else {
            custom.content_bg.map(|c| with_alpha(c, 0xD4)).unwrap_or_else(|| rgba(0x00000046).into())
        };
        let surface = if is_oled {
            rgba(0xFFFFFF09).into()
        } else if is_hyperglass {
            with_alpha(blend_rgb(0x182636, 0xFFFFFF, 0.14 * sh), (op * 74.0).round().clamp(34.0, 82.0) as u8)
        } else if is_liquid {
            with_alpha(blend_rgb(0x182636, 0xFFFFFF, 0.14 * sh), ((op * 0.42) * 255.0).round().clamp(52.0, 128.0) as u8)
        } else {
            custom.card_bg.map(|c| with_alpha(c, card_alpha)).unwrap_or_else(|| rgba(0xFFFFFF0D).into())
        };
        let surface_hover = custom
            .hover
            .map(|(c, a)| with_alpha(c, a.max(0x1C)))
            .or_else(|| custom.tile_hover.map(|c| with_alpha(c, 0xD6)))
            .unwrap_or_else(|| rgba(0xFFFFFF1A).into());
        let surface_active = custom
            .pressed
            .map(|(c, a)| with_alpha(c, a.max(0x2A)))
            .unwrap_or_else(|| rgba(0xFFFFFF26).into());
        let border = if is_oled {
            rgba(0xFFFFFF16).into()
        } else if is_liquid {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.18), (0x2A as f32 + 0x20 as f32 * sh) as u8)
        } else if is_tinted {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.35), 0x30)
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.clamp(0x18, 0x38)))
                .unwrap_or_else(|| rgba(0xFFFFFF1A).into())
        };
        let border_strong = if is_oled {
            rgba(0xFFFFFF26).into()
        } else if is_liquid {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.25), (0x4C as f32 + 0x38 as f32 * sh) as u8)
        } else if is_tinted {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.45), 0x5C)
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.saturating_add(0x22).clamp(0x34, 0x62)))
                .unwrap_or_else(|| rgba(0xFFFFFF32).into())
        };
        let panel_header_tint = match active_surface.as_str() {
            "oled" | "solid" => Hsla::from(rgba(0)),
            "tinted" => with_alpha(acc_u, 0x26),
            "liquid" => with_alpha(blend_rgb(0xE8F6FF, acc_u, 0.35), (0x12 as f32 + 0x1A as f32 * sh) as u8),
            _ => with_alpha(acc_u, 0x12),
        };
        let specular_rim = match active_surface.as_str() {
            "oled" => rgba(0xFFFFFF14).into(),
            "solid" => Hsla::from(rgba(0)),
            "liquid" => with_alpha(0xFFFFFF, (0x48 as f32 + 0x4A as f32 * sh) as u8),
            "tinted" => with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.35), 0x52),
            _ => rgba(0xFFFFFF26).into(),
        };
        let inner_rim = match active_surface.as_str() {
            "liquid" => with_alpha(blend_rgb(0xC8F0FF, acc_u, 0.4), (0x1E as f32 + 0x24 as f32 * sh) as u8),
            "tinted" => with_alpha(acc_u, 0x2A),
            _ => Hsla::from(rgba(0)),
        };
        let liquid_lens_bg = if is_liquid {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.28), (0x24 as f32 + 0x22 as f32 * sh) as u8)
        } else {
            with_alpha(acc_u, if is_tinted { 0x3A } else { 0x2C })
        };
        let liquid_lens_rim = if is_liquid {
            with_alpha(0xFFFFFF, (0x64 as f32 + 0x48 as f32 * sh) as u8)
        } else {
            accent_border
        };
        let liquid_lens_caustic = if is_liquid {
            with_alpha(blend_rgb(0x7DE8FF, acc_u, 0.45), (0x50 as f32 + 0x45 as f32 * sh) as u8)
        } else {
            Hsla::from(rgba(0))
        };
        let liquid_caustic = if is_liquid {
            with_alpha(0xE6F8FF, (0x0C as f32 + 0x12 as f32 * sh) as u8)
        } else {
            Hsla::from(rgba(0))
        };

        Palette {
            dark: true,
            accent,
            accent_soft,
            accent_hover,
            accent_border,
            accent_glow,
            accent_fg,
            panel_bg: with_alpha(base_hex, bg_alpha),
            panel_header_tint,
            specular_rim,
            inner_rim,
            liquid_lens_bg,
            liquid_lens_rim,
            liquid_lens_caustic,
            liquid_caustic,
            pill_bg: if is_oled { rgb(0x000000).into() } else { with_alpha(base_hex, bg_alpha.max(0xDE)) },
            input_bg,
            surface,
            surface_hover,
            surface_active,
            card_bg: with_alpha(card_hex, if is_hyperglass { card_alpha } else if is_liquid { ((op * 0.84) * 255.0).round().clamp(112.0, 224.0) as u8 } else { 0xF2 }),
            popover_bg: with_alpha(pop_hex, if is_hyperglass { ((op.max(0.70)) * 212.0).round().clamp(150.0, 218.0) as u8 } else if is_liquid { ((op.max(0.82)) * 255.0).round().clamp(196.0, 246.0) as u8 } else { 0xFA }),
            tab_pill_bg: liquid_lens_bg,
            border,
            border_strong,
            text: rgb(custom.text.unwrap_or(0xF1F5FA)).into(),
            text_dim: custom
                .text_secondary
                .map(|(c, a)| with_alpha(c, a))
                .unwrap_or_else(|| rgba(0xE2EAF2B5).into()),
            text_muted: custom
                .text_tertiary
                .map(|(c, a)| with_alpha(c, a))
                .unwrap_or_else(|| rgba(0xC8D4E380).into()),
            ok: rgb(0x34D399).into(),
            ok_bg: rgba(0x34D39926).into(),
            warn: rgb(0xFBBF24).into(),
            warn_bg: rgba(0xFBBF2424).into(),
            danger: rgb(danger_u).into(),
            danger_bg: with_alpha(danger_u, 0x24),
            hunk: rgb(0x7DD3FC).into(),
            accent_hex,
            rf_theme,
            rf_theme_folder,
            active_theme_id,
            active_theme_label,
            active_surface,
            active_surface_label,
            rf_font,
            rf_found,
            is_liquid,
            is_tinted,
            is_oled,
            font_family,
            material,
            glass_params,
            text_scale: user_scale,
            look_active: false,
            language: cli_lang,
        }
    } else {
        let mut base_hex = custom.window_bg.unwrap_or(0xEDF1F7);
        if is_liquid {
            base_hex = blend_rgb(base_hex, 0xE6F4FF, 0.25 * sh);
            base_hex = blend_rgb(base_hex, acc_u, 0.05 * sh);
        } else if is_tinted {
            base_hex = blend_rgb(base_hex, acc_u, 0.08);
        }
        let bg_alpha: u8 = match active_surface.as_str() {
            "solid" => 0xFF,
            "hyperglass" => (op * 108.0).round().clamp(60.0, 118.0) as u8,
            "liquid" => (op.max(0.66) * 255.0).round().clamp(168.0, 246.0) as u8,
            _ => 0xF7, // obsidian (crisp light slate)
        };
        let card_hex = custom.card_bg.unwrap_or(0xFFFFFF);
        let input_bg = custom
            .content_bg
            .map(|c| with_alpha(c, if is_hyperglass { 0x62 } else if is_liquid { 0xC2 } else { 0xE6 }))
            .unwrap_or_else(|| rgba(0x0F172A0B).into());
        let surface = custom
            .card_bg
            .map(|c| with_alpha(c, if is_hyperglass { (op * 116.0).round().clamp(64.0, 128.0) as u8 } else if is_liquid { ((op * 0.80) * 255.0).round().clamp(140.0, 224.0) as u8 } else { 0xD8 }))
            .unwrap_or_else(|| rgba(0x0F172A0A).into());
        let surface_hover = custom
            .hover
            .map(|(c, a)| with_alpha(c, a.max(0x14)))
            .unwrap_or_else(|| rgba(0x0F172A16).into());
        let surface_active = custom
            .pressed
            .map(|(c, a)| with_alpha(c, a.max(0x20)))
            .unwrap_or_else(|| rgba(0x0F172A22).into());
        let border = if is_liquid {
            with_alpha(0xFFFFFF, (0x82 as f32 + 0x48 as f32 * sh) as u8)
        } else if is_tinted {
            with_alpha(blend_rgb(0x0F172A, acc_u, 0.35), 0x26)
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.clamp(0x16, 0x36)))
                .unwrap_or_else(|| rgba(0x0F172A1A).into())
        };
        let border_strong = if is_liquid {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.22), 0xDC)
        } else if is_tinted {
            with_alpha(blend_rgb(0x0F172A, acc_u, 0.45), 0x42)
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.saturating_add(0x22).clamp(0x30, 0x5C)))
                .unwrap_or_else(|| rgba(0x0F172A30).into())
        };
        let liquid_lens_bg = if is_liquid {
            with_alpha(0xFFFFFF, (0xA8 as f32 + 0x2E as f32 * sh) as u8)
        } else {
            with_alpha(acc_u, 0x24)
        };
        let liquid_lens_rim = if is_liquid {
            with_alpha(0xFFFFFF, 0xF8)
        } else {
            accent_border
        };
        let liquid_lens_caustic = if is_liquid {
            with_alpha(blend_rgb(0x7DE8FF, acc_u, 0.45), (0x46 as f32 + 0x38 as f32 * sh) as u8)
        } else {
            Hsla::from(rgba(0))
        };
        let liquid_caustic = if is_liquid {
            with_alpha(0xFFFFFF, (0x38 as f32 + 0x30 as f32 * sh) as u8)
        } else {
            Hsla::from(rgba(0))
        };

        Palette {
            dark: false,
            accent,
            accent_soft,
            accent_hover,
            accent_border,
            accent_glow,
            accent_fg,
            panel_bg: with_alpha(base_hex, bg_alpha),
            panel_header_tint: match active_surface.as_str() {
                "solid" => Hsla::from(rgba(0)),
                "tinted" => with_alpha(acc_u, 0x1A),
                "liquid" => with_alpha(0xFFFFFF, (0x3C as f32 + 0x2E as f32 * sh) as u8),
                _ => with_alpha(acc_u, 0x0E),
            },
            specular_rim: match active_surface.as_str() {
                "solid" => Hsla::from(rgba(0)),
                "liquid" => rgba(0xFFFFFFFF).into(),
                _ => rgba(0xFFFFFFD8).into(),
            },
            inner_rim: match active_surface.as_str() {
                "liquid" => with_alpha(0xFFFFFF, (0x78 as f32 + 0x38 as f32 * sh) as u8),
                "tinted" => with_alpha(acc_u, 0x24),
                _ => Hsla::from(rgba(0)),
            },
            liquid_lens_bg,
            liquid_lens_rim,
            liquid_lens_caustic,
            liquid_caustic,
            pill_bg: with_alpha(base_hex, bg_alpha.max(0xE8)),
            input_bg,
            surface,
            surface_hover,
            surface_active,
            card_bg: with_alpha(card_hex, if is_hyperglass { (op * 124.0).round().clamp(72.0, 140.0) as u8 } else if is_liquid { 0xD2 } else { 0xF5 }),
            popover_bg: with_alpha(card_hex, if is_hyperglass { 0xCE } else if is_liquid { 0xEC } else { 0xFC }),
            tab_pill_bg: liquid_lens_bg,
            border,
            border_strong,
            text: rgb(custom.text.unwrap_or(0x0F172A)).into(),
            text_dim: custom
                .text_secondary
                .map(|(c, a)| with_alpha(c, a))
                .unwrap_or_else(|| rgba(0x0F172AB8).into()),
            text_muted: custom
                .text_tertiary
                .map(|(c, a)| with_alpha(c, a))
                .unwrap_or_else(|| rgba(0x0F172A7A).into()),
            ok: rgb(0x059669).into(),
            ok_bg: rgba(0x10B98124).into(),
            warn: rgb(0xD97706).into(),
            warn_bg: rgba(0xF59E0B24).into(),
            danger: rgb(danger_u).into(),
            danger_bg: with_alpha(danger_u, 0x22),
            hunk: rgb(0x0369A1).into(),
            accent_hex,
            rf_theme,
            rf_theme_folder,
            active_theme_id,
            active_theme_label,
            active_surface,
            active_surface_label,
            rf_font,
            rf_found,
            is_liquid,
            is_tinted,
            is_oled,
            font_family,
            material,
            glass_params,
            text_scale: user_scale,
            look_active: false,
            language: cli_lang,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_windows_registry_font_names() {
        assert_eq!(clean_font_family_name("JetBrains Mono Bold Italic (TrueType)"), Some("JetBrains Mono".into()));
        assert_eq!(clean_font_family_name("Segoe UI Variable Text Semibold (TrueType)"), Some("Segoe UI Variable Text".into()));
        assert_eq!(clean_font_family_name("Calibri & Cambria (TrueType)"), Some("Calibri".into()));
        assert_eq!(clean_font_family_name("@Malgun Gothic"), None);
    }

    #[test]
    fn applies_font_scale_and_custom_font_in_standalone_and_look_modes() {
        let mut cfg = Config::default();
        cfg.sync_rustyfiles_theme = false;
        cfg.sync_rustyfiles_font = false;
        cfg.font_scale = 1.25;
        cfg.custom_font = "Consolas".into();
        let p = load_palette_with_look(&cfg, None);
        assert_eq!(p.text_scale, 1.25);
        assert_eq!(p.font_family.as_deref(), Some("Consolas"));
        assert_eq!(f32::from(p.fs(12.0)), 15.0);

        let mut lf = LookFile::default();
        lf.text_percent = 110;
        lf.font = "Inter".into();
        cfg.sync_rustyfiles_theme = true;
        cfg.sync_rustyfiles_font = true;
        let p2 = load_palette_with_look(&cfg, Some(&lf));
        assert!((p2.text_scale - 1.375).abs() < 0.001);
        assert_eq!(p2.font_family.as_deref(), Some("Inter"));
    }
}
