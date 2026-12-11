// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Shared core library (`sbx_core`) for Sound Blaster AE-series control.
//!
//! This crate houses all hardware-independent domain types, ALSA mixer and
//! HDA/USB card detection backends, XDG profile/settings persistence, locale
//! tables, system diagnostics, and CLI/diagnostic utilities in pure Rust.

/// Semantic version of the application package (`CARGO_PKG_VERSION`).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Upstream source repository URL displayed in the About view and logs.
pub const APP_REPO_URL: &str = "https://github.com/termitll/sbx-command";

/// ALSA hardware and simulated backends, card auto-detection, and mixer ops.
pub mod alsa_backend;
/// Pure-Rust CLI utilities (`diagnose`, `fix-sound`, `extract-ae9`, `install-dkms`).
pub mod cli;
/// Runtime system diagnostics covering driver, WirePlumber, and mixer state.
pub mod diagnostics;
/// Localization lookup tables and profile name translation helpers.
pub mod i18n;
/// Diagnostic log report collector with sensitive-value redaction.
pub mod logs;
/// Core card state, hardware capabilities, SBX profiles, and ALSA scaling math.
pub mod model;
/// Built-in and user-defined custom SBX preset storage (`profiles.json`).
pub mod profiles;
/// Persistent UI theme and language preferences with desktop auto-detection.
pub mod settings;
/// DE-agnostic pure-Rust graphical user interface (`iced` + `tiny-skia`).
pub mod ui;

#[cfg(test)]
mod tests {
    use crate::alsa_backend::{AudioBackend, ControlOp, SimulatedBackend};
    use crate::i18n::{localize_profile_name, text};
    use crate::model::{
        Ae7State, CardModel, DriverFamily, alsa_eq_raw_to_db, db_to_alsa_eq_raw, master_percent,
    };
    use crate::profiles::{builtin_profiles, eq_preset_bands_db};
    use crate::settings::{Lang, LangPreference, ThemePreference, resolve_is_dark};

    #[test]
    fn eq_db_conversion_roundtrip() {
        for db in -24..=24 {
            let raw = db_to_alsa_eq_raw(db);
            assert_eq!(alsa_eq_raw_to_db(raw), db);
        }
        assert_eq!(db_to_alsa_eq_raw(-50), 0);
        assert_eq!(db_to_alsa_eq_raw(50), 48);
    }

    #[test]
    fn direct_mode_saves_and_restores_outfx() {
        let mut sim = SimulatedBackend::new();
        assert!(sim.state().out_fx_enabled);
        assert!(!sim.state().direct_mode);

        sim.apply(ControlOp::DirectMode(true)).unwrap();
        assert!(sim.state().direct_mode);
        assert!(!sim.state().out_fx_enabled);

        sim.apply(ControlOp::DirectMode(false)).unwrap();
        assert!(!sim.state().direct_mode);
        assert!(sim.state().out_fx_enabled);
    }

    #[test]
    fn output_target_disables_auto_detect() {
        let mut sim = SimulatedBackend::new();
        sim.apply(ControlOp::HpAutoDetect(true)).unwrap();
        assert!(sim.state().hp_auto_detect);

        sim.apply(ControlOp::OutputTarget(1)).unwrap();
        assert!(!sim.state().hp_auto_detect);
        assert_eq!(sim.state().output_target, 1);
    }

    #[test]
    fn apply_sbx_profile_updates_eq_and_effects() {
        let mut sim = SimulatedBackend::new();
        let fps = builtin_profiles()
            .into_iter()
            .find(|p| p.name == "FPS Footsteps")
            .unwrap();
        sim.apply_profile(&fps).unwrap();
        assert!(sim.state().eq_on);
        assert_eq!(sim.state().surround_level, 85);
        assert_eq!(sim.state().eq_bands_db, fps.eq_bands_db);
    }

    #[test]
    fn eq_preset_and_master_percent_math() {
        assert_eq!(eq_preset_bands_db(0), [0; 10]);
        assert_eq!(master_percent(90, 99), 91);
        assert_eq!(master_percent(0, 0), 0);
    }

