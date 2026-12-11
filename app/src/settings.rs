// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Persistent UI settings (`settings.json`), theme resolution, and locale detection.
//!
//! Settings live under `$XDG_CONFIG_HOME/sbx-command/settings.json` (or
//! `~/.config/sbx-command/settings.json`) and fall back gracefully to desktop
//! environment hints (`GTK_THEME`, GSettings `color-scheme`, POSIX locale vars,
//! and KDE `plasma-localerc`) when set to `System`.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::profiles::{config_dir, write_file_atomic_private, xdg_config_root};

/// User-selected visual theme mode persisted in `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemePreference {
    /// Follow the active desktop theme / `GTK_THEME` / GSettings color scheme.
    #[default]
    System,
    /// Force dark styling regardless of desktop theme.
    Dark,
    /// Force light styling regardless of desktop theme.
    Light,
}

impl ThemePreference {
    /// Maps a UI dropdown index (`0 = System`, `1 = Dark`, `2 = Light`) to [`ThemePreference`].
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Dark,
            2 => Self::Light,
            _ => Self::System,
        }
    }

    /// Returns the UI dropdown index corresponding to this [`ThemePreference`].
    pub fn to_index(self) -> usize {
        match self {
            Self::System => 0,
            Self::Dark => 1,
            Self::Light => 2,
        }
    }
}

/// Concrete UI languages matching Creative Sound Blaster Command's localization packs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    /// English (`en`).
    En,
    /// German (`de`).
    De,
    /// Spanish (`es`).
    Es,
    /// French (`fr`).
    Fr,
    /// Italian (`it`).
    It,
    /// Simplified Chinese (`zh-cn`).
    ZhCn,
    /// Traditional Chinese (`zh-tw`).
    ZhTw,
    /// Japanese (`ja`).
    Ja,
    /// Korean (`ko`).
    Ko,
    /// Polish (`pl`).
    Pl,
    /// Russian (`ru`).
    Ru,
    /// Dutch (`nl`).
    Nl,
    /// Brazilian Portuguese (`pt-br`).
    PtBr,
}

/// Persisted language preference (`System` follows the OS locale dynamically).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LangPreference {
    /// Dynamically detect the system/session locale on startup.
    #[default]
    System,
    /// Fixed English UI (`en`).
    En,
    /// Fixed German UI (`de`).
    De,
    /// Fixed Spanish UI (`es`).
    Es,
    /// Fixed French UI (`fr`).
    Fr,
    /// Fixed Italian UI (`it`).
    It,
    /// Fixed Simplified Chinese UI (`zh-cn`).
    ZhCn,
    /// Fixed Traditional Chinese UI (`zh-tw`).
    ZhTw,
    /// Fixed Japanese UI (`ja`).
    Ja,
    /// Fixed Korean UI (`ko`).
    Ko,
    /// Fixed Polish UI (`pl`).
    Pl,
    /// Fixed Russian UI (`ru`).
    Ru,
    /// Fixed Dutch UI (`nl`).
    Nl,
    /// Fixed Brazilian Portuguese UI (`pt-br`).
    PtBr,
}

impl Lang {
    /// Ordered list of all 13 concrete UI localizations shown in settings dropdowns.
    pub const ALL: [Self; 13] = [
        Self::En,
        Self::De,
        Self::Es,
        Self::Fr,
        Self::It,
        Self::ZhCn,
        Self::ZhTw,
        Self::Ja,
        Self::Ko,
        Self::Pl,
        Self::Ru,
        Self::Nl,
        Self::PtBr,
    ];

