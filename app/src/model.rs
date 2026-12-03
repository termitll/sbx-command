// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Core domain model, hardware capability matrix, and ALSA control constants.
//!
//! Defines `Ae7State`, `SbxProfile`, `CardModel`, `KernelCapabilities`,
//! exact ALSA mixer element identifiers in `ctl_names`, and dB-to-raw scaling
//! helpers shared between both the GTK4 and KDE/Qt6 frontends.

use serde::{Deserialize, Serialize};

/// Center-frequency labels for the 10-band hardware graphic equalizer.
pub const EQ_BAND_LABELS: [&str; 10] = [
    "31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz",
    "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
];

/// Analog speaker layout labels corresponding to `Surround Channel Config` indices.
pub const SPEAKER_CONFIGS: [&str; 5] = ["2.0", "2.1", "4.0", "4.1", "5.1"];

/// Realtek ALC1220 (`Audigy Fx V2`) microphone boost gain steps in decibels.
pub const MIC_BOOST_STEPS: [&str; 4] = ["0 dB", "10 dB", "20 dB", "30 dB"];

/// Hardware VoiceFX pitch/character preset names exposed by `VoiceFX Capture Switch`.
pub const VOICEFX_PRESETS: [&str; 14] = [
    "Neutral", "Female2Male", "Male2Female", "ScrappyKid", "Elderly",
    "Orc", "Elf", "Dwarf", "AlienBrute", "Robot",
    "Marine", "Emo", "DeepVoice", "Munchkin",
];

/// Exact ALSA kcontrol names exposed by `sound/hda/codecs/ca0132.c`
/// (plus extensions from `0001-ca0132-ae7-sbc-controls.patch`).
pub mod ctl_names {
    /// Master playback volume control (`0..=max`, typically `0..=99`).
    pub const MASTER_VOL: &str = "Master Playback Volume";
    /// Master playback mute switch.
    pub const MASTER_SW: &str = "Master Playback Switch";
    /// Front L/R analog channel playback volume.
    pub const FRONT_VOL: &str = "Front Playback Volume";
    /// Front L/R analog channel playback mute switch.
    pub const FRONT_SW: &str = "Front Playback Switch";
    /// Rear / surround analog channel playback volume.
    pub const SURROUND_VOL: &str = "Surround Playback Volume";
    /// Rear / surround analog channel playback mute switch.
    pub const SURROUND_SW: &str = "Surround Playback Switch";
    /// Center analog channel playback volume.
    pub const CENTER_VOL: &str = "Center Playback Volume";
    /// Center analog channel playback mute switch.
    pub const CENTER_SW: &str = "Center Playback Switch";
    /// Subwoofer / LFE analog channel playback volume.
    pub const LFE_VOL: &str = "LFE Playback Volume";
    /// Subwoofer / LFE analog channel playback mute switch.
    pub const LFE_SW: &str = "LFE Playback Switch";
    /// Side surround analog channel playback volume (Realtek 7.1 cards).
    pub const SIDE_VOL: &str = "Side Playback Volume";
    /// Side surround analog channel playback mute switch.
    pub const SIDE_SW: &str = "Side Playback Switch";
    /// PCM playback attenuation control.
    pub const PCM_VOL: &str = "PCM Playback Volume";
    /// PCM playback mute switch.
    pub const PCM_SW: &str = "PCM Playback Switch";
    /// Dedicated Speaker playback volume (non-CA0132 cards).
    pub const SPEAKER_VOL: &str = "Speaker Playback Volume";
    /// Dedicated Speaker playback mute switch (non-CA0132 cards).
    pub const SPEAKER_SW: &str = "Speaker Playback Switch";
    /// Dedicated Headphone playback volume (non-CA0132 cards).
    pub const HP_VOL: &str = "Headphone Playback Volume";
    /// Dedicated Headphone playback mute switch (non-CA0132 cards).
    pub const HP_SW: &str = "Headphone Playback Switch";

    /// Primary capture gain control.
    pub const CAPTURE_VOL: &str = "Capture Volume";
    /// Primary capture mute switch.
    pub const CAPTURE_SW: &str = "Capture Switch";
    /// "What U Hear" internal loopback capture volume.
    pub const WUH_VOL: &str = "What U Hear Capture Volume";
    /// "What U Hear" internal loopback capture switch.
    pub const WUH_SW: &str = "What U Hear Capture Switch";
    /// Loopback mixing toggle (USB / Realtek cards).
    pub const LOOPBACK_MIXING: &str = "Loopback Mixing";

