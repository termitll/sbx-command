use std::fs;
use std::path::PathBuf;

use crate::model::SbxProfile;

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

pub fn config_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("sbx-command");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("sbx-command");
    }
    PathBuf::from(".").join(".sbx-command")
}

pub fn profiles_path() -> PathBuf {
    config_dir().join("profiles.json")
}

pub fn load_all_profiles() -> Vec<SbxProfile> {
    let mut profiles = builtin_profiles();
    let path = profiles_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(user_profiles) = serde_json::from_str::<Vec<SbxProfile>>(&raw) {
            for up in user_profiles {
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

pub fn save_custom_profile(profile: &SbxProfile) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    let path = profiles_path();
    let mut existing: Vec<SbxProfile> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    if let Some(slot) = existing.iter_mut().find(|p| p.name == profile.name) {
        *slot = profile.clone();
    } else {
        existing.push(profile.clone());
    }

    let json = serde_json::to_string_pretty(&existing)
        .map_err(|e| format!("Failed to serialize profiles: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write {}: {e}", path.display()))
}
