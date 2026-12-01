//! Terminal-driven UI palette.
//!
//! The terminal (foot) is the single source of truth. Colors are read from
//! `[colors]` / `[colors-dark]` in `$XDG_CONFIG_HOME/foot/foot.ini`:
//!
//! * `background` and `foreground` drive the neutral shades (base, surfaces,
//!   overlays, text);
//! * ANSI `regular1`-`regular6` drive the accents;
//! * the terminal cursor foreground becomes the UI "peach" accent.
//!
//! When the file is missing or a key is absent, the neutral defaults below
//! are used. Like the rest of the UI, colors are cached for the lifetime of
//! the process; restart the program to pick up changes.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub crust: u32,
    pub mantle: u32,
    pub base: u32,
    pub surface0: u32,
    pub surface1: u32,
    pub surface2: u32,
    pub overlay0: u32,
    pub text: u32,
    pub blue: u32,
    pub mauve: u32,
    pub red: u32,
    pub green: u32,
    pub yellow: u32,
    pub teal: u32,
    pub peach: u32,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            crust: 0xff12_1212,
            mantle: 0xff19_1919,
            base: 0xff1f_1f1f,
            surface0: 0xff33_3333,
            surface1: 0xff48_4848,
            surface2: 0xff5c_5c5c,
            overlay0: 0xff71_7171,
            text: 0xffd6_d6d6,
            blue: 0xff89_b4fa,
            // foot.ini's ANSI magenta (`regular5`).
            mauve: 0xfff5_c2e7,
            red: 0xfff3_8ba8,
            green: 0xffa6_e3a1,
            yellow: 0xfff9_e2af,
            teal: 0xff94_e2d5,
            peach: 0xfff5_e0dc,
        }
    }
}

/// Load and cache the palette once per process.
pub fn cached() -> &'static Palette {
    static PALETTE: OnceLock<Palette> = OnceLock::new();
    PALETTE.get_or_init(load)
}

/// Read `foot.ini` and derive the palette. Never fails: missing values fall
/// back to [`Palette::default`].
pub fn load() -> Palette {
    let fallback = Palette::default();
    let Some(path) = config_path() else {
        return fallback;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return fallback;
    };
    let raw = parse_colors(&text);
    if raw.is_empty() {
        return fallback;
    }

    let base = get(&raw, "background").unwrap_or(fallback.base);
    let text = get(&raw, "foreground").unwrap_or(fallback.text);

    // Neutrals are derived from the terminal background/foreground, so a light
    // or dark terminal theme both get sensible contrast.
    let crust = mix(base, 0x000000, 0.42);
    Palette {
        crust,
        mantle: mix(base, crust, 0.5),
        base,
        surface0: mix(base, text, 0.11),
        surface1: mix(base, text, 0.225),
        surface2: mix(base, text, 0.33),
        overlay0: mix(base, text, 0.45),
        text,
        blue: get(&raw, "regular4")
            .or_else(|| get(&raw, "urls"))
            .unwrap_or(fallback.blue),
        mauve: get(&raw, "regular5").unwrap_or(fallback.mauve),
        red: get(&raw, "regular1").unwrap_or(fallback.red),
        green: get(&raw, "regular2").unwrap_or(fallback.green),
        yellow: get(&raw, "regular3").unwrap_or(fallback.yellow),
        teal: get(&raw, "regular6").unwrap_or(fallback.teal),
        peach: cursor_fg(&raw).unwrap_or(fallback.peach),
    }
}

/// Location of the terminal config: `$XDG_CONFIG_HOME/foot/foot.ini`.
pub fn config_path() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir).join("foot/foot.ini"));
    }
    env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".config/foot/foot.ini"))
}

/// Collect key/value pairs from the color sections, later sections winning.
fn parse_colors(text: &str) -> HashMap<String, String> {
    let mut raw = HashMap::new();
    let mut in_colors = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let section = line.trim_matches(|c| c == '[' || c == ']').trim();
            in_colors = section == "colors" || section == "colors-dark" || section == "colors-light";
            continue;
        }
        if !in_colors {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            raw.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    raw
}

/// First word of a key, parsed as a color.
fn get(raw: &HashMap<String, String>, key: &str) -> Option<u32> {
    raw.get(key)
        .and_then(|value| value.split_whitespace().next())
        .and_then(parse_hex)
}

/// Second word of `cursor` (the text/cursor foreground).
fn cursor_fg(raw: &HashMap<String, String>) -> Option<u32> {
    raw.get("cursor")
        .and_then(|value| value.split_whitespace().nth(1))
        .and_then(parse_hex)
}

fn parse_hex(value: &str) -> Option<u32> {
    let value = value
        .trim()
        .trim_start_matches('#')
        .trim_start_matches("0x");
    match value.len() {
        6 => u32::from_str_radix(value, 16)
            .ok()
            .map(|v| 0xff00_0000 | v),
        // foot uses #RRGGBBAA; convert to the 0xAARRGGBB used by the tools.
        8 => u32::from_str_radix(value, 16)
            .ok()
            .map(|v| ((v & 0xff) << 24) | (v >> 8)),
        _ => None,
    }
}

/// Blend two `0xAARRGGBB` colors; `t` is 0.0 for `a`, 1.0 for `b`.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ar = (a >> 16) & 0xff;
    let ag = (a >> 8) & 0xff;
    let ab = a & 0xff;
    let br = (b >> 16) & 0xff;
    let bg = (b >> 8) & 0xff;
    let bb = b & 0xff;
    let r = (ar as f32 + (br as f32 - ar as f32) * t).round() as u32;
    let g = (ag as f32 + (bg as f32 - ag as f32) * t).round() as u32;
    let bl = (ab as f32 + (bb as f32 - ab as f32) * t).round() as u32;
    0xff00_0000 | (r << 16) | (g << 8) | bl
       }