    /// CA0132 output destination selector (`Speakers` vs `Headphone`).
    pub const OUTPUT_SELECT: &str = "Output Select";
    /// AE-9 ACM module output destination selector.
    pub const OUTPUT_SELECT_AE9: &str = "AE-9 Output";
    /// Automatic switch between headphones and speakers on jack insertion.
    pub const HP_AUTO_DETECT: &str = "HP/Speaker Auto Detect Playback Switch";
    /// HDA auto-mute enum (`Disabled`, `Speaker Only`, `Line Out+Speaker`, etc.).
    pub const AUTO_MUTE_MODE: &str = "Auto-Mute Mode";
    /// AE-5 headphone amplifier impedance gain selector.
    pub const HP_GAIN_AE5: &str = "AE-5: Headphone Gain";
    /// AE-7 headphone amplifier impedance gain selector.
    pub const HP_GAIN_AE7: &str = "AE-7: Headphone Gain";
    /// AE-5 DAC digital reconstruction filter selector.
    pub const SOUND_FILTER_AE5: &str = "AE-5: Sound Filter";
    /// AE-7 DAC digital reconstruction filter selector.
    pub const SOUND_FILTER_AE7: &str = "AE-7: Sound Filter";
    /// CA0132 surround layout enum (`2.0`, `2.1`, `4.0`, `4.1`, `5.1`).
    pub const SPEAKER_CFG: &str = "Surround Channel Config";
    /// Realtek multi-channel mode enum (`2ch`, `4ch`, `6ch`, `8ch`).
    pub const CHANNEL_MODE: &str = "Channel Mode";
    /// Treats front L/R speakers as full-range without bass crossover roll-off.
    pub const FULL_RANGE_FRONT: &str = "Full-Range Front Speakers";
    /// Treats rear L/R speakers as full-range without bass crossover roll-off.
    pub const FULL_RANGE_REAR: &str = "Full-Range Rear Speakers";
    /// Routes low frequencies below crossover to the LFE subwoofer channel.
    pub const BASS_REDIRECTION: &str = "Bass Redirection";
    /// Bass redirection crossover frequency (`10..=100` representing `10..=1000 Hz`).
    pub const BASS_REDIRECTION_XOVER: &str = "Bass Redirection Crossover";
    /// Additional subwoofer gain offset applied when Bass Redirection is enabled.
    pub const BASS_REDIRECTION_SUB_GAIN: &str = "Bass Redirection Sub Gain Playback Volume";
    /// Bypasses all DSP output effects and routes clean PCM directly to the DAC.
    pub const DIRECT_MODE: &str = "Direct Mode Playback Switch";

    /// Master output DSP toggle (`Enable OutFX Playback Switch`).
    pub const OUT_FX_ENABLE: &str = "Enable OutFX Playback Switch";
    /// SBX Surround effect toggle.
    pub const SURROUND_FX_SW: &str = "FX: Surround Playback Switch";
    /// SBX Surround effect intensity (`0..=100`).
    pub const SURROUND_FX_VOL: &str = "FX: Surround Playback Volume";
    /// SBX Crystalizer effect toggle.
    pub const CRYSTALIZER_SW: &str = "FX: Crystalizer Playback Switch";
    /// SBX Crystalizer effect intensity (`0..=100`).
    pub const CRYSTALIZER_VOL: &str = "FX: Crystalizer Playback Volume";
    /// SBX X-Bass effect toggle.
    pub const XBASS_SW: &str = "FX: X-Bass Playback Switch";
    /// SBX X-Bass effect intensity (`0..=100`).
    pub const XBASS_VOL: &str = "FX: X-Bass Playback Volume";
    /// SBX X-Bass crossover frequency (`1..=100` representing `10..=1000 Hz`).
    pub const XBASS_XOVER: &str = "FX: X-Bass Crossover Playback Volume";
    /// SBX Smart Volume automatic loudness normalization toggle.
    pub const SMART_VOL_SW: &str = "FX: Smart Volume Playback Switch";
    /// SBX Smart Volume compression strength (`0..=100`).
    pub const SMART_VOL_LVL: &str = "FX: Smart Volume Playback Volume";
    /// SBX Smart Volume operating mode enum (`Normal`, `Loud`, `Night`).
    pub const SMART_VOL_MODE: &str = "FX: Smart Volume Setting";
    /// SBX Dialog Plus vocal clarity enhancement toggle.
    pub const DIALOG_PLUS_SW: &str = "FX: Dialog Plus Playback Switch";
    /// SBX Dialog Plus boost intensity (`0..=100`).
    pub const DIALOG_PLUS_VOL: &str = "FX: Dialog Plus Playback Volume";

    /// Master 10-band graphic equalizer toggle.
    pub const EQ_SW: &str = "FX: Equalizer Playback Switch";
    /// Hardware EQ preset selector enum (`Flat`, `Acoustic`, ..., `Vocal`).
    pub const EQ_PRESET: &str = "FX: Equalizer Preset Switch";
    /// Equalizer global preamp attenuation/boost (`0..=48` for `-24..=+24 dB`).
    pub const EQ_PREAMP: &str = "EQ Preamp Playback Volume";
    /// Individual 10-band equalizer gain controls (`31 Hz` .. `16 kHz`).
    pub const EQ_BANDS: [&str; 10] = [
        "EQ Band0 Playback Volume",
        "EQ Band1 Playback Volume",
        "EQ Band2 Playback Volume",
        "EQ Band3 Playback Volume",
        "EQ Band4 Playback Volume",
        "EQ Band5 Playback Volume",
        "EQ Band6 Playback Volume",
        "EQ Band7 Playback Volume",
        "EQ Band8 Playback Volume",
        "EQ Band9 Playback Volume",
    ];

