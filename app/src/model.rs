use serde::{Deserialize, Serialize};

pub const EQ_BAND_LABELS: [&str; 10] = [
    "31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz",
    "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
];

pub const SPEAKER_CONFIGS: [&str; 5] = ["2.0", "2.1", "4.0", "4.1", "5.1"];

pub const MIC_BOOST_STEPS: [&str; 4] = ["0 dB", "10 dB", "20 dB", "30 dB"];

pub const VOICEFX_PRESETS: [&str; 14] = [
    "Neutral", "Female2Male", "Male2Female", "ScrappyKid", "Elderly",
    "Orc", "Elf", "Dwarf", "AlienBrute", "Robot",
    "Marine", "Emo", "DeepVoice", "Munchkin",
];

/// Exact ALSA kcontrol names exposed by `sound/hda/codecs/ca0132.c`
/// (plus extensions from `0001-ca0132-ae7-sbc-controls.patch`).
pub mod ctl_names {
    pub const MASTER_VOL: &str = "Master Playback Volume";
    pub const MASTER_SW: &str = "Master Playback Switch";
    pub const FRONT_VOL: &str = "Front Playback Volume";
    pub const FRONT_SW: &str = "Front Playback Switch";
    pub const SURROUND_VOL: &str = "Surround Playback Volume";
    pub const SURROUND_SW: &str = "Surround Playback Switch";
    pub const CENTER_VOL: &str = "Center Playback Volume";
    pub const CENTER_SW: &str = "Center Playback Switch";
    pub const LFE_VOL: &str = "LFE Playback Volume";
    pub const LFE_SW: &str = "LFE Playback Switch";

    pub const CAPTURE_VOL: &str = "Capture Volume";
    pub const CAPTURE_SW: &str = "Capture Switch";
    pub const WUH_VOL: &str = "What U Hear Capture Volume";
    pub const WUH_SW: &str = "What U Hear Capture Switch";

    pub const OUTPUT_SELECT: &str = "Output Select";
    pub const HP_AUTO_DETECT: &str = "HP/Speaker Auto Detect Playback Switch";
    pub const HP_GAIN_AE5: &str = "AE-5: Headphone Gain";
    pub const HP_GAIN_AE7: &str = "AE-7: Headphone Gain";
    pub const SOUND_FILTER_AE5: &str = "AE-5: Sound Filter";
    pub const SOUND_FILTER_AE7: &str = "AE-7: Sound Filter";
    pub const SPEAKER_CFG: &str = "Surround Channel Config";
    pub const FULL_RANGE_FRONT: &str = "Full-Range Front Speakers";
    pub const FULL_RANGE_REAR: &str = "Full-Range Rear Speakers";
    pub const BASS_REDIRECTION: &str = "Bass Redirection";
    pub const BASS_REDIRECTION_XOVER: &str = "Bass Redirection Crossover";
    pub const BASS_REDIRECTION_SUB_GAIN: &str = "Bass Redirection Sub Gain Playback Volume";
    pub const DIRECT_MODE: &str = "Direct Mode Playback Switch";

    pub const OUT_FX_ENABLE: &str = "Enable OutFX Playback Switch";
    pub const SURROUND_FX_SW: &str = "FX: Surround Playback Switch";
    pub const SURROUND_FX_VOL: &str = "FX: Surround Playback Volume";
    pub const CRYSTALIZER_SW: &str = "FX: Crystalizer Playback Switch";
    pub const CRYSTALIZER_VOL: &str = "FX: Crystalizer Playback Volume";
    pub const XBASS_SW: &str = "FX: X-Bass Playback Switch";
    pub const XBASS_VOL: &str = "FX: X-Bass Playback Volume";
    pub const XBASS_XOVER: &str = "FX: X-Bass Crossover Playback Volume";
    pub const SMART_VOL_SW: &str = "FX: Smart Volume Playback Switch";
    pub const SMART_VOL_LVL: &str = "FX: Smart Volume Playback Volume";
    pub const SMART_VOL_MODE: &str = "FX: Smart Volume Setting";
    pub const DIALOG_PLUS_SW: &str = "FX: Dialog Plus Playback Switch";
    pub const DIALOG_PLUS_VOL: &str = "FX: Dialog Plus Playback Volume";

    pub const EQ_SW: &str = "FX: Equalizer Playback Switch";
    pub const EQ_PRESET: &str = "FX: Equalizer Preset Switch";
    pub const EQ_PREAMP: &str = "EQ Preamp Playback Volume";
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

