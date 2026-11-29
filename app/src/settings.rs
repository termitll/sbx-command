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

/// UI languages matching Creative Sound Blaster Command's shipped localization packs.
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
            _ => None,
        }
    }
}

impl Default for Lang {
    fn default() -> Self {
        detect_system_lang()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppSettings {
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default)]
    pub lang: Lang,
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

pub fn detect_system_lang() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(parsed) = Lang::parse(&val) {
                return parsed;
            }
            let prefix = val.split(['_', '-', '.']).next().unwrap_or("");
            if let Some(parsed) = Lang::parse(prefix) {
                return parsed;
            }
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