    /// HDA capture source enum (`Input Source` on Realtek/generic codecs).
    pub const INPUT_SOURCE: &str = "Input Source";
    /// USB/CA0132 capture source enum (`Capture Source`).
    pub const CAPTURE_SOURCE: &str = "Capture Source";
    /// CA0132 binary microphone boost switch (`+20 dB`).
    pub const MIC_BOOST: &str = "Mic Boost Capture Switch";
    /// Realtek stepped microphone boost (`0..=30 dB`).
    pub const MIC_BOOST_REALTEK: &str = "Mic Boost Volume";
    /// Realtek rear microphone jack boost (`0..=30 dB`).
    pub const REAR_MIC_BOOST_REALTEK: &str = "Rear Mic Boost Volume";
    /// Realtek front-panel microphone jack boost (`0..=30 dB`).
    pub const FRONT_MIC_BOOST_REALTEK: &str = "Front Mic Boost Volume";
    /// Master CrystalVoice input DSP toggle (`Enable InFX Capture Switch`).
    pub const IN_FX_ENABLE: &str = "Enable InFX Capture Switch";
    /// CrystalVoice ambient Noise Reduction toggle.
    pub const NR_SW: &str = "FX: Noise Reduction Capture Switch";
    /// CrystalVoice Noise Reduction attenuation strength (`0..=100`).
    pub const NR_VOL: &str = "FX: Noise Reduction Capture Volume";
    /// CrystalVoice Smart Volume automatic mic gain leveling toggle.
    pub const MIC_SVM_SW: &str = "FX: Mic SVM Capture Switch";
    /// CrystalVoice Smart Volume target aggressiveness (`0..=100`).
    pub const MIC_SVM_LVL: &str = "SVM Level Capture Volume";
    /// CrystalVoice Voice Focus beamforming toggle.
    pub const VOICE_FOCUS_SW: &str = "FX: Voice Focus Capture Switch";
    /// CrystalVoice Voice Focus acoustic capture wedge angle (`20..=180` degrees).
    pub const VOICE_FOCUS_ANGLE: &str = "Wedge Angle Capture Volume";
    /// CrystalVoice Acoustic Echo Cancellation toggle.
    pub const ECHO_CANCEL_SW: &str = "FX: Echo Cancellation Capture Switch";
    /// CrystalVoice hardware VoiceFX morphing preset enum.
    pub const VOICEFX_PRESET: &str = "VoiceFX Capture Switch";

    /// AE-5 / AE-5 Plus integrated RGB LED strip color byte-packed control.
    pub const LED_STRIP: &str = "AE-5 LED Strip";
    /// AE-5 / AE-5 Plus external addressable LED strip diode count (`1..=100`).
    pub const LED_STRIP_COUNT: &str = "AE-5 LED Strip Count";

    /// Per-speaker calibration trim volumes in dB (`FL, FR, C, LFE, RL, RR`).
    pub const SPK_CAL_VOLS: [&str; 6] = [
        "Speaker Cal Front L Playback Volume",
        "Speaker Cal Front R Playback Volume",
        "Speaker Cal Center Playback Volume",
        "Speaker Cal LFE Playback Volume",
        "Speaker Cal Rear L Playback Volume",
        "Speaker Cal Rear R Playback Volume",
    ];
    /// Per-speaker acoustic propagation delay compensation in milliseconds.
    pub const SPK_CAL_DELAYS: [&str; 6] = [
        "Speaker Cal Front L Delay Playback Volume",
        "Speaker Cal Front R Delay Playback Volume",
        "Speaker Cal Center Delay Playback Volume",
        "Speaker Cal LFE Delay Playback Volume",
        "Speaker Cal Rear L Delay Playback Volume",
        "Speaker Cal Rear R Delay Playback Volume",
    ];
}

/// Complete snapshot of SBX Acoustic Engine and 10-band EQ settings stored as a named profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SbxProfile {
    /// Human-readable preset identifier (unique key in `profiles.json`).
    pub name: String,
    /// Master OutFX DSP processing switch (`Enable OutFX Playback Switch`).
    pub out_fx_enabled: bool,
    /// SBX Surround virtual spatialization enabled state.
    pub surround_on: bool,
    /// SBX Surround amount (`0..=100`).
    pub surround_level: i64,
    /// SBX Crystalizer dynamic range restoration enabled state.
    pub crystalizer_on: bool,
    /// SBX Crystalizer amount (`0..=100`).
    pub crystalizer_level: i64,
    /// SBX X-Bass low-frequency enhancement enabled state.
    pub xbass_on: bool,
    /// SBX X-Bass boost intensity (`0..=100`).
    pub xbass_level: i64,
    /// Step `1..=100` (represents `10 Hz .. 1000 Hz` in `10 Hz` increments).
    pub xbass_xover_step: i64,
    /// SBX Smart Volume loudness leveling enabled state.
    pub smart_vol_on: bool,
    /// SBX Smart Volume level (`0..=100`).
    pub smart_vol_level: i64,
    /// Smart Volume mode index (`0 = Normal`, `1 = Loud`, `2 = Night`).
    pub smart_vol_mode: usize,
    /// SBX Dialog Plus vocal clarity enabled state.
    pub dialog_plus_on: bool,
    /// SBX Dialog Plus boost amount (`0..=100`).
    pub dialog_plus_level: i64,
    /// Hardware 10-band graphic equalizer enabled state.
    pub eq_on: bool,
    /// `-24..=24` dB (stored in ALSA as `0..=48`).
    pub eq_preamp_db: i64,
    /// `-24..=24` dB for `31Hz..16kHz` (stored in ALSA as `0..=48`).
    pub eq_bands_db: [i64; 10],
}