    #[test]
    fn theme_and_localization_sanity() {
        assert_eq!(ThemePreference::default(), ThemePreference::System);
        assert!(resolve_is_dark(ThemePreference::Dark));
        assert!(!resolve_is_dark(ThemePreference::Light));
        assert_eq!(ThemePreference::from_index(1), ThemePreference::Dark);
        assert_eq!(ThemePreference::from_index(2), ThemePreference::Light);
        assert_eq!(ThemePreference::from_index(0), ThemePreference::System);

        assert_eq!(LangPreference::default(), LangPreference::System);
        assert_eq!(LangPreference::parse("system"), Some(LangPreference::System));
        assert_eq!(LangPreference::parse("zh-TW"), Some(LangPreference::ZhTw));
        assert_eq!(LangPreference::System.to_index(), 0);
        assert_eq!(LangPreference::from_index(0), LangPreference::System);

        assert_eq!(Lang::ALL.len(), 13);
        for (idx, &lang) in Lang::ALL.iter().enumerate() {
            assert_eq!(Lang::from_index(idx), lang);
            assert_eq!(lang.to_index(), idx);
            let pref = LangPreference::from_lang(lang);
            assert_eq!(pref.to_index(), idx + 1);
            assert_eq!(LangPreference::from_index(idx + 1), pref);
            assert_eq!(pref.resolve(), lang);
            let t = text(lang);
            assert!(!t.lang_label.is_empty());
            assert!(!t.lang_system.is_empty());
            assert!(!t.nav_eq.is_empty());
            assert!(!localize_profile_name(lang, "Music").is_empty());
        }
        assert_eq!(Lang::parse("de_DE.UTF-8"), Some(Lang::De));
        assert_eq!(Lang::parse("zh-TW"), Some(Lang::ZhTw));
        assert_eq!(Lang::parse("pt-br"), Some(Lang::PtBr));

        let en = text(Lang::En);
        let ru = text(Lang::Ru);
        let ja = text(Lang::Ja);
        assert_ne!(en.nav_eq, ru.nav_eq);
        assert_ne!(en.nav_eq, ja.nav_eq);
        assert_ne!(en.theme_system, ru.theme_system);
        assert_eq!(localize_profile_name(Lang::Ru, "Music"), "Музыка");
        assert_eq!(localize_profile_name(Lang::En, "Music"), "Music");
    }

    #[test]
    fn demo_models_have_expected_capabilities() {
        assert_eq!(CardModel::from_cli_str("ae5plus"), Some(CardModel::Ae5));
        assert_eq!(CardModel::from_cli_str("zse"), Some(CardModel::Sbz));
        assert_eq!(CardModel::from_cli_str("ae-7"), Some(CardModel::Ae7));

        let ae7 = Ae7State::demo_for(CardModel::Ae7);
        assert!(ae7.caps.has_hp_gain);
        assert!(ae7.caps.has_sound_filter);
        assert!(!ae7.caps.has_led_strip);
        assert!(!ae7.caps.has_front_mic);

        let ae5 = Ae7State::demo_for(CardModel::Ae5);
        assert!(ae5.caps.has_hp_gain);
        assert!(ae5.caps.has_sound_filter);
        assert!(ae5.caps.has_led_strip);
        assert!(ae5.caps.has_front_mic);

        let sbz = Ae7State::demo_for(CardModel::Sbz);
        assert!(!sbz.caps.has_hp_gain);
        assert!(!sbz.caps.has_sound_filter);
        assert!(!sbz.caps.has_led_strip);
        assert!(sbz.caps.has_front_mic);
    }

    #[test]
    fn ae5_led_and_three_inputs_work_in_simulation() {
        let mut ae5 = SimulatedBackend::with_model(CardModel::Ae5);
        ae5.apply(ControlOp::LedStripColor(255, 64, 12)).unwrap();
        ae5.apply(ControlOp::LedStripCount(140)).unwrap();
        ae5.apply(ControlOp::InputSource(2)).unwrap();
        assert_eq!(ae5.state().led_strip_rgb, [255, 64, 12]);
        assert_eq!(ae5.state().led_strip_count, 100);
        assert_eq!(ae5.state().input_source, 2);

        let mut ae7 = SimulatedBackend::with_model(CardModel::Ae7);
        ae7.apply(ControlOp::InputSource(2)).unwrap();
        assert_eq!(ae7.state().input_source, 1);
    }

    #[test]
    fn stage2_and_ae9_models_expose_expected_capabilities() {
        assert_eq!(CardModel::from_cli_str("ae9"), Some(CardModel::Ae9));
        assert_eq!(CardModel::from_cli_str("fxv2"), Some(CardModel::AudigyFxV2));
        assert_eq!(CardModel::from_cli_str("fxpro"), Some(CardModel::AudigyFxPro));
        assert_eq!(CardModel::from_cli_str("aex"), None);

        let ae9 = Ae7State::demo_for(CardModel::Ae9);
        assert_eq!(ae9.driver_family, DriverFamily::Ca0132);
        assert!(ae9.caps.has_sbx_dsp);
        assert!(!ae9.caps.has_capture);
        assert!(ae9.caps.has_hp_gain);

        let mut fxv2 = SimulatedBackend::with_model(CardModel::AudigyFxV2);
        assert_eq!(fxv2.state().driver_family, DriverFamily::RealtekHda);
        assert!(!fxv2.state().caps.has_sbx_dsp);
        assert!(!fxv2.state().caps.has_hardware_eq);
        assert!(fxv2.state().caps.has_side_channel);
        assert_eq!(fxv2.state().speaker_cfg_options.len(), 4);
        fxv2.apply(ControlOp::SideVol(64)).unwrap();
        fxv2.apply(ControlOp::SideMute(false)).unwrap();
        assert_eq!(fxv2.state().side_vol, 64);
        assert!(!fxv2.state().side_unmuted);

        let fxpro = Ae7State::demo_for(CardModel::AudigyFxPro);
        assert_eq!(fxpro.driver_family, DriverFamily::UsbAudio);
        assert!(!fxpro.caps.has_sbx_dsp);
        assert!(fxpro.caps.has_capture);
        assert!(fxpro.caps.has_side_channel);
    }

