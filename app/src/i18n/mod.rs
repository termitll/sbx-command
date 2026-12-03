// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Localization catalog (`i18n`) supporting 13 UI languages matching Sound Blaster Command.
//!
//! Western locales live in the `west` submodule and Eastern/Slavic/CJK locales
//! live in `east` to keep static translation tables easy to maintain.

mod east;
mod west;

use serde::Serialize;

use crate::settings::Lang;

/// Static table of localized UI strings returned by [`text`] for an active [`Lang`].
#[derive(Serialize)]
pub struct Text {
    /// Main window header title.
    pub app_title: &'static str,
    /// Header subtitle / hardware summary descriptor.
    pub app_subtitle: &'static str,
    /// Initial ready status indicator text.
    pub status_ready: &'static str,
    /// Status text displayed after applying an ALSA control change.
    pub status_applied: &'static str,
    /// Status text displayed after rescanning ALSA controls.
    pub status_rescanned: &'static str,
    /// Header badge label when running with the simulator backend.
    pub badge_demo: &'static str,
    /// Header badge prefix (`Live`, etc.) when bound to real ALSA hardware.
    pub badge_live_prefix: &'static str,
    /// Capability badge for extended patched CA0132 driver controls.
    pub cap_extended: &'static str,
    /// Capability badge for stock unpatched CA0132 kernel driver.
    pub cap_stock: &'static str,
    /// Capability badge for Realtek HDA codecs (`Audigy Fx V2`).
    pub cap_realtek: &'static str,
    /// Capability badge for USB Audio Class cards (`Audigy Fx Pro`).
    pub cap_usb: &'static str,
    /// Capability badge noting AE-9 DSP overlay / capture constraints.
    pub cap_ae9: &'static str,

    /// Theme dropdown label.
    pub theme_label: &'static str,
    /// System theme option label.
    pub theme_system: &'static str,
    /// Dark theme option label.
    pub theme_dark: &'static str,
    /// Light theme option label.
    pub theme_light: &'static str,
    /// Language dropdown label.
    pub lang_label: &'static str,
    /// Automatic OS locale option label.
    pub lang_system: &'static str,

    /// Navigation tab label for SBX Acoustic Engine.
    pub nav_sbx: &'static str,
    /// Navigation tab label for Equalizer.
    pub nav_eq: &'static str,
    /// Navigation tab label for Playback & Speakers.
    pub nav_playback: &'static str,
    /// Navigation tab label for Recording & CrystalVoice.
    pub nav_recording: &'static str,
    /// Navigation tab label for Mixer & Diagnostics.
    pub nav_mixer: &'static str,
    /// Navigation tab label for About & Log Collector.
    pub nav_about: &'static str,

    /// Persistent footer output button for Speakers.
    pub footer_speakers: &'static str,
    /// Persistent footer output button for Headphones.
    pub footer_headphones: &'static str,
    /// Persistent footer Direct Mode toggle label.
    pub footer_direct_mode: &'static str,
    /// Persistent footer Master Volume label.
    pub footer_master: &'static str,
    /// Persistent footer Sync button tooltip/text.
    pub footer_sync: &'static str,
    /// Low-master-volume warning banner shown on desktop CA0132 cards.
    pub footer_low_master_hint: &'static str,