impl Default for SbxProfile {
    fn default() -> Self {
        Self {
            name: "Default".to_string(),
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
            eq_on: false,
            eq_preamp_db: 0,
            eq_bands_db: [0; 10],
        }
    }
}

/// Underlying ALSA kernel driver architecture powering a detected card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DriverFamily {
    /// Creative Sound Core3D HDA DSP codec (`snd_hda_codec_ca0132`).
    #[default]
    Ca0132,
    /// Standard Realtek HDA codec (`snd_hda_codec_realtek`, e.g. Audigy Fx V2).
    RealtekHda,
    /// USB Audio Class 2.0 device (`snd_usb_audio`, e.g. Audigy Fx Pro).
    UsbAudio,
}

/// Supported Creative Sound Blaster card variants (hardware or demo simulation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CardModel {
    /// Sound Blaster AE-7 (`0x1102:0x0010` / CA0132).
    #[default]
    Ae7,
    /// Sound BlasterX AE-5 / AE-5 Plus (`0x1102:0x0011`..`0x0012`).
    Ae5,
    /// Sound Blaster AE-9 (`0x1102:0x0013` / CA0132 + ACM).
    Ae9,
    /// Sound Blaster Z / Z SE (`0x1102:0x0007`.. / CA0132).
    Sbz,
    /// Sound Blaster Audigy Fx V2 (Realtek ALC1220 HDA).
    AudigyFxV2,
    /// Sound Blaster Audigy Fx Pro (USB-Audio UAC2).
    AudigyFxPro,
    /// Fallback generic CA0132 Core3D HDA card when exact PCI/codec ID is unrecognized.
    GenericCa0132,
}

impl CardModel {
    /// Returns the [`DriverFamily`] responsible for driving this [`CardModel`].
    pub fn driver_family(self) -> DriverFamily {
        match self {
            Self::AudigyFxV2 => DriverFamily::RealtekHda,
            Self::AudigyFxPro => DriverFamily::UsbAudio,
            _ => DriverFamily::Ca0132,
        }
    }

    /// Returns the human-friendly marketing title shown in the window header and status bar.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ae7 => "Sound Blaster AE-7",
            Self::Ae5 => "Sound BlasterX AE-5 / AE-5 Plus",
            Self::Ae9 => "Sound Blaster AE-9",
            Self::Sbz => "Sound Blaster Z / Z SE",
            Self::AudigyFxV2 => "Sound Blaster Audigy Fx V2",
            Self::AudigyFxPro => "Sound Blaster Audigy Fx Pro",
            Self::GenericCa0132 => "Creative Sound Core3D (CA0132)",
        }
    }

    /// Parses a CLI `--demo-model` identifier (case-insensitive) into a [`CardModel`].
    pub fn from_cli_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ae7" | "ae-7" => Some(Self::Ae7),
            "ae5" | "ae-5" | "ae5plus" | "ae5-plus" | "ae-5-plus" => Some(Self::Ae5),
            "ae9" | "ae-9" | "ae9pe" | "ae-9-pe" => Some(Self::Ae9),
            "sbz" | "z" | "z-se" | "zse" => Some(Self::Sbz),
            "audigy-fx-v2" | "fxv2" | "fx-v2" | "audigyfxv2" | "audigy-fx" | "fx" => {
                Some(Self::AudigyFxV2)
            }
            "audigy-fx-pro" | "fxpro" | "fx-pro" | "audigyfxpro" => Some(Self::AudigyFxPro),
            "generic" | "ca0132" => Some(Self::GenericCa0132),
            _ => None,
        }
    }
}