    /// Returns `(cli_code, serde_code, native_display_label)`.
    pub const fn meta(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::En => ("en", "En", "English"),
            Self::De => ("de", "De", "Deutsch"),
            Self::Es => ("es", "Es", "Español"),
            Self::Fr => ("fr", "Fr", "Français"),
            Self::It => ("it", "It", "Italiano"),
            Self::ZhCn => ("zh-cn", "ZhCn", "简体中文"),
            Self::ZhTw => ("zh-tw", "ZhTw", "繁體中文"),
            Self::Ja => ("ja", "Ja", "日本語"),
            Self::Ko => ("ko", "Ko", "한국어"),
            Self::Pl => ("pl", "Pl", "Polski"),
            Self::Ru => ("ru", "Ru", "Русский"),
            Self::Nl => ("nl", "Nl", "Nederlands"),
            Self::PtBr => ("pt-br", "PtBr", "Português"),
        }
    }

    /// Returns the lowercase CLI / BCP-47-like code (for example `"en"`, `"zh-cn"`).
    pub const fn cli_code(self) -> &'static str {
        self.meta().0
    }

    /// Returns the serde enum variant name used across JSON and FFI APIs.
    pub const fn serde_code(self) -> &'static str {
        self.meta().1
    }

    /// Returns the localized autonym displayed in language selector dropdowns.
    pub const fn display_name(self) -> &'static str {
        self.meta().2
    }

    /// Maps an index in [`Lang::ALL`] back to a [`Lang`], defaulting to [`Lang::En`].
    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::En)
    }

    /// Returns the zero-based position of this language in [`Lang::ALL`].
    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&l| l == self).unwrap_or(0)
    }

    /// Parses a POSIX locale string or CLI language tag (stripping encoding/modifiers).
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw
            .split(['.', '@'])
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .to_ascii_lowercase()
            .replace('_', "-");
        match trimmed.as_str() {
            "en" | "en-us" | "en-gb" => Some(Self::En),
            "de" | "de-de" | "de-at" | "de-ch" => Some(Self::De),
            "es" | "es-es" | "es-mx" | "es-419" => Some(Self::Es),
            "fr" | "fr-fr" | "fr-ca" => Some(Self::Fr),
            "it" | "it-it" => Some(Self::It),
            "zh-cn" | "zh-sg" | "zh-hans" | "zhcn" | "zh" => Some(Self::ZhCn),
            "zh-tw" | "zh-hk" | "zh-mo" | "zh-hant" | "zhtw" => Some(Self::ZhTw),
            "ja" | "ja-jp" | "jp" => Some(Self::Ja),
            "ko" | "ko-kr" | "kr" => Some(Self::Ko),
            "pl" | "pl-pl" => Some(Self::Pl),
            "ru" | "ru-ru" => Some(Self::Ru),
            "nl" | "nl-nl" | "nl-be" => Some(Self::Nl),
            "pt-br" | "ptbr" | "pt" | "pt-pt" => Some(Self::PtBr),
            _ => {
                let prefix = trimmed.split('-').next().unwrap_or("");
                match prefix {
                    "en" => Some(Self::En),
                    "de" => Some(Self::De),
                    "es" => Some(Self::Es),
                    "fr" => Some(Self::Fr),
                    "it" => Some(Self::It),
                    "zh" => Some(Self::ZhCn),
                    "ja" => Some(Self::Ja),
                    "ko" => Some(Self::Ko),
                    "pl" => Some(Self::Pl),
                    "ru" => Some(Self::Ru),
                    "nl" => Some(Self::Nl),
                    "pt" => Some(Self::PtBr),
                    _ => None,
                }
            }
        }
    }
}

impl Default for Lang {
    fn default() -> Self {
        detect_system_lang()
    }
}

impl LangPreference {
    /// Converts a concrete [`Lang`] into its corresponding fixed [`LangPreference`].
    pub const fn from_lang(lang: Lang) -> Self {
        match lang {
            Lang::En => Self::En,
            Lang::De => Self::De,
            Lang::Es => Self::Es,
            Lang::Fr => Self::Fr,
            Lang::It => Self::It,
            Lang::ZhCn => Self::ZhCn,
            Lang::ZhTw => Self::ZhTw,
            Lang::Ja => Self::Ja,
            Lang::Ko => Self::Ko,
            Lang::Pl => Self::Pl,
            Lang::Ru => Self::Ru,
            Lang::Nl => Self::Nl,
            Lang::PtBr => Self::PtBr,
        }
    }

