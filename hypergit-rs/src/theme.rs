use std::fs;
use std::path::PathBuf;

use gpui_kit::{Hsla, rgb, rgba};

use crate::config::Config;

#[derive(Clone, Debug, PartialEq)]
pub struct RfThemePreview {
    pub folder: String,
    pub label: String,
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
    pub active_theme_label: String,
    pub active_material: String,
    pub active_material_label: String,
    pub rf_font: String,
    pub rf_backdrop: String,
    pub rf_found: bool,
    pub is_hyperglass: bool,
    pub is_oled: bool,
    pub font_family: Option<String>,
}

fn rustyfiles_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("rustyfiles")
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

pub fn pretty_material_name(mat: &str) -> &'static str {
    match mat.trim().to_ascii_lowercase().as_str() {
        "mica" => "Mica",
        "micaalt" => "Mica Alt",
        "acrylic" => "Acrylic",
        "solid" => "Solid",
        "hyperglass" => "HyperGlass",
        "oled" => "OLED Black",
        _ => "Mica Alt",
    }
}

/// Parse `#RRGGBB` or `#RRGGBBAA` into `(rgb24, alpha8)`.
fn parse_hex_rgba(s: &str) -> Option<(u32, u8)> {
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

/// Scan `%APPDATA%\rustyfiles\themes\*` for installed custom themes (`theme.toml`) with preview swatches.
pub fn list_rustyfiles_themes(dark: bool) -> Vec<RfThemePreview> {
    let dir = rustyfiles_dir().join("themes");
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
                    out.push(RfThemePreview {
                        label: pretty_theme_name(folder),
                        folder: folder.to_string(),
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

fn read_theme_tokens(folder: &str, dark: bool) -> Option<CustomThemeTokens> {
    let path = rustyfiles_dir().join("themes").join(folder).join("theme.toml");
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

pub fn load_palette(cfg: &Config) -> Palette {
    let mut accent_hex = "#00B7C3".to_string();
    let mut rf_theme = "dark".to_string();
    let mut rf_theme_folder = String::new();
    let mut rf_font = String::new();
    let mut rf_backdrop = "micaalt".to_string();
    let mut hg_surface: f32 = 1.0;
    let mut hg_tint: f32 = 1.0;
    let mut hg_frost: f32 = 1.0;
    let mut rf_found = false;
    let mut dark = true;

    let settings_path = rustyfiles_dir().join("settings.toml");
    if settings_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&settings_path) {
            if let Ok(val) = toml::from_str::<toml::Value>(&raw) {
                rf_found = true;
                if let Some(t) = val.get("theme").and_then(|v| v.as_str()) {
                    rf_theme = t.trim().to_string();
                    if cfg.sync_rustyfiles_theme {
                        dark = !rf_theme.eq_ignore_ascii_case("light");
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
                if let Some(b) = val.get("backdrop").and_then(|v| v.as_str()) {
                    let norm = b.trim().to_ascii_lowercase();
                    if !norm.is_empty() {
                        rf_backdrop = norm;
                    }
                }
                let get_pct = |k: &str| {
                    val.get(k)
                        .and_then(|v| v.as_integer())
                        .map(|n| (n as f32 / 100.0).clamp(0.0, 2.0))
                        .unwrap_or(1.0)
                };
                hg_surface = get_pct("hg_surface");
                hg_tint = get_pct("hg_tint");
                hg_frost = get_pct("hg_frost");
            }
        }
    }

    match cfg.theme_override.as_str() {
        "dark" => dark = true,
        "light" => dark = false,
        _ => {}
    }

    // Resolve active background material (`auto` mirrors RustyFiles' `backdrop` setting!)
    let active_material = match cfg.glass_style.trim().to_ascii_lowercase().as_str() {
        "auto" | "" => {
            if cfg.sync_rustyfiles_theme {
                rf_backdrop.clone()
            } else {
                "micaalt".to_string()
            }
        }
        "obsidian" => "micaalt".to_string(),
        "frosted" => "acrylic".to_string(),
        "tinted" => "hyperglass".to_string(),
        other => other.to_string(),
    };
    let is_hyperglass = active_material == "hyperglass";
    let is_oled = active_material == "oled";
    let active_material_label = pretty_material_name(&active_material).to_string();

    if is_oled {
        dark = true;
    }

    // Resolve which custom RustyFiles theme pack to load (explicit pick > settings.toml `theme_folder`)
    let resolved_folder: Option<String> = if cfg.rustyfiles_theme_pick != "auto" && !cfg.rustyfiles_theme_pick.is_empty() {
        if cfg.rustyfiles_theme_pick == "none" {
            None
        } else {
            Some(cfg.rustyfiles_theme_pick.clone())
        }
    } else if cfg.sync_rustyfiles_theme && !rf_theme_folder.is_empty() {
        Some(rf_theme_folder.clone())
    } else {
        None
    };

    let custom = resolved_folder
        .as_deref()
        .and_then(|f| read_theme_tokens(f, dark))
        .unwrap_or_default();

    let active_theme_label = match resolved_folder.as_deref() {
        Some(f) => format!("{} · {}", pretty_theme_name(f), if is_oled { "OLED" } else if dark { "Dark" } else { "Light" }),
        None => format!("Default · {}", if is_oled { "OLED" } else if dark { "Dark" } else { "Light" }),
    };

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
    } else {
        let r = ((acc_u >> 16) & 0xFF) as f32;
        let g = ((acc_u >> 8) & 0xFF) as f32;
        let b = (acc_u & 0xFF) as f32;
        if 0.299 * r + 0.587 * g + 0.114 * b > 138.0 {
            rgb(0x061418).into()
        } else {
            rgb(0xFFFFFF).into()
        }
    };

    let font_family = if cfg.sync_rustyfiles_font && !rf_font.is_empty() {
        Some(rf_font.clone())
    } else {
        None
    };

    let danger_u = custom.danger.unwrap_or(if dark { 0xF87171 } else { 0xDC2626 });

    if dark {
        let base_default = match active_material.as_str() {
            "oled" => 0x000000,
            "mica" => 0x11161E,
            "acrylic" => 0x10151D,
            "hyperglass" => blend_rgb(0x0A1019, acc_u, (0.09 * hg_tint).clamp(0.0, 0.22)),
            "solid" => 0x0E1218,
            _ => 0x0B0F15, // micaalt
        };
        let mut base_hex = if is_oled {
            0x000000
        } else {
            custom.window_bg.unwrap_or(base_default)
        };
        if is_hyperglass {
            base_hex = blend_rgb(base_hex, acc_u, (0.08 * hg_tint).clamp(0.0, 0.2));
        } else if active_material == "mica" {
            base_hex = blend_rgb(base_hex, 0xDCE8F8, 0.04);
        }

        let bg_alpha: u8 = match active_material.as_str() {
            "solid" | "oled" => 0xFF,
            "mica" => 0xF5,
            "micaalt" => 0xF7,
            "acrylic" => 0xE6,
            "hyperglass" => ((0xE2 as f32 + 0x12 as f32 * hg_surface.clamp(0.0, 1.0)).round() as i32).clamp(0xDE, 0xF6) as u8,
            _ => 0xF6,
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
        let card_alpha: u8 = match active_material.as_str() {
            "solid" | "oled" => 0xF2,
            "acrylic" => 0xBA,
            "hyperglass" => ((0xB2 as f32 + 0x1E as f32 * hg_frost.clamp(0.0, 1.0)).round() as i32).clamp(0xA4, 0xDC) as u8,
            _ => 0xCA,
        };
        let input_bg = if is_oled {
            rgba(0xFFFFFF08).into()
        } else if is_hyperglass {
            rgba(0x00000058).into()
        } else {
            custom.content_bg.map(|c| with_alpha(c, 0xD4)).unwrap_or_else(|| rgba(0x00000046).into())
        };
        let surface = if is_oled {
            rgba(0xFFFFFF09).into()
        } else if is_hyperglass {
            with_alpha(blend_rgb(card_hex, acc_u, 0.05), card_alpha)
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
        } else if is_hyperglass {
            rgba(0xFFFFFF2E).into()
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.clamp(0x18, 0x38)))
                .unwrap_or_else(|| rgba(0xFFFFFF1A).into())
        };
        let border_strong = if is_oled {
            rgba(0xFFFFFF26).into()
        } else if is_hyperglass {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.25), 0x62)
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.saturating_add(0x22).clamp(0x34, 0x62)))
                .unwrap_or_else(|| rgba(0xFFFFFF32).into())
        };
        let panel_header_tint = match active_material.as_str() {
            "oled" => Hsla::from(rgba(0)),
            "hyperglass" => with_alpha(acc_u, (0x24 as f32 * hg_tint.clamp(0.4, 1.6)).round().clamp(16.0, 56.0) as u8),
            "acrylic" => rgba(0xFFFFFF0C).into(),
            _ => with_alpha(acc_u, 0x12),
        };
        let specular_rim = match active_material.as_str() {
            "oled" => rgba(0xFFFFFF14).into(),
            "hyperglass" => rgba(0xFFFFFF66).into(),
            "acrylic" => rgba(0xFFFFFF38).into(),
            _ => rgba(0xFFFFFF26).into(),
        };
        let inner_rim = match active_material.as_str() {
            "hyperglass" => rgba(0xFFFFFF26).into(),
            "acrylic" => rgba(0xFFFFFF14).into(),
            _ => Hsla::from(rgba(0)),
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
            pill_bg: if is_oled { rgb(0x000000).into() } else { with_alpha(base_hex, bg_alpha.max(0xDE)) },
            input_bg,
            surface,
            surface_hover,
            surface_active,
            card_bg: with_alpha(card_hex, if is_hyperglass { 0xB8 } else { 0xF2 }),
            popover_bg: with_alpha(pop_hex, if is_hyperglass { 0xEC } else { 0xFA }),
            tab_pill_bg: with_alpha(acc_u, if is_hyperglass { 0x36 } else { 0x2C }),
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
            active_theme_label,
            active_material,
            active_material_label,
            rf_font,
            rf_backdrop,
            rf_found,
            is_hyperglass,
            is_oled,
            font_family,
        }
    } else {
        let base_default = match active_material.as_str() {
            "mica" => 0xF2F4F9,
            "acrylic" => 0xF6F8FC,
            "hyperglass" => blend_rgb(0xF4F7FC, acc_u, (0.06 * hg_tint).clamp(0.0, 0.16)),
            "solid" => 0xF8FAFD,
            _ => 0xEDF1F7, // micaalt
        };
        let mut base_hex = custom.window_bg.unwrap_or(base_default);
        if is_hyperglass {
            base_hex = blend_rgb(base_hex, acc_u, (0.05 * hg_tint).clamp(0.0, 0.16));
        }
        let bg_alpha: u8 = match active_material.as_str() {
            "solid" => 0xFF,
            "mica" => 0xF5,
            "micaalt" => 0xF8,
            "acrylic" => 0xEA,
            "hyperglass" => ((0xE6 as f32 + 0x10 as f32 * hg_surface.clamp(0.0, 1.0)).round() as i32).clamp(0xE2, 0xF8) as u8,
            _ => 0xF8,
        };
        let card_hex = custom.card_bg.unwrap_or(0xFFFFFF);
        let input_bg = custom
            .content_bg
            .map(|c| with_alpha(c, if is_hyperglass { 0xC8 } else { 0xE6 }))
            .unwrap_or_else(|| rgba(0x0F172A0B).into());
        let surface = custom
            .card_bg
            .map(|c| with_alpha(c, if is_hyperglass { 0xA8 } else if active_material == "acrylic" { 0xB8 } else { 0xD4 }))
            .unwrap_or_else(|| rgba(0x0F172A0A).into());
        let surface_hover = custom
            .hover
            .map(|(c, a)| with_alpha(c, a.max(0x14)))
            .unwrap_or_else(|| rgba(0x0F172A16).into());
        let surface_active = custom
            .pressed
            .map(|(c, a)| with_alpha(c, a.max(0x20)))
            .unwrap_or_else(|| rgba(0x0F172A22).into());
        let border = if is_hyperglass {
            rgba(0x0F172A22).into()
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.clamp(0x16, 0x36)))
                .unwrap_or_else(|| rgba(0x0F172A1A).into())
        };
        let border_strong = if is_hyperglass {
            with_alpha(blend_rgb(0xFFFFFF, acc_u, 0.3), 0xB0)
        } else {
            custom
                .border
                .map(|(c, a)| with_alpha(c, a.saturating_add(0x22).clamp(0x30, 0x5C)))
                .unwrap_or_else(|| rgba(0x0F172A30).into())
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
            panel_header_tint: if is_hyperglass {
                with_alpha(acc_u, 0x1A)
            } else {
                with_alpha(acc_u, 0x0E)
            },
            specular_rim: if is_hyperglass { rgba(0xFFFFFFFA).into() } else { rgba(0xFFFFFFD8).into() },
            inner_rim: if is_hyperglass { rgba(0xFFFFFF88).into() } else { Hsla::from(rgba(0)) },
            pill_bg: with_alpha(base_hex, bg_alpha.max(0xE8)),
            input_bg,
            surface,
            surface_hover,
            surface_active,
            card_bg: with_alpha(card_hex, if is_hyperglass { 0xD8 } else { 0xF5 }),
            popover_bg: with_alpha(card_hex, 0xFC),
            tab_pill_bg: with_alpha(acc_u, 0x24),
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
            active_theme_label,
            active_material,
            active_material_label,
            rf_font,
            rf_backdrop,
            rf_found,
            is_hyperglass,
            is_oled,
            font_family,
        }
    }
}