/// Hardware-driven UI capability flags probed from the active ALSA kcontrols (or card model in demo mode).
/// Unsupported DSP sections are masked out rather than left as no-op sliders (e.g. on Realtek/USB cards).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelCapabilities {
    /// OutFX / SBX Acoustic Engine (`Surround`, `Crystalizer`, `X-Bass`, `Smart Volume`, `Dialog Plus`).
    pub has_sbx_dsp: bool,
    /// Master hardware equalizer section (true if either `has_eq_bands` or `has_eq_preset` holds).
    pub has_hardware_eq: bool,
    /// Individual 10-band EQ sliders (`EQ Band0..9 Playback Volume`).
    pub has_eq_bands: bool,
    /// Hardware EQ preset enum (`FX: Equalizer Preset Switch`).
    pub has_eq_preset: bool,
    /// CrystalVoice input DSP section (Noise Reduction, Smart Volume, Voice Focus, VoiceFX).
    pub has_crystalvoice: bool,
    /// Analog / loopback capture mixer controls (`Capture Volume`, input source, mic boost).
    pub has_capture: bool,
    /// Software output switching (`Speakers` vs `Headphones`) via `Output Select` or `AE-9 Output`.
    pub has_output_select: bool,
    /// Hardware jack insertion auto-detection (`HP/Speaker Auto Detect Playback Switch` or `Auto-Mute Mode`).
    pub has_hp_auto_detect: bool,
    /// Speaker surround layout selector (`2.0`/`5.1` or `2ch`/`4ch`/`6ch`/`8ch`).
    pub has_speaker_cfg: bool,
    /// Subwoofer crossover / full-range speaker bass redirection controls.
    pub has_bass_redirection: bool,
    /// Separate `EQ Preamp Playback Volume` kcontrol.
    pub has_eq_preamp: bool,
    /// Pure/Direct hardware bypass (`Direct Mode Playback Switch`).
    pub has_direct_mode: bool,
    /// Adjustable Noise Reduction attenuation slider (`FX: Noise Reduction Capture Volume`).
    pub has_nr_level: bool,
    /// Subwoofer redirection gain trim (`Bass Redirection Sub Gain Playback Volume`).
    pub has_sub_gain: bool,
    /// 6-channel speaker distance delay and per-speaker dB trim controls.
    pub has_spk_calibration: bool,
    /// CrystalVoice Acoustic Echo Cancellation toggle.
    pub has_echo_cancel: bool,
    /// Three-stage headphone amplifier impedance gain selector (AE-5/AE-7/AE-9).
    pub has_hp_gain: bool,
    /// DAC digital reconstruction filter selector (AE-5/AE-7/AE-9).
    pub has_sound_filter: bool,
    /// Addressable RGB LED strip color and diode-count controls (AE-5 / AE-5 Plus).
    pub has_led_strip: bool,
    /// Front-panel microphone input boost / routing option.
    pub has_front_mic: bool,
    /// Dedicated Side channel playback fader (7.1 Realtek cards).
    pub has_side_channel: bool,
}

impl Default for KernelCapabilities {
    fn default() -> Self {
        Self::for_model(CardModel::Ae7)
    }
}

impl KernelCapabilities {
    /// Returns the baseline [`KernelCapabilities`] matrix expected for `model` in demo mode.
    pub fn for_model(model: CardModel) -> Self {
        match model {
            CardModel::Ae7 => Self {
                has_sbx_dsp: true,
                has_hardware_eq: true,
                has_eq_bands: true,
                has_eq_preset: true,
                has_crystalvoice: true,
                has_capture: true,
                has_output_select: true,
                has_hp_auto_detect: true,
                has_speaker_cfg: true,
                has_bass_redirection: true,
                has_eq_preamp: true,
                has_direct_mode: true,
                has_nr_level: true,
                has_sub_gain: true,
                has_spk_calibration: true,
                has_echo_cancel: false,
                has_hp_gain: true,
                has_sound_filter: true,
                has_led_strip: false,
                has_front_mic: false,
                has_side_channel: false,
            },
            CardModel::Ae5 => Self {
                has_sbx_dsp: true,
                has_hardware_eq: true,
                has_eq_bands: true,
                has_eq_preset: true,
                has_crystalvoice: true,
                has_capture: true,
                has_output_select: true,
                has_hp_auto_detect: true,
                has_speaker_cfg: true,
                has_bass_redirection: true,
                has_eq_preamp: true,
                has_direct_mode: true,
                has_nr_level: true,
                has_sub_gain: true,
                has_spk_calibration: true,
                has_echo_cancel: false,
                has_hp_gain: true,
                has_sound_filter: true,
                has_led_strip: true,
                has_front_mic: true,
                has_side_channel: false,
            },
            CardModel::Ae9 => Self {
                has_sbx_dsp: true,
                has_hardware_eq: true,
                has_eq_bands: true,
                has_eq_preset: true,
                has_crystalvoice: false,
                has_capture: false,
                has_output_select: true,
                has_hp_auto_detect: false,
                has_speaker_cfg: true,
                has_bass_redirection: true,
                has_eq_preamp: true,
                has_direct_mode: true,
                has_nr_level: false,
                has_sub_gain: true,
                has_spk_calibration: true,
                has_echo_cancel: false,
                has_hp_gain: true,
                has_sound_filter: true,
                has_led_strip: false,
                has_front_mic: false,
                has_side_channel: false,
            },
            CardModel::Sbz | CardModel::GenericCa0132 => Self {
                has_sbx_dsp: true,
                has_hardware_eq: true,
                has_eq_bands: true,
                has_eq_preset: true,
                has_crystalvoice: true,
                has_capture: true,
                has_output_select: true,
                has_hp_auto_detect: true,
                has_speaker_cfg: true,
                has_bass_redirection: true,
                has_eq_preamp: true,
                has_direct_mode: true,
                has_nr_level: true,
                has_sub_gain: true,
                has_spk_calibration: true,
                has_echo_cancel: false,
                has_hp_gain: false,
                has_sound_filter: false,
                has_led_strip: false,
                has_front_mic: true,
                has_side_channel: false,
            },
            CardModel::AudigyFxV2 => Self {
                has_sbx_dsp: false,
                has_hardware_eq: false,
                has_eq_bands: false,
                has_eq_preset: false,
                has_crystalvoice: false,
                has_capture: true,
                has_output_select: false,
                has_hp_auto_detect: true,
                has_speaker_cfg: true,
                has_bass_redirection: false,
                has_eq_preamp: false,
                has_direct_mode: false,
                has_nr_level: false,
                has_sub_gain: false,
                has_spk_calibration: false,
                has_echo_cancel: false,
                has_hp_gain: false,
                has_sound_filter: false,
                has_led_strip: false,
                has_front_mic: true,
                has_side_channel: true,
            },
            CardModel::AudigyFxPro => Self {
                has_sbx_dsp: false,
                has_hardware_eq: false,
                has_eq_bands: false,
                has_eq_preset: false,
                has_crystalvoice: false,
                has_capture: true,
                has_output_select: false,
                has_hp_auto_detect: false,
                has_speaker_cfg: false,
                has_bass_redirection: false,
                has_eq_preamp: false,
                has_direct_mode: false,
                has_nr_level: false,
                has_sub_gain: false,
                has_spk_calibration: false,
                has_echo_cancel: false,
                has_hp_gain: false,
                has_sound_filter: false,
                has_led_strip: false,
                has_front_mic: true,
                has_side_channel: true,
            },
        }
    }
}