    /// Extracts the fixed [`Lang`], or `None` when set to [`LangPreference::System`].
    pub const fn to_lang(self) -> Option<Lang> {
        match self {
            Self::System => None,
            Self::En => Some(Lang::En),
            Self::De => Some(Lang::De),
            Self::Es => Some(Lang::Es),
            Self::Fr => Some(Lang::Fr),
            Self::It => Some(Lang::It),
            Self::ZhCn => Some(Lang::ZhCn),
            Self::ZhTw => Some(Lang::ZhTw),
            Self::Ja => Some(Lang::Ja),
            Self::Ko => Some(Lang::Ko),
            Self::Pl => Some(Lang::Pl),
            Self::Ru => Some(Lang::Ru),
            Self::Nl => Some(Lang::Nl),
            Self::PtBr => Some(Lang::PtBr),
        }
    }

    /// Maps a UI dropdown index (`0 = System`, `1..=13 = Lang::ALL`) to [`LangPreference`].
    pub fn from_index(idx: usize) -> Self {
        if idx == 0 {
            Self::System
        } else {
            Self::from_lang(Lang::from_index(idx - 1))
        }
    }

    /// Returns the UI dropdown index (`0 = System`, `1..=13`) for this [`LangPreference`].
    pub fn to_index(self) -> usize {
        match self.to_lang() {
            None => 0,
            Some(lang) => lang.to_index() + 1,
        }
    }

    /// Returns `"System"` or the concrete language's serde code.
    pub const fn serde_code(self) -> &'static str {
        match self.to_lang() {
            None => "System",
            Some(lang) => lang.serde_code(),
        }
    }

    /// Parses `"system"`, `"auto"`, or any language code accepted by [`Lang::parse`].
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase();
        if norm == "system" || norm == "auto" {
            return Some(Self::System);
        }
        Lang::parse(raw).map(Self::from_lang)
    }

    /// Resolves this preference into a concrete [`Lang`], auto-detecting on `System`.
    pub fn resolve(self) -> Lang {
        self.to_lang().unwrap_or_else(detect_system_lang)
    }
}

/// Top-level user preferences serialized to `settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    /// Active theme preference (`System`, `Dark`, or `Light`).
    #[serde(default)]
    pub theme: ThemePreference,
    /// Active language preference (`System` or an explicit [`LangPreference`] variant).
    #[serde(default)]
    pub lang: LangPreference,
}

/// Returns the path to `settings.json` inside [`config_dir`], if available.
pub fn settings_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.json"))
}

/// Loads [`AppSettings`] from disk, falling back to defaults if missing or invalid JSON.
pub fn load_settings() -> AppSettings {
    let Some(path) = settings_path() else {
        return AppSettings::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Persists [`AppSettings`] atomically with `0600` Unix permissions when a config dir exists.
pub fn save_settings(settings: &AppSettings) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = write_file_atomic_private(&path, json.as_bytes());
    }
}

/// Parses a colon-separated locale list (as used by `LANGUAGE`) while skipping `C`/`POSIX`.
fn parse_locale_candidates(raw: &str) -> Option<Lang> {
    for part in raw.split(':') {
        let item = part
            .trim()
            .trim_matches(|c| c == '"' || c == '\'');
        let low = item.to_ascii_lowercase();
        if low.is_empty() || low == "c" || low == "c.utf-8" || low == "c.utf8" || low == "posix" {
            continue;
        }
        if let Some(lang) = Lang::parse(item) {
            return Some(lang);
        }
    }
    None
}

