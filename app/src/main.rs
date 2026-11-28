mod alsa_backend;
mod diagnostics;
mod i18n;
mod model;
mod profiles;
mod settings;
mod ui;

use gtk4::prelude::*;
use gtk4::Application;

use crate::alsa_backend::{ControlOp, create_backend};
use crate::diagnostics::{CheckStatus, collect_diagnostics};
use crate::profiles::load_all_profiles;
use crate::settings::{Lang, load_settings};

fn main() {
    let mut preferred_card: Option<String> = None;
    let mut force_demo = false;
    let mut headless_check = false;
    let mut forced_lang: Option<Lang> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => force_demo = true,
            "--check" => headless_check = true,
            "--card" => {
                preferred_card = args.next();
            }
            "--lang" => {
                if let Some(l) = args.next() {
                    forced_lang = match l.to_ascii_lowercase().as_str() {
                        "ru" => Some(Lang::Ru),
                        "en" => Some(Lang::En),
                        _ => None,
                    };
                }
            }
            "--help" | "-h" => {
                println!(
                    "sbx-command — Sound Blaster AE-7 Control Center (Rust + ALSA + GTK4)\n\
                     Usage: sbx-command [--card <id_or_name>] [--demo] [--check] [--lang en|ru]\n\
                     \n\
                     Options:\n\
                       --card <id>    Target specific ALSA card index or name (e.g. Creative)\n\
                       --demo         Run with AE-7 Simulator backend\n\
                       --check        Run CLI diagnostics + profile check and exit\n\
                       --lang en|ru   Override interface language"
                );
                return;
            }
            other => {
                eprintln!("Unknown option: {other}");
                std::process::exit(2);
            }
        }
    }

    let app_settings = load_settings();
    let lang = forced_lang.unwrap_or(app_settings.lang);

    if headless_check {
        let mut backend = create_backend(preferred_card.as_deref(), force_demo);
        let state = backend.state().clone();
        println!("Backend: {} (demo={})", state.backend_label, state.is_demo);
        for item in collect_diagnostics(&state, lang) {
            let tag = match item.status {
                CheckStatus::Ok => "OK",
                CheckStatus::Warning => "WARN",
                CheckStatus::Error => "ERR",
                CheckStatus::Info => "INFO",
            };
            println!("[{tag}] {}: {}", item.title, item.detail);
        }
        let profiles = load_all_profiles();
        println!("Loaded {} SBX profiles.", profiles.len());
        if state.is_demo {
            let _ = backend.apply(ControlOp::OutputTarget(1));
            let _ = backend.apply(ControlOp::DirectMode(true));
            assert!(backend.state().direct_mode);
            assert!(!backend.state().out_fx_enabled);
        }
        return;
    }

    let app = Application::builder()
        .application_id("io.github.soundblaster_ae7.Command")
        .build();

    let card_clone = preferred_card.clone();
    app.connect_activate(move |app| {
        ui::build_and_present(app, card_clone.clone(), force_demo, forced_lang);
    });

    app.run_with_args(&[] as &[&str]);
}

#[cfg(test)]
mod tests {
    use super::alsa_backend::{AudioBackend, ControlOp, SimulatedBackend};
    use super::i18n::{localize_profile_name, text};
    use super::model::{alsa_eq_raw_to_db, db_to_alsa_eq_raw, master_percent};
    use super::profiles::{builtin_profiles, eq_preset_bands_db};
    use super::settings::{Lang, ThemePreference, resolve_is_dark};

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

        let en = text(Lang::En);
        let ru = text(Lang::Ru);
        assert_ne!(en.nav_eq, ru.nav_eq);
        assert_ne!(en.theme_system, ru.theme_system);
        assert_eq!(localize_profile_name(Lang::Ru, "Music"), "Музыка");
        assert_eq!(localize_profile_name(Lang::En, "Music"), "Music");
    }
}