/// Live state snapshot of the detected or simulated sound card synchronized with ALSA kcontrols.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ae7State {
    /// Identified hardware card model.
    pub card_model: CardModel,
    /// Kernel driver family (`Ca0132`, `RealtekHda`, or `UsbAudio`).
    pub driver_family: DriverFamily,
    /// Card title formatted for window headers and diagnostics.
    pub model_title: String,
    /// Human-readable backend description (for example `hw:1` label or Simulator).
    pub backend_label: String,
    /// `true` when running against [`crate::alsa_backend::SimulatedBackend`].
    pub is_demo: bool,
    /// Resolved ALSA card index (`None` in demo mode).
    pub card_index: Option<i32>,
    /// Probed or model-derived hardware feature gates.
    pub caps: KernelCapabilities,
    /// Localized/raw ALSA enum options for `Surround Channel Config` / `Channel Mode`.
    pub speaker_cfg_options: Vec<String>,
    /// Available recording input source enum labels (`Microphone`, `Line In`, etc.).
    pub input_source_options: Vec<String>,

    // Master & Routing
    /// Master volume raw value (`0..=master_vol_max`).
    pub master_vol: i64,
    /// Maximum raw step of [`Self::master_vol`] reported by ALSA.
    pub master_vol_max: i64,
    /// `true` when Master playback is unmuted.
    pub master_unmuted: bool,
    /// Active output destination index (`0 = Speakers`, `1 = Headphone`).
    pub output_target: usize, // 0 = Speakers, 1 = Headphone
    /// Whether headphone jack sensing automatically switches outputs.
    pub hp_auto_detect: bool,
    /// Pure/Direct bypass state (disables SBX and EQ when `true`).
    pub direct_mode: bool,

    // Playback / DAC / Speakers
    /// Headphone amplifier impedance gain enum index (`Normal`, `High`, `Direct`).
    pub headphone_gain: usize,
    /// DAC reconstruction filter enum index.
    pub sound_filter: usize,
    /// Active index within [`Self::speaker_cfg_options`].
    pub speaker_cfg: usize,
    /// Treat front left/right speakers as full-range without high-pass filtering.
    pub full_range_front: bool,
    /// Treat rear surround speakers as full-range without high-pass filtering.
    pub full_range_rear: bool,
    /// Route low frequencies below crossover to the LFE subwoofer output.
    pub bass_redirection: bool,
    /// Bass redirection crossover step (`1..=100`, representing `10..=1000 Hz`).
    pub bass_redirection_xover_step: i64, // 1..=100 -> 10..1000 Hz
    /// Bass redirection subwoofer trim offset in dB (`-24..=24`).
    pub bass_redirection_sub_gain_db: i64, // -24..=24

    // SBX Acoustic Engine
    /// Master OutFX DSP processing switch (`Enable OutFX Playback Switch`).
    pub out_fx_enabled: bool,
    /// SBX Surround virtual spatialization enabled state.
    pub surround_on: bool,
    /// SBX Surround intensity (`0..=100`).
    pub surround_level: i64,
    /// SBX Crystalizer dynamic range enhancement enabled state.
    pub crystalizer_on: bool,
    /// SBX Crystalizer intensity (`0..=100`).
    pub crystalizer_level: i64,
    /// SBX X-Bass low-frequency boost enabled state.
    pub xbass_on: bool,
    /// SBX X-Bass boost intensity (`0..=100`).
    pub xbass_level: i64,
    /// X-Bass crossover step (`1..=100`, representing `10..=1000 Hz` in `10 Hz` increments).
    pub xbass_xover_step: i64,
    /// SBX Smart Volume automatic loudness leveling enabled state.
    pub smart_vol_on: bool,
    /// SBX Smart Volume compression strength (`0..=100`).
    pub smart_vol_level: i64,
    /// Smart Volume mode enum index (`0 = Normal`, `1 = Loud`, `2 = Night`).
    pub smart_vol_mode: usize,
    /// SBX Dialog Plus vocal clarity enabled state.
    pub dialog_plus_on: bool,
    /// SBX Dialog Plus vocal boost strength (`0..=100`).
    pub dialog_plus_level: i64,

    // Equalizer
    /// Hardware 10-band graphic equalizer switch (`FX: Equalizer Playback Switch`).
    pub eq_on: bool,
    /// Hardware EQ preset enum index (`0 = Flat` .. `9 = Vocal`).
    pub eq_preset: usize,
    /// Equalizer global preamp trim in dB (`-24..=24`).
    pub eq_preamp_db: i64,
    /// Equalizer band gains in dB (`-24..=24`) for `31 Hz .. 16 kHz`.
    pub eq_bands_db: [i64; 10],

    // Speaker Calibration (FL, FR, C, LFE, RL, RR)
    /// Per-speaker calibration level trim in dB for `[FL, FR, C, LFE, RL, RR]`.
    pub spk_cal_vol_db: [i64; 6],
    /// Per-speaker acoustic delay in milliseconds for `[FL, FR, C, LFE, RL, RR]`.
    pub spk_cal_delay_ms: [i64; 6],

    // Recording / CrystalVoice
    /// Active index within [`Self::input_source_options`] (`0 = Microphone`, `1 = Line In`).
    pub input_source: usize, // 0 = Microphone, 1 = Line In
    /// Primary recording capture gain raw value (`0..=capture_vol_max`).
    pub capture_vol: i64,
    /// Maximum raw value supported for [`Self::capture_vol`].
    pub capture_vol_max: i64,
    /// `true` when recording capture is unmuted.
    pub capture_unmuted: bool,
    /// Microphone boost switch/step index (binary `0..=1` on CA0132, `0..=3` on Realtek).
    pub mic_boost: usize,
    /// Master CrystalVoice input DSP switch (`Enable InFX Capture Switch`).
    pub in_fx_enabled: bool,
    /// CrystalVoice ambient Noise Reduction enabled state.
    pub nr_on: bool,
    /// CrystalVoice Noise Reduction strength (`0..=100`).
    pub nr_level: i64,
    /// CrystalVoice Mic Smart Volume leveling enabled state.
    pub mic_svm_on: bool,
    /// CrystalVoice Mic Smart Volume level (`0..=100`).
    pub mic_svm_level: i64,
    /// CrystalVoice Voice Focus beamformer enabled state.
    pub voice_focus_on: bool,
    /// Voice Focus acceptance wedge angle in degrees (`20..=180`).
    pub voice_focus_angle: i64, // 20..=180 deg
    /// CrystalVoice Acoustic Echo Cancellation enabled state.
    pub echo_cancel_on: bool,
    /// Active VoiceFX preset index into [`VOICEFX_PRESETS`].
    pub voicefx_preset: usize,

    // AE-5 / AE-5 Plus RGB LED Strip
    /// Number of addressable RGB LEDs along the external AE-5 header (`1..=100`).
    pub led_strip_count: i64,
    /// RGB strip color channels `[R, G, B]`.
    pub led_strip_rgb: [u8; 3],

    // Mixer extra channels
    /// Front L/R channel raw playback volume.
    pub front_vol: i64,
    /// Front L/R channel unmuted state.
    pub front_unmuted: bool,
    /// Maximum raw step for [`Self::front_vol`].
    pub front_vol_max: i64,
    /// Surround (rear L/R) channel raw playback volume.
    pub surround_ch_vol: i64,
    /// Surround channel unmuted state.
    pub surround_ch_unmuted: bool,
    /// Maximum raw step for [`Self::surround_ch_vol`].
    pub surround_ch_vol_max: i64,
    /// Center channel raw playback volume.
    pub center_vol: i64,
    /// Center channel unmuted state.
    pub center_unmuted: bool,
    /// Maximum raw step for [`Self::center_vol`].
    pub center_vol_max: i64,
    /// LFE / subwoofer channel raw playback volume.
    pub lfe_vol: i64,
    /// LFE channel unmuted state.
    pub lfe_unmuted: bool,
    /// Maximum raw step for [`Self::lfe_vol`].
    pub lfe_vol_max: i64,
    /// Side surround channel raw playback volume (7.1 Realtek codecs).
    pub side_vol: i64,
    /// Side surround channel unmuted state.
    pub side_unmuted: bool,
    /// Maximum raw step for [`Self::side_vol`].
    pub side_vol_max: i64,
    /// "What U Hear" loopback capture raw volume.
    pub wuh_vol: i64,
    /// "What U Hear" loopback capture unmuted state.
    pub wuh_unmuted: bool,
    /// Maximum raw step for [`Self::wuh_vol`].
    pub wuh_vol_max: i64,
}

