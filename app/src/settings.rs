use std::fs;
use std::path::PathBuf;

#[cfg(feature = "gtk-ui")]
use gtk4::gio;
#[cfg(feature = "gtk-ui")]
use gtk4::prelude::SettingsExt;
use serde::{Deserialize, Serialize};

use crate::profiles::config_dir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemePreference {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Dark,
            2 => Self::Light,
            _ => Self::System,
        }
    }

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
    En,
    De,
    Es,
    Fr,
    It,
    ZhCn,
    ZhTw,
    Ja,
    Ko,
    Pl,
    Ru,
    Nl,
    PtBr,
}

/// Persisted language preference (`System` follows the OS locale dynamically).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LangPreference {
    #[default]
    System,
    En,
    De,
    Es,
    Fr,
    It,
    ZhCn,
    ZhTw,
    Ja,
    Ko,
    Pl,
    Ru,
    Nl,
    PtBr,
}

impl Lang {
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

    pub const fn cli_code(self) -> &'static str {
        self.meta().0
    }

    pub const fn serde_code(self) -> &'static str {
        self.meta().1
    }

    pub const fn display_name(self) -> &'static str {
        self.meta().2
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::En)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&l| l == self).unwrap_or(0)
    }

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

    pub fn from_index(idx: usize) -> Self {
        if idx == 0 {
            Self::System
        } else {
            Self::from_lang(Lang::from_index(idx - 1))
        }
    }

    pub fn to_index(self) -> usize {
        match self.to_lang() {
            None => 0,
            Some(lang) => lang.to_index() + 1,
        }
    }

    pub const fn serde_code(self) -> &'static str {
        match self.to_lang() {
            None => "System",
            Some(lang) => lang.serde_code(),
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase();
        if norm == "system" || norm == "auto" {
            return Some(Self::System);
        }
        Lang::parse(raw).map(Self::from_lang)
    }

    pub fn resolve(self) -> Lang {
        self.to_lang().unwrap_or_else(detect_system_lang)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default)]
    pub lang: LangPreference,
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) {
    let dir = config_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(settings_path(), json);
    }
}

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
    let xdg_cfg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    if let Some(cfg_dir) = xdg_cfg {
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

    #[cfg(feature = "gtk-ui")]
    {
        if let Some(source) = gio::SettingsSchemaSource::default() {
            if source.lookup("org.gnome.desktop.interface", true).is_some() {
                let gsettings = gio::Settings::new("org.gnome.desktop.interface");
                if gsettings
                    .settings_schema()
                    .is_some_and(|s| s.has_key("color-scheme"))
                {
                    let scheme = gsettings.string("color-scheme");
                    if scheme == "prefer-dark" {
                        return true;
                    }
                    if scheme == "prefer-light" {
                        return false;
                    }
                }
                if gsettings
                    .settings_schema()
                    .is_some_and(|s| s.has_key("gtk-theme"))
                {
                    let theme = gsettings.string("gtk-theme").to_ascii_lowercase();
                    if theme.contains("dark") {
                        return true;
                    }
                }
            }
        }

        if let Some(gtk_settings) = gtk4::Settings::default() {
            return gtk_settings.is_gtk_application_prefer_dark_theme();
        }
    }

    true
}