/// Searches INI/shell-style `key=value` lines in `path` in `keys` priority order.
fn read_locale_file(path: &PathBuf, keys: &[&str]) -> Option<Lang> {
    let content = fs::read_to_string(path).ok()?;
    for key in keys {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.starts_with('[') {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix(key) {
                if let Some(val) = rest.trim_start().strip_prefix('=') {
                    if let Some(lang) = parse_locale_candidates(val) {
                        return Some(lang);
                    }
                }
            }
        }
    }
    None
}

/// Detects the active OS/session UI language, falling back to [`Lang::En`].
///
/// Checks `LC_ALL`/`LC_MESSAGES`/`LANGUAGE`/`LANG`, then KDE/XDG user locale
/// files (`plasma-localerc`, `user-dirs.locale`), and finally `/etc/locale.conf`
/// or `/etc/default/locale`.
pub fn detect_system_lang() -> Lang {
    // 1. Standard POSIX / GNU gettext environment variables (LANGUAGE supports colon lists)
    for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(lang) = parse_locale_candidates(&val) {
                return lang;
            }
        }
    }

    // 2. XDG / KDE Plasma 6 user locale configs (~/.config/plasma-localerc, user-dirs.locale)
    if let Some(cfg_dir) = xdg_config_root() {
        if let Some(lang) = read_locale_file(&cfg_dir.join("plasma-localerc"), &["Language", "LANG"]) {
            return lang;
        }
        if let Ok(user_dir_loc) = fs::read_to_string(cfg_dir.join("user-dirs.locale")) {
            if let Some(lang) = parse_locale_candidates(&user_dir_loc) {
                return lang;
            }
        }
    }

    // 3. System-wide distro locale config files
    for sys_path in ["/etc/locale.conf", "/etc/default/locale"] {
        if let Some(lang) = read_locale_file(
            &PathBuf::from(sys_path),
            &["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"],
        ) {
            return lang;
        }
    }

    Lang::En
}

/// Resolves whether the UI should render in dark mode for the given preference.
pub fn resolve_is_dark(pref: ThemePreference) -> bool {
    match pref {
        ThemePreference::Dark => true,
        ThemePreference::Light => false,
        ThemePreference::System => detect_system_dark(),
    }
}

/// Detects whether the current desktop session prefers a dark color scheme.
///
/// Checks `GTK_THEME`, KDE `kdeglobals`, and `gsettings color-scheme` (when installed)
/// without linking desktop-specific libraries, defaulting to `true`.
pub fn detect_system_dark() -> bool {
    if let Ok(env_theme) = std::env::var("GTK_THEME") {
        let low = env_theme.to_ascii_lowercase();
        if low.contains("dark") {
            return true;
        }
        if low.contains("light") {
            return false;
        }
    }

    if let Some(cfg_dir) = xdg_config_root() {
        if let Ok(kdeglobals) = fs::read_to_string(cfg_dir.join("kdeglobals")) {
            let mut in_window_colors = false;
            for line in kdeglobals.lines() {
                let t = line.trim();
                if t.starts_with('[') {
                    in_window_colors = t.eq_ignore_ascii_case("[Colors:Window]");
                    continue;
                }
                if let Some(val) = t.strip_prefix("ColorScheme=").or_else(|| t.strip_prefix("LookAndFeelPackage=")) {
                    let low = val.trim().to_ascii_lowercase();
                    if low.contains("dark") {
                        return true;
                    }
                    if low.contains("light") || (low.contains("breeze") && !low.contains("dark")) {
                        return false;
                    }
                }
                if in_window_colors {
                    if let Some(rgb) = t.strip_prefix("BackgroundNormal=") {
                        let nums: Vec<u16> = rgb
                            .split(',')
                            .filter_map(|p| p.trim().parse::<u16>().ok())
                            .collect();
                        if nums.len() >= 3 {
                            let luma = (299 * nums[0] + 587 * nums[1] + 114 * nums[2]) / 1000;
                            return luma < 128;
                        }
                    }
                }
            }
        }
    }

    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            if s.contains("prefer-dark") {
                return true;
            }
            if s.contains("prefer-light") {
                return false;
            }
        }
    }

    true
}