    #[test]
    fn backend_enforces_ae9_hazard4_and_model_capabilities() {
        let mut ae9 = SimulatedBackend::with_model(CardModel::Ae9);
        assert!(ae9.apply(ControlOp::CaptureVol(50)).is_err());
        assert!(ae9.apply(ControlOp::CaptureMute(true)).is_err());
        assert!(ae9.apply(ControlOp::InputSource(0)).is_err());
        assert!(ae9.apply(ControlOp::MicBoost(1)).is_err());
        assert!(ae9.apply(ControlOp::WuhVol(40)).is_err());
        assert!(ae9.apply(ControlOp::NrOn(true)).is_err());
        assert!(ae9.apply(ControlOp::LedStripCount(10)).is_err());

        let mut fxv2 = SimulatedBackend::with_model(CardModel::AudigyFxV2);
        assert!(fxv2.apply(ControlOp::OutFxEnable(true)).is_err());
        assert!(fxv2.apply(ControlOp::EqBandDb(0, 3)).is_err());
        assert!(fxv2.apply(ControlOp::DirectMode(true)).is_err());
        assert!(fxv2.apply_profile(&builtin_profiles()[0]).is_err());

        let mut ae7 = SimulatedBackend::with_model(CardModel::Ae7);
        assert!(ae7.apply(ControlOp::LedStripColor(1, 2, 3)).is_err());
        assert!(ae7.apply(ControlOp::SideVol(50)).is_err());
    }

    #[test]
    fn xdg_path_validation_and_atomic_private_write() {
        use std::ffi::OsStr;
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;

        assert_eq!(crate::profiles::parse_abs_dir(None), None);
        assert_eq!(crate::profiles::parse_abs_dir(Some(OsStr::new(""))), None);
        assert_eq!(
            crate::profiles::parse_abs_dir(Some(OsStr::new("relative/cfg"))),
            None
        );
        assert!(crate::profiles::parse_abs_dir(Some(OsStr::new("/tmp/sbx-test"))).is_some());

        let uniq = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sbx_sec_test_{}_{}", std::process::id(), uniq));
        let target = dir.join("settings.json");
        crate::profiles::write_file_atomic_private(&target, br#"{"theme":"Dark"}"#).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), r#"{"theme":"Dark"}"#);
        #[cfg(unix)]
        {
            let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn eq_reset_flat_and_preset_enable_eq() {
        let mut sim = SimulatedBackend::new();
        sim.apply(ControlOp::DirectMode(true)).unwrap();
        assert!(sim.state().direct_mode);

        // Selecting a non-Flat preset auto-activates OutFX & EQ and populates bands.
        sim.apply(ControlOp::EqPreset(8)).unwrap();
        assert!(sim.state().eq_on);
        assert!(!sim.state().direct_mode);
        assert!(sim.state().out_fx_enabled);
        assert_eq!(sim.state().eq_preset, 8);
        assert_eq!(sim.state().eq_bands_db, eq_preset_bands_db(8));

        sim.apply(ControlOp::EqPreampDb(4)).unwrap();
        sim.apply(ControlOp::EqResetFlat).unwrap();
        assert_eq!(sim.state().eq_preset, 0);
        assert_eq!(sim.state().eq_preamp_db, 0);
        assert_eq!(sim.state().eq_bands_db, [0; 10]);
    }

    #[test]
    fn log_collector_includes_version_repo_and_redacts_home() {
        let sim = SimulatedBackend::new();
        let raw = sim.raw_controls();
        let report = crate::logs::collect_log_report(sim.state(), &raw, Lang::En, "TestRunner");
        assert!(report.contains(crate::APP_VERSION));
        assert!(report.contains(crate::APP_REPO_URL));
        assert!(report.contains("Active ALSA Raw Controls"));

        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() && trimmed != "/" {
                let sample = format!("path={trimmed}/secret/file.conf");
                let cleaned = crate::logs::redact_sensitive(&sample);
                assert!(!cleaned.contains(trimmed));
                assert!(cleaned.contains("~/secret/file.conf"));
            }
        }
    }
}
