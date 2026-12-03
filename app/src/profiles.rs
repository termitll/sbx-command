// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Built-in and user-customized SBX Acoustic Engine + Equalizer profile storage.
//!
//! Custom profiles are sanitized and stored atomically with private (`0600`)
//! permissions in `$XDG_CONFIG_HOME/sbx-command/profiles.json`.

use std::fs::{self, OpenOptions};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::model::SbxProfile;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Built-in Sound Blaster Command SBX Acoustic Engine + 10-band EQ presets.
pub fn builtin_profiles() -> Vec<SbxProfile> {
    vec![
        SbxProfile {
            name: "Music".to_string(),
            out_fx_enabled: true,
            surround_on: true,
            surround_level: 33,
            crystalizer_on: true,
            crystalizer_level: 45,
            xbass_on: true,
            xbass_level: 35,
            xbass_xover_step: 8,
            smart_vol_on: false,
            smart_vol_level: 50,
            smart_vol_mode: 0,
            dialog_plus_on: false,
            dialog_plus_level: 30,
            eq_on: true,
            eq_preamp_db: 0,
            eq_bands_db: [2, 2, 1, 0, 0, 0, 1, 2, 2, 2],
        },
        SbxProfile {
            name: "Cinema".to_string(),
            out_fx_enabled: true,
            surround_on: true,
            surround_level: 75,
            crystalizer_on: true,
            crystalizer_level: 65,
            xbass_on: true,
            xbass_level: 60,
            xbass_xover_step: 10,
            smart_vol_on: true,
            smart_vol_level: 70,
            smart_vol_mode: 0,
            dialog_plus_on: true,
            dialog_plus_level: 55,
            eq_on: true,
            eq_preamp_db: 0,
            eq_bands_db: [3, 2, 1, 0, 0, 1, 2, 1, 2, 2],
        },
        SbxProfile {
            name: "Gaming".to_string(),
            out_fx_enabled: true,
            surround_on: true,
            surround_level: 67,
            crystalizer_on: true,
            crystalizer_level: 65,
            xbass_on: true,
            xbass_level: 50,
            xbass_xover_step: 8,
            smart_vol_on: true,
            smart_vol_level: 74,
            smart_vol_mode: 0,
            dialog_plus_on: false,
            dialog_plus_level: 50,
            eq_on: true,
            eq_preamp_db: 0,
            eq_bands_db: [2, 1, 0, 0, -1, 0, 1, 2, 3, 2],
        },
        SbxProfile {
            name: "FPS Footsteps".to_string(),
            out_fx_enabled: true,
            surround_on: true,
            surround_level: 85,
            crystalizer_on: true,
            crystalizer_level: 75,
            xbass_on: false,
            xbass_level: 20,
            xbass_xover_step: 6,
            smart_vol_on: true,
            smart_vol_level: 80,
            smart_vol_mode: 1,
            dialog_plus_on: true,
            dialog_plus_level: 60,
            eq_on: true,
            eq_preamp_db: 0,
            eq_bands_db: [-4, -3, -2, 0, 2, 3, 5, 6, 4, 2],
        },
        SbxProfile {
            name: "Night".to_string(),
            out_fx_enabled: true,
            surround_on: true,
            surround_level: 30,
            crystalizer_on: true,
            crystalizer_level: 40,
            xbass_on: false,
            xbass_level: 15,
            xbass_xover_step: 8,
            smart_vol_on: true,
            smart_vol_level: 90,
            smart_vol_mode: 2,
            dialog_plus_on: true,
            dialog_plus_level: 70,
            eq_on: false,
            eq_preamp_db: 0,
            eq_bands_db: [0; 10],
        },
        SbxProfile {
            name: "Pure / Flat".to_string(),
            out_fx_enabled: false,
            surround_on: false,
            surround_level: 0,
            crystalizer_on: false,
            crystalizer_level: 0,
            xbass_on: false,
            xbass_level: 0,
            xbass_xover_step: 8,
            smart_vol_on: false,
            smart_vol_level: 50,
            smart_vol_mode: 0,
            dialog_plus_on: false,
            dialog_plus_level: 0,
            eq_on: false,
            eq_preamp_db: 0,
            eq_bands_db: [0; 10],
        },
    ]
}

/// Hardware EQ presets mapped to integer dB approximations of `ca0132_alt_eq_presets`.
pub fn eq_preset_bands_db(idx: usize) -> [i64; 10] {
    match idx {
        0 => [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],           // Flat
        1 => [0, 1, 2, 0, 0, 0, 0, 2, 2, 2],           // Acoustic
        2 => [0, 6, 6, 3, 0, 0, 0, 0, 3, 3],           // Classical
        3 => [-1, 0, 1, 1, 1, 0, 0, 2, 3, 4],          // Country
        4 => [-1, 2, 3, 4, -1, -1, 0, 0, 4, 4],        // Dance
        5 => [0, 0, 1, 4, 4, 4, 0, 1, 3, 3],           // Jazz
        6 => [0, 2, 2, 0, 0, 0, 1, 2, 2, 2],           // New Age
        7 => [-2, 0, 2, 2, 0, -1, -1, 0, 3, 6],        // Pop
        8 => [-1, -1, 1, 2, -1, -1, 0, 0, 4, 4],       // Rock
        9 => [-2, -1, -1, 0, 3, 4, 3, 0, 0, 1],        // Vocal
        _ => [0; 10],
    }
}