impl Default for Ae7State {
    fn default() -> Self {
        Self::demo_for(CardModel::Ae7)
    }
}

impl Ae7State {
    /// Builds a realistic initial simulated [`Ae7State`] tailored to `model`.
    pub fn demo_for(model: CardModel) -> Self {
        let caps = KernelCapabilities::for_model(model);
        let family = model.driver_family();
        let (vol_max, cap_max, ch_max, master_init, outfx_init, hp_auto, spk_cfg, spk_opts) =
            match model {
                CardModel::Ae9 => (
                    99,
                    99,
                    99,
                    65,
                    false,
                    false,
                    0,
                    SPEAKER_CONFIGS.iter().map(|s| (*s).to_string()).collect(),
                ),
                CardModel::AudigyFxV2 => (
                    87,
                    63,
                    87,
                    75,
                    false,
                    true,
                    3,
                    vec![
                        "2ch".to_string(),
                        "4ch".to_string(),
                        "6ch".to_string(),
                        "8ch".to_string(),
                    ],
                ),
                CardModel::AudigyFxPro => (100, 100, 100, 80, false, false, 0, Vec::new()),
                _ => (
                    99,
                    99,
                    99,
                    90,
                    true,
                    false,
                    0,
                    SPEAKER_CONFIGS.iter().map(|s| (*s).to_string()).collect(),
                ),
            };
        let input_opts = match family {
            DriverFamily::RealtekHda => vec![
                "Rear Mic".to_string(),
                "Line".to_string(),
                "Front Mic".to_string(),
            ],
            DriverFamily::UsbAudio => vec!["Microphone".to_string(), "Line In".to_string()],
            DriverFamily::Ca0132 => Vec::new(),
        };
        Self {
            card_model: model,
            driver_family: family,
            model_title: model.display_name().to_string(),
            backend_label: format!("{} Simulator (Demo Mode)", model.display_name()),
            is_demo: true,
            card_index: None,
            caps,
            speaker_cfg_options: spk_opts,
            input_source_options: input_opts,

            master_vol: master_init,
            master_vol_max: vol_max,
            master_unmuted: true,
            output_target: 1,
            hp_auto_detect: hp_auto,
            direct_mode: false,

            headphone_gain: 1,
            sound_filter: 1,
            speaker_cfg: spk_cfg,
            full_range_front: true,
            full_range_rear: true,
            bass_redirection: false,
            bass_redirection_xover_step: 8,
            bass_redirection_sub_gain_db: 0,

            out_fx_enabled: outfx_init,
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

            eq_on: false,
            eq_preset: 0,
            eq_preamp_db: 0,
            eq_bands_db: [0; 10],

            spk_cal_vol_db: [0; 6],
            spk_cal_delay_ms: [0, 0, 0, 0, 0, 0],

            input_source: 0,
            capture_vol: 80.min(cap_max),
            capture_vol_max: cap_max,
            capture_unmuted: true,
            mic_boost: 2,
            in_fx_enabled: false,
            nr_on: true,
            nr_level: 50,
            mic_svm_on: false,
            mic_svm_level: 74,
            voice_focus_on: false,
            voice_focus_angle: 30,
            echo_cancel_on: false,
            voicefx_preset: 0,

            led_strip_count: 10,
            led_strip_rgb: [227, 34, 43],

            front_vol: master_init,
            front_unmuted: true,
            front_vol_max: ch_max,
            surround_ch_vol: master_init,
            surround_ch_unmuted: true,
            surround_ch_vol_max: ch_max,
            center_vol: master_init,
            center_unmuted: true,
            center_vol_max: ch_max,
            lfe_vol: master_init,
            lfe_unmuted: true,
            lfe_vol_max: ch_max,
            side_vol: master_init,
            side_unmuted: true,
            side_vol_max: ch_max,
            wuh_vol: 0,
            wuh_unmuted: false,
            wuh_vol_max: ch_max,
        }
    }
}