    pub const INPUT_SOURCE: &str = "Input Source";
    pub const MIC_BOOST: &str = "Mic Boost Capture Switch";
    pub const IN_FX_ENABLE: &str = "Enable InFX Capture Switch";
    pub const NR_SW: &str = "FX: Noise Reduction Capture Switch";
    pub const NR_VOL: &str = "FX: Noise Reduction Capture Volume";
    pub const MIC_SVM_SW: &str = "FX: Mic SVM Capture Switch";
    pub const MIC_SVM_LVL: &str = "SVM Level Capture Volume";
    pub const VOICE_FOCUS_SW: &str = "FX: Voice Focus Capture Switch";
    pub const VOICE_FOCUS_ANGLE: &str = "Wedge Angle Capture Volume";
    pub const ECHO_CANCEL_SW: &str = "FX: Echo Cancellation Capture Switch";
    pub const VOICEFX_PRESET: &str = "VoiceFX Capture Switch";

    pub const LED_STRIP: &str = "AE-5 LED Strip";
    pub const LED_STRIP_COUNT: &str = "AE-5 LED Strip Count";

    pub const SPK_CAL_VOLS: [&str; 6] = [
        "Speaker Cal Front L Playback Volume",
        "Speaker Cal Front R Playback Volume",
        "Speaker Cal Center Playback Volume",
        "Speaker Cal LFE Playback Volume",
        "Speaker Cal Rear L Playback Volume",
        "Speaker Cal Rear R Playback Volume",
    ];
    pub const SPK_CAL_DELAYS: [&str; 6] = [
        "Speaker Cal Front L Delay Playback Volume",
        "Speaker Cal Front R Delay Playback Volume",
        "Speaker Cal Center Delay Playback Volume",
        "Speaker Cal LFE Delay Playback Volume",
        "Speaker Cal Rear L Delay Playback Volume",
        "Speaker Cal Rear R Delay Playback Volume",
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SbxProfile {
    pub name: String,
    pub out_fx_enabled: bool,
    pub surround_on: bool,
    pub surround_level: i64,
    pub crystalizer_on: bool,
    pub crystalizer_level: i64,
    pub xbass_on: bool,
    pub xbass_level: i64,
    /// Step 1..=100 (represents 10 Hz .. 1000 Hz in 10 Hz increments).
    pub xbass_xover_step: i64,
    pub smart_vol_on: bool,
    pub smart_vol_level: i64,
    pub smart_vol_mode: usize,
    pub dialog_plus_on: bool,
    pub dialog_plus_level: i64,
    pub eq_on: bool,
    /// -24..=24 dB (stored in ALSA as 0..=48).
    pub eq_preamp_db: i64,
    /// -24..=24 dB for 31Hz..16kHz (stored in ALSA as 0..=48).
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CardModel {
    #[default]
    Ae7,
    Ae5,
    Sbz,
    GenericCa0132,
}

impl CardModel {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ae7 => "Sound Blaster AE-7",
            Self::Ae5 => "Sound BlasterX AE-5 / AE-5 Plus",
            Self::Sbz => "Sound Blaster Z / Z SE",
            Self::GenericCa0132 => "Creative Sound Core3D (CA0132)",
        }
    }

    pub fn from_cli_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ae7" | "ae-7" => Some(Self::Ae7),
            "ae5" | "ae-5" | "ae5plus" | "ae5-plus" | "ae-5-plus" => Some(Self::Ae5),
            "sbz" | "z" | "z-se" | "zse" => Some(Self::Sbz),
            "generic" | "ca0132" => Some(Self::GenericCa0132),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelCapabilities {
    pub has_eq_preamp: bool,
    pub has_direct_mode: bool,
    pub has_nr_level: bool,
    pub has_sub_gain: bool,
    pub has_spk_calibration: bool,
    pub has_echo_cancel: bool,
    pub has_hp_gain: bool,
    pub has_sound_filter: bool,
    pub has_led_strip: bool,
    pub has_front_mic: bool,
}

impl Default for KernelCapabilities {
    fn default() -> Self {
        Self::for_model(CardModel::Ae7)
    }
}

impl KernelCapabilities {
    pub fn for_model(model: CardModel) -> Self {
        match model {
            CardModel::Ae7 => Self {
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
            },
            CardModel::Ae5 => Self {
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
            },
            CardModel::Sbz | CardModel::GenericCa0132 => Self {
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
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ae7State {
    pub card_model: CardModel,
    pub model_title: String,
    pub backend_label: String,
    pub is_demo: bool,
    pub card_index: Option<i32>,
    pub caps: KernelCapabilities,

    // Master & Routing
    pub master_vol: i64,
    pub master_vol_max: i64,
    pub master_unmuted: bool,
    pub output_target: usize, // 0 = Speakers, 1 = Headphone
    pub hp_auto_detect: bool,
    pub direct_mode: bool,

    // Playback / DAC / Speakers
    pub headphone_gain: usize,
    pub sound_filter: usize,
    pub speaker_cfg: usize,
    pub full_range_front: bool,
    pub full_range_rear: bool,
    pub bass_redirection: bool,
    pub bass_redirection_xover_step: i64, // 1..=100 -> 10..1000 Hz
    pub bass_redirection_sub_gain_db: i64, // -24..=24

    // SBX Acoustic Engine
    pub out_fx_enabled: bool,
    pub surround_on: bool,
    pub surround_level: i64,
    pub crystalizer_on: bool,
    pub crystalizer_level: i64,
    pub xbass_on: bool,
    pub xbass_level: i64,
    pub xbass_xover_step: i64,
    pub smart_vol_on: bool,
    pub smart_vol_level: i64,
    pub smart_vol_mode: usize,
    pub dialog_plus_on: bool,
    pub dialog_plus_level: i64,

    // Equalizer
    pub eq_on: bool,
    pub eq_preset: usize,
    pub eq_preamp_db: i64,
    pub eq_bands_db: [i64; 10],

    // Speaker Calibration (FL, FR, C, LFE, RL, RR)
    pub spk_cal_vol_db: [i64; 6],
    pub spk_cal_delay_ms: [i64; 6],

    // Recording / CrystalVoice
    pub input_source: usize, // 0 = Microphone, 1 = Line In
    pub capture_vol: i64,
    pub capture_vol_max: i64,
    pub capture_unmuted: bool,
    pub mic_boost: usize,
    pub in_fx_enabled: bool,
    pub nr_on: bool,
    pub nr_level: i64,
    pub mic_svm_on: bool,
    pub mic_svm_level: i64,
    pub voice_focus_on: bool,
    pub voice_focus_angle: i64, // 20..=180 deg
    pub echo_cancel_on: bool,
    pub voicefx_preset: usize,

    // AE-5 / AE-5 Plus RGB LED Strip
    pub led_strip_count: i64,
    pub led_strip_rgb: [u8; 3],

    // Mixer extra channels
    pub front_vol: i64,
    pub front_unmuted: bool,
    pub surround_ch_vol: i64,
    pub surround_ch_unmuted: bool,
    pub center_vol: i64,
    pub center_unmuted: bool,
    pub lfe_vol: i64,
    pub lfe_unmuted: bool,
    pub wuh_vol: i64,
    pub wuh_unmuted: bool,
}

impl Default for Ae7State {
    fn default() -> Self {
        Self::demo_for(CardModel::Ae7)
    }
}

impl Ae7State {
    pub fn demo_for(model: CardModel) -> Self {
        Self {
            card_model: model,
            model_title: model.display_name().to_string(),
            backend_label: format!("{} Simulator (Demo Mode)", model.display_name()),
            is_demo: true,
            card_index: None,
            caps: KernelCapabilities::for_model(model),

            master_vol: 90,
            master_vol_max: 99,
            master_unmuted: true,
            output_target: 1,
            hp_auto_detect: false,
            direct_mode: false,

            headphone_gain: 1,
            sound_filter: 1,
            speaker_cfg: 0,
            full_range_front: true,
            full_range_rear: true,
            bass_redirection: false,
            bass_redirection_xover_step: 8,
            bass_redirection_sub_gain_db: 0,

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
            eq_preset: 0,
            eq_preamp_db: 0,
            eq_bands_db: [0; 10],

            spk_cal_vol_db: [0; 6],
            spk_cal_delay_ms: [0, 0, 0, 0, 0, 0],

            input_source: 0,
            capture_vol: 80,
            capture_vol_max: 99,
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

            front_vol: 90,
            front_unmuted: true,
            surround_ch_vol: 90,
            surround_ch_unmuted: true,
            center_vol: 90,
            center_unmuted: true,
            lfe_vol: 90,
            lfe_unmuted: true,
            wuh_vol: 0,
            wuh_unmuted: false,
        }
    }
}

impl Ae7State {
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

pub fn alsa_eq_raw_to_db(raw: i64) -> i64 {
    (raw - 24).clamp(-24, 24)
}

pub fn db_to_alsa_eq_raw(db: i64) -> i64 {
    (db + 24).clamp(0, 48)
}

pub fn master_percent(vol: i64, max: i64) -> i64 {
    if max <= 0 {
        return 0;
    }
    ((vol * 100) + (max / 2)) / max
}
