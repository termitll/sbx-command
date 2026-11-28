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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Ru,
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
            let low = val.to_ascii_lowercase();
            if low.starts_with("ru") {
                return Lang::Ru;
            }
            if !low.is_empty() && low != "c" && low != "posix" {
                return Lang::En;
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