impl Ae7State {
    /// Captures the current SBX Acoustic Engine and EQ settings as a saveable [`SbxProfile`].
    pub fn to_profile(&self, name: &str) -> SbxProfile {
        SbxProfile {
            name: name.to_string(),
            out_fx_enabled: self.out_fx_enabled,
            surround_on: self.surround_on,
            surround_level: self.surround_level,
            crystalizer_on: self.crystalizer_on,
            crystalizer_level: self.crystalizer_level,
            xbass_on: self.xbass_on,
            xbass_level: self.xbass_level,
            xbass_xover_step: self.xbass_xover_step,
            smart_vol_on: self.smart_vol_on,
            smart_vol_level: self.smart_vol_level,
            smart_vol_mode: self.smart_vol_mode,
            dialog_plus_on: self.dialog_plus_on,
            dialog_plus_level: self.dialog_plus_level,
            eq_on: self.eq_on,
            eq_preamp_db: self.eq_preamp_db,
            eq_bands_db: self.eq_bands_db,
        }
    }
}

/// Converts kernel CA0132 unsigned EQ step (`0..=48`) into signed dB (`-24..=+24`).
pub fn alsa_eq_raw_to_db(raw: i64) -> i64 {
    (raw - 24).clamp(-24, 24)
}

/// Converts signed UI decibels (`-24..=+24`) into kernel unsigned `0..=48` steps.
pub fn db_to_alsa_eq_raw(db: i64) -> i64 {
    (db + 24).clamp(0, 48)
}

/// Computes rounded percentage `0..=100` across varying ALSA driver slider ranges.
pub fn master_percent(vol: i64, max: i64) -> i64 {
    if max <= 0 {
        return 0;
    }
    ((vol * 100) + (max / 2)) / max
}