    // SBX Tab
    /// SBX tab main title.
    pub sbx_title: &'static str,
    /// SBX tab description subtitle.
    pub sbx_desc: &'static str,
    /// Global SBX Acoustic Engine (`OutFX`) toggle label.
    pub sbx_engine_toggle: &'static str,
    /// Built-in and custom profiles section title.
    pub sbx_profiles: &'static str,
    /// Placeholder text in the save-custom-profile input field.
    pub sbx_profile_placeholder: &'static str,
    /// Save-profile button label.
    pub sbx_save_profile: &'static str,
    /// Active profile indicator prefix.
    pub sbx_profile_active: &'static str,
    /// Banner shown when SBX DSP is unavailable on Realtek/USB cards.
    pub sbx_no_hw_banner: &'static str,
    /// Localized display names for the 6 built-in profiles (`Music` .. `Pure / Flat`).
    pub profile_names: [&'static str; 6],

    /// SBX Surround title.
    pub fx_surround: &'static str,
    /// SBX Surround description.
    pub fx_surround_desc: &'static str,
    /// SBX Crystalizer title.
    pub fx_crystalizer: &'static str,
    /// SBX Crystalizer description.
    pub fx_crystalizer_desc: &'static str,
    /// SBX X-Bass title.
    pub fx_xbass: &'static str,
    /// SBX X-Bass description.
    pub fx_xbass_desc: &'static str,
    /// SBX X-Bass crossover frequency slider label.
    pub fx_xbass_xover: &'static str,
    /// SBX Smart Volume title.
    pub fx_smart_vol: &'static str,
    /// SBX Smart Volume description.
    pub fx_smart_vol_desc: &'static str,
    /// SBX Smart Volume operating mode selector label.
    pub fx_smart_vol_mode: &'static str,
    /// SBX Dialog Plus title.
    pub fx_dialog_plus: &'static str,
    /// SBX Dialog Plus description.
    pub fx_dialog_plus_desc: &'static str,
    /// Localized labels for Smart Volume modes (`Normal`, `Loud`, `Night`).
    pub smart_vol_modes: [&'static str; 3],

    // EQ Tab
    /// Equalizer tab main title.
    pub eq_title: &'static str,
    /// Equalizer tab description subtitle.
    pub eq_desc: &'static str,
    /// Reset equalizer bands to `0 dB` button label.
    pub eq_reset_flat: &'static str,
    /// Equalizer global preamp slider label.
    pub eq_preamp: &'static str,
    /// Badge text when patched `EQ Preamp Playback Volume` kcontrol is present.
    pub eq_preamp_ok: &'static str,
    /// Notice text when stock kernel lacks `EQ Preamp Playback Volume`.
    pub eq_preamp_missing: &'static str,
    /// Notice text when stock kernel only exposes EQ preset switching without per-band sliders.
    pub eq_bands_missing: &'static str,
    /// Banner shown when the card lacks hardware EQ (`Audigy Fx` models).
    pub eq_no_hw_banner: &'static str,
    /// Localized names for the 10 hardware EQ presets (`Flat` .. `Vocal`).
    pub eq_presets: [&'static str; 10],

    // Playback Tab
    /// Playback & Speakers tab title.
    pub pb_title: &'static str,
    /// Active output destination label.
    pub pb_active_output: &'static str,
    /// Auto-detect headphone jack toggle label.
    pub pb_auto_detect: &'static str,
    /// Direct Mode toggle label in Playback settings.
    pub pb_direct_mode: &'static str,
    /// Headphone impedance gain selector label.
    pub pb_hp_gain: &'static str,
    /// DAC digital filter selector label.
    pub pb_dac_filter: &'static str,
    /// Hint when headphone gain or DAC filter kcontrols are absent on this model/driver.
    pub pb_dac_missing: &'static str,
    /// AE-5 RGB LED strip card title.
    pub pb_led_title: &'static str,
    /// AE-5 RGB LED strip explanatory hint.
    pub pb_led_hint: &'static str,
    /// AE-5 LED strip diode count slider label.
    pub pb_led_count: &'static str,
    /// AE-5 LED strip color preset/picker label.
    pub pb_led_color: &'static str,
    /// Localized labels for the 6 quick RGB LED strip color presets.
    pub pb_led_presets: [&'static str; 6],
    /// Channel test button label.
    pub pb_test_btn: &'static str,
    /// Notice shown when clicking speaker test in demo mode.
    pub pb_test_demo: &'static str,
    /// Live status banner shown while an ALSA channel test sweep is playing.
    pub pb_test_playing: &'static str,
    /// Speaker Configuration section title.
    pub pb_spk_title: &'static str,
    /// Speaker surround layout selector label.
    pub pb_spk_cfg: &'static str,
    /// Full-range front speakers checkbox label.
    pub pb_full_front: &'static str,
    /// Full-range rear speakers checkbox label.
    pub pb_full_rear: &'static str,
    /// Bass Redirection toggle label.
    pub pb_bass_redir: &'static str,
    /// Bass Redirection crossover frequency slider label.
    pub pb_bass_xover: &'static str,
    /// Bass Redirection subwoofer gain slider label.
    pub pb_sub_gain: &'static str,
    /// Speaker Calibration section title.
    pub pb_cal_title: &'static str,
    /// Channel column heading in speaker calibration grid.
    pub pb_cal_ch: &'static str,
    /// Level trim (dB) column heading in speaker calibration grid.
    pub pb_cal_gain: &'static str,
    /// Propagation delay (ms) column heading in speaker calibration grid.
    pub pb_cal_delay: &'static str,
    /// Status badge when kernel exposes per-speaker calibration kcontrols.
    pub pb_cal_ok: &'static str,
    /// Hint when per-speaker calibration kcontrols are missing.
    pub pb_cal_missing: &'static str,
    /// Localized labels for the 6 calibrated speaker channels.
    pub pb_cal_channels: [&'static str; 6],
    /// Localized output target names (`[Speakers, Headphones]`).
    pub output_targets: [&'static str; 2],
    /// Localized headphone gain tier names (`[Normal, High, Direct]`).
    pub hp_gains: [&'static str; 3],
    /// Localized DAC filter mode names.
    pub dac_filters: [&'static str; 3],

    // Recording Tab
    /// Recording & CrystalVoice tab title.
    pub rec_title: &'static str,
    /// Recording tab subtitle.
    pub rec_desc: &'static str,
    /// Master CrystalVoice (`InFX`) toggle label.
    pub rec_crystalvoice: &'static str,
    /// Recording input source selector label.
    pub rec_input_src: &'static str,
    /// Microphone boost selector/toggle label.
    pub rec_mic_boost: &'static str,
    /// Capture enable/unmute switch label.
    pub rec_capture_en: &'static str,
    /// Capture recording gain slider label.
    pub rec_capture_vol: &'static str,
    /// Noise Reduction title.
    pub rec_nr: &'static str,
    /// Noise Reduction description.
    pub rec_nr_desc: &'static str,
    /// Mic Smart Volume title.
    pub rec_svm: &'static str,
    /// Mic Smart Volume description.
    pub rec_svm_desc: &'static str,
    /// Voice Focus beamforming title.
    pub rec_vf: &'static str,
    /// Voice Focus beamforming description.
    pub rec_vf_desc: &'static str,
    /// Acoustic Echo Cancellation toggle label.
    pub rec_aec: &'static str,
    /// Label suffix when AEC kcontrol is available.
    pub rec_aec_ok: &'static str,
    /// Hint when AEC kcontrol is disabled/unavailable in driver.
    pub rec_aec_disabled: &'static str,
    /// VoiceFX preset selector label.
    pub rec_voicefx: &'static str,
    /// Warning banner explaining AE-9 capture hardware lock (Hazard 4).
    pub rec_ae9_disabled_banner: &'static str,
    /// Banner shown when CrystalVoice DSP is absent (Realtek/USB models).
    pub rec_no_cv_banner: &'static str,
    /// Localized recording input source names (`[Microphone, Line In, Front Mic]`).
    pub input_sources: [&'static str; 3],

    // Mixer & Diagnostics Tab
    /// Analog mixer section title.
    pub mix_title: &'static str,
    /// Front channel fader label.
    pub mix_front: &'static str,
    /// Surround channel fader label.
    pub mix_surround: &'static str,
    /// Center channel fader label.
    pub mix_center: &'static str,
    /// LFE / subwoofer channel fader label.
    pub mix_lfe: &'static str,
    /// Side surround channel fader label.
    pub mix_side: &'static str,
    /// "What U Hear" loopback fader label.
    pub mix_wuh: &'static str,
    /// Diagnostics section heading.
    pub diag_title: &'static str,
    /// Diagnostics rescan button label.
    pub diag_rescan: &'static str,
    /// Raw ALSA kcontrol inspector heading.
    pub raw_title: &'static str,
    /// Raw ALSA kcontrol reload button label.
    pub raw_reload: &'static str,

    // Diagnostics content
    /// Diagnostic title when running inside WSL.
    pub diag_wsl_title: &'static str,
    /// Diagnostic detail explaining WSL PCIe limitations.
    pub diag_wsl_detail: &'static str,
    /// Diagnostic title for detected hardware/simulator backend.
    pub diag_hw_title: &'static str,
    /// Hardware diagnostic prefix in demo mode.
    pub diag_hw_demo: &'static str,
    /// Hardware diagnostic prefix in live ALSA mode.
    pub diag_hw_live: &'static str,
    /// Diagnostic warning title when Master volume is muted or low.
    pub diag_master_warn_title: &'static str,
    /// Localized word for "unmuted" in Master diagnostic message.
    pub diag_master_unmuted: &'static str,
    /// Localized word for "muted" in Master diagnostic message.
    pub diag_master_muted: &'static str,
    /// Actionable hint when Master volume is muted or <= 60%.
    pub diag_master_warn_hint: &'static str,
    /// Diagnostic OK title when Master volume is healthy.
    pub diag_master_ok_title: &'static str,
    /// Prefix string before percentage in Master OK diagnostic message.
    pub diag_master_ok_prefix: &'static str,
    /// Firmware diagnostic title.
    pub diag_fw_title: &'static str,
    /// Firmware diagnostic OK prefix.
    pub diag_fw_found: &'static str,
    /// Extra note about `ctefx-desktop.bin` for AE-5/AE-9/SBZ models.
    pub diag_fw_desktop_note: &'static str,
    /// Firmware missing error text.
    pub diag_fw_missing: &'static str,
    /// Driver architecture diagnostic title (Realtek/USB).
    pub diag_arch_title: &'static str,
    /// Realtek HDA architecture diagnostic detail.
    pub diag_arch_realtek: &'static str,
    /// USB Audio architecture diagnostic detail.
    pub diag_arch_usb: &'static str,
    /// AE-9 DSP overlay diagnostic title.
    pub diag_ae9_overlay_title: &'static str,
    /// AE-9 DSP overlay found message prefix.
    pub diag_ae9_overlay_ok: &'static str,
    /// AE-9 DSP overlay missing warning detail.
    pub diag_ae9_overlay_missing: &'static str,
    /// AE-9 analog capture lock diagnostic title.
    pub diag_ae9_cap_title: &'static str,
    /// AE-9 analog capture lock diagnostic detail.
    pub diag_ae9_cap_detail: &'static str,
    /// WirePlumber override rule diagnostic title.
    pub diag_wp_title: &'static str,
    /// WirePlumber override present detail prefix.
    pub diag_wp_present: &'static str,
    /// WirePlumber override missing detail template.
    pub diag_wp_missing_tpl: &'static str,
    /// Kernel `iommu=pt` cmdline diagnostic title.
    pub diag_iommu_title: &'static str,
    /// Kernel `iommu=pt` present detail.
    pub diag_iommu_ok: &'static str,
    /// Kernel `iommu=pt` missing informational/warning detail.
    pub diag_iommu_info: &'static str,
    /// Extended CA0132 DKMS kcontrols diagnostic title.
    pub diag_ext_title: &'static str,
    /// Extended CA0132 DKMS kcontrols present detail.
    pub diag_ext_ok: &'static str,
    /// Stock unpatched CA0132 kernel driver detail.
    pub diag_ext_stock: &'static str,

    // About & Log Collector Tab
    /// About & Log Collector tab title.
    pub about_title: &'static str,
    /// About & Log Collector tab subtitle.
    pub about_desc: &'static str,
    /// Version row label in About metadata card.
    pub about_version: &'static str,
    /// Active frontend row label (`GTK4` / `KDE Plasma 6`).
    pub about_frontend: &'static str,
    /// License row label.
    pub about_license: &'static str,
    /// GitHub repository row label.
    pub about_repo: &'static str,
    /// Log Collector section heading.
    pub logs_title: &'static str,
    /// Log Collector security/privacy/contents description.
    pub logs_desc: &'static str,
    /// Collect logs button label.
    pub logs_collect_btn: &'static str,
    /// Save log bundle to file button label.
    pub logs_save_btn: &'static str,
    /// Copy log bundle to clipboard button label.
    pub logs_copy_btn: &'static str,
    /// Initial placeholder text before logs are collected.
    pub logs_status_empty: &'static str,
    /// Progress indicator text while log collection runs on a background thread.
    pub logs_status_collecting: &'static str,
    /// Status badge when diagnostic logs are ready in the viewer.
    pub logs_status_ready: &'static str,
    /// Status badge after copying the log bundle to the system clipboard.
    pub logs_status_copied: &'static str,
    /// Status badge prefix after saving the log bundle to disk.
    pub logs_status_saved: &'static str,
}

/// Returns the static localization [`Text`] table matching `lang`.
pub fn text(lang: Lang) -> &'static Text {
    match lang {
        Lang::En => &west::EN,
        Lang::De => &west::DE,
        Lang::Es => &west::ES,
        Lang::Fr => &west::FR,
        Lang::It => &west::IT,
        Lang::Nl => &west::NL,
        Lang::PtBr => &west::PT_BR,
        Lang::Ru => &east::RU,
        Lang::Pl => &east::PL,
        Lang::Ja => &east::JA,
        Lang::Ko => &east::KO,
        Lang::ZhCn => &east::ZH_CN,
        Lang::ZhTw => &east::ZH_TW,
    }
}

/// Translates known built-in SBX profile names into `lang`, preserving custom names verbatim.
pub fn localize_profile_name(lang: Lang, name: &str) -> String {
    let t = text(lang);
    let idx = match name {
        "Music" => 0,
        "Cinema" => 1,
        "Gaming" => 2,
        "FPS Footsteps" => 3,
        "Night" => 4,
        "Pure / Flat" => 5,
        _ => return name.to_string(),
    };
    t.profile_names[idx].to_string()
}