/// Parses a raw environment path only when it is non-empty and absolute (per XDG Base Dir spec).
pub(crate) fn parse_abs_dir(val: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let raw = val?;
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    path.is_absolute().then_some(path)
}

/// Returns an environment path only if it is non-empty and absolute (per XDG Base Dir spec).
pub(crate) fn valid_abs_env_dir(var: &str) -> Option<PathBuf> {
    let val = std::env::var_os(var);
    parse_abs_dir(val.as_deref())
}

/// Resolves the user's base config directory (`$XDG_CONFIG_HOME` or `$HOME/.config`), never CWD.
pub(crate) fn xdg_config_root() -> Option<PathBuf> {
    if let Some(xdg) = valid_abs_env_dir("XDG_CONFIG_HOME") {
        return Some(xdg);
    }
    valid_abs_env_dir("HOME").map(|home| home.join(".config"))
}

/// Returns the application configuration directory (`<xdg_config_root>/sbx-command`).
pub fn config_dir() -> Option<PathBuf> {
    xdg_config_root().map(|root| root.join("sbx-command"))
}

/// Returns the filesystem path to the user custom presets file (`profiles.json`).
pub fn profiles_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("profiles.json"))
}

/// Writes `data` atomically into a private (`0600` on Unix) temporary file in the same
/// directory and renames it over `path`, avoiding truncation races and symlink following.
pub(crate) fn write_file_atomic_private(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;

    let dir = path
        .parent()
        .ok_or_else(|| format!("Invalid target path without parent: {}", path.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("Failed to create config dir: {e}"))?;

    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let tmp_path = dir.join(format!(".{file_name}.tmp.{pid}.{seq}"));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    opts.mode(0o600);

    let write_res = (|| -> std::io::Result<()> {
        let mut f = opts.open(&tmp_path)?;
        f.write_all(data)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed writing temp file {}: {e}", tmp_path.display()));
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed replacing {}: {e}", path.display()));
    }
    Ok(())
}

/// Trims/bounds-checks every numeric field of a deserialized [`SbxProfile`].
fn sanitize_profile(mut p: SbxProfile) -> SbxProfile {
    p.name = p.name.trim().chars().take(128).collect();
    p.surround_level = p.surround_level.clamp(0, 100);
    p.crystalizer_level = p.crystalizer_level.clamp(0, 100);
    p.xbass_level = p.xbass_level.clamp(0, 100);
    p.xbass_xover_step = p.xbass_xover_step.clamp(1, 100);
    p.smart_vol_level = p.smart_vol_level.clamp(0, 100);
    p.smart_vol_mode = p.smart_vol_mode.min(2);
    p.dialog_plus_level = p.dialog_plus_level.clamp(0, 100);
    p.eq_preamp_db = p.eq_preamp_db.clamp(-24, 24);
    for band in &mut p.eq_bands_db {
        *band = (*band).clamp(-24, 24);
    }
    p
}

/// Loads all built-in SBX profiles and merges sanitized custom entries from `profiles.json`.
///
/// If a user profile has the same name as a built-in profile, the user override
/// replaces the built-in entry in-place; otherwise it is appended.
pub fn load_all_profiles() -> Vec<SbxProfile> {
    let mut profiles = builtin_profiles();
    let Some(path) = profiles_path() else {
        return profiles;
    };
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(user_profiles) = serde_json::from_str::<Vec<SbxProfile>>(&raw) {
            for up in user_profiles {
                let up = sanitize_profile(up);
                if up.name.is_empty() {
                    continue;
                }
                if let Some(slot) = profiles.iter_mut().find(|p| p.name == up.name) {
                    *slot = up;
                } else {
                    profiles.push(up);
                }
            }
        }
    }
    profiles
}

/// Validates, sanitizes, and saves (or updates by name) a custom profile in `profiles.json`.
///
/// # Errors
/// Returns an error if the trimmed profile name is empty, if neither `HOME` nor
/// `XDG_CONFIG_HOME` is an absolute path, or if JSON serialization / atomic write fails.
pub fn save_custom_profile(profile: &SbxProfile) -> Result<(), String> {
    let clean = sanitize_profile(profile.clone());
    if clean.name.is_empty() {
        return Err("Profile name cannot be empty".to_string());
    }
    let path = profiles_path()
        .ok_or_else(|| "Refusing to save profiles without absolute HOME or XDG_CONFIG_HOME".to_string())?;
    let mut existing: Vec<SbxProfile> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    if let Some(slot) = existing.iter_mut().find(|p| p.name == clean.name) {
        *slot = clean;
    } else {
        existing.push(clean);
    }

    let json = serde_json::to_string_pretty(&existing)
        .map_err(|e| format!("Failed to serialize profiles: {e}"))?;
    write_file_atomic_private(&path, json.as_bytes())
}
