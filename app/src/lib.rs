pub mod alsa_backend;
pub mod diagnostics;
#[cfg(feature = "kde-ffi")]
pub mod ffi;
pub mod i18n;
pub mod model;
pub mod profiles;
pub mod settings;

#[cfg(test)]
mod tests {
    use crate::alsa_backend::{AudioBackend, ControlOp, SimulatedBackend};
    use crate::i18n::{localize_profile_name, text};
    use crate::model::{alsa_eq_raw_to_db, db_to_alsa_eq_raw, master_percent};
    use crate::profiles::{builtin_profiles, eq_preset_bands_db};
    use crate::settings::{Lang, ThemePreference, resolve_is_dark};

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
