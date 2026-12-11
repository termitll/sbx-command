// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Hardware ALSA (`HCtl` / `Mixer`) and demo simulation audio backends.
//!
//! Translates frontend `ControlOp` commands into ALSA control element writes,
//! probes hardware card models across CA0132, Realtek HDA, and USB-Audio UAC2
//! families, enforces capability/AE-9 safety guards, and maintains DSP sync
//! invariants (such as activating `Enable OutFX` + `FX: Equalizer Playback Switch`
//! whenever the user adjusts EQ sliders).

use std::ffi::CString;

use alsa::card::Iter as CardIter;
use alsa::ctl::{Ctl, ElemId, ElemIface, ElemType, ElemValue};
use alsa::hctl::HCtl;
use alsa::mixer::{Mixer, SelemId};
use serde::{Deserialize, Serialize};

use crate::model::{
    Ae7State, CardModel, DriverFamily, KernelCapabilities, SPEAKER_CONFIGS, SbxProfile,
    alsa_eq_raw_to_db, ctl_names, db_to_alsa_eq_raw,
};
use crate::profiles::eq_preset_bands_db;

/// Snapshot metadata for a single low-level ALSA control element (`hctl` entry).
#[derive(Debug, Clone, Serialize)]
pub struct RawControlInfo {
    /// Exact ALSA control name (e.g. `"Master Playback Volume"`).
    pub name: String,
    /// ALSA element type and channel count (e.g. `"Integer x2"`).
    pub kind: String,
    /// Human-readable formatted current values (up to 8 channels).
    pub summary: String,
}

/// Atomic audio control mutation serialized between frontends and [`AudioBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlOp {
    /// Sets master playback raw volume (`0..=master_vol_max`).
    MasterVol(i64),
    /// Sets master playback switch (`true` = unmuted, `false` = muted).
    MasterMute(bool),
    /// Switches output target (`0 = Speakers`, `1 = Headphone`) and disables auto-detect.
    OutputTarget(usize),
    /// Toggles automatic headphone/speaker jack detection.
    HpAutoDetect(bool),
    /// Enables or disables pure/direct DAC bypass mode.
    DirectMode(bool),

    /// Selects headphone amplifier impedance gain tier (`0..=2`).
    HeadphoneGain(usize),
    /// Selects DAC digital reconstruction filter (`0..=2`).
    SoundFilter(usize),
    /// Sets AE-5 / AE-5 Plus RGB strip color channels `(r, g, b)`.
    LedStripColor(u8, u8, u8),
    /// Sets addressable RGB LED count (`1..=100`) on AE-5 / AE-5 Plus.
    LedStripCount(i64),
    /// Selects speaker surround layout index (`2.0..=5.1` or Realtek `2ch..=8ch`).
    SpeakerCfg(usize),
    /// Sets whether front L/R speakers are full-range.
    FullRangeFront(bool),
    /// Sets whether rear L/R speakers are full-range.
    FullRangeRear(bool),
    /// Toggles low-frequency bass redirection to LFE.
    BassRedirection(bool),
    /// Sets bass redirection crossover frequency step (`1..=100` for `10..=1000 Hz`).
    BassRedirectionXover(i64),
    /// Sets bass redirection LFE gain offset in dB (`-24..=24`).
    BassRedirectionSubGainDb(i64),

    /// Enables or disables the master OutFX DSP engine (`Enable OutFX Playback Switch`).
    OutFxEnable(bool),
    /// Toggles SBX Surround virtual spatialization.
    SurroundOn(bool),
    /// Sets SBX Surround intensity (`0..=100`).
    SurroundLevel(i64),
    /// Toggles SBX Crystalizer dynamic enhancement.
    CrystalizerOn(bool),
    /// Sets SBX Crystalizer intensity (`0..=100`).
    CrystalizerLevel(i64),
    /// Toggles SBX X-Bass low-frequency enhancement.
    XBassOn(bool),
    /// Sets SBX X-Bass intensity (`0..=100`).
    XBassLevel(i64),
    /// Sets SBX X-Bass crossover frequency step (`1..=100` for `10..=1000 Hz`).
    XBassXover(i64),
    /// Toggles SBX Smart Volume loudness leveling.
    SmartVolOn(bool),
    /// Sets SBX Smart Volume compression strength (`0..=100`).
    SmartVolLevel(i64),
    /// Selects SBX Smart Volume mode (`0 = Normal`, `1 = Loud`, `2 = Night`).
    SmartVolMode(usize),
    /// Toggles SBX Dialog Plus vocal clarity enhancement.
    DialogPlusOn(bool),
    /// Sets SBX Dialog Plus vocal boost strength (`0..=100`).
    DialogPlusLevel(i64),

    /// Enables or disables the hardware 10-band graphic equalizer.
    EqOn(bool),
    /// Applies a hardware EQ preset (`0..=9`) and updates stored band gains.
    EqPreset(usize),
    /// Sets global equalizer preamp trim in dB (`-24..=24`).
    EqPreampDb(i64),
    /// Sets an individual equalizer band (`0..=9`) gain in dB (`-24..=24`).
    EqBandDb(usize, i64),
    /// Resets EQ preamp and all 10 bands to `0 dB`.
    EqResetFlat,

    /// Sets per-speaker calibration gain trim in dB (`channel 0..=5`, `-24..=24 dB`).
    SpkCalVolDb(usize, i64),
    /// Sets per-speaker acoustic delay compensation in milliseconds (`channel 0..=5`).
    SpkCalDelayMs(usize, i64),

    /// Selects active analog/USB recording input source index.
    InputSource(usize),
    /// Sets recording capture raw gain (`0..=capture_vol_max`).
    CaptureVol(i64),
    /// Sets recording capture unmuted (`true`) or muted (`false`).
    CaptureMute(bool),
    /// Sets microphone boost switch/step (`0..=1` on CA0132, `0..=3` on Realtek).
    MicBoost(usize),
    /// Enables or disables CrystalVoice master input DSP (`Enable InFX Capture Switch`).
    InFxEnable(bool),
    /// Toggles CrystalVoice Noise Reduction.
    NrOn(bool),
    /// Sets CrystalVoice Noise Reduction attenuation strength (`0..=100`).
    NrLevel(i64),
    /// Toggles CrystalVoice Mic Smart Volume leveling.
    MicSvmOn(bool),
    /// Sets CrystalVoice Mic Smart Volume level (`0..=100`).
    MicSvmLevel(i64),
    /// Toggles CrystalVoice Voice Focus beamforming.
    VoiceFocusOn(bool),
    /// Sets Voice Focus capture beam angle (`20..=180` degrees).
    VoiceFocusAngle(i64),
    /// Toggles CrystalVoice Acoustic Echo Cancellation.
    EchoCancelOn(bool),
    /// Selects VoiceFX hardware vocal morphing preset (`0..=13`).
    VoiceFxPreset(usize),

    /// Sets analog Front channel raw volume.
    FrontVol(i64),
    /// Sets analog Front channel unmute switch.
    FrontMute(bool),
    /// Sets analog Surround channel raw volume.
    SurroundChVol(i64),
    /// Sets analog Surround channel unmute switch.
    SurroundChMute(bool),
    /// Sets analog Center channel raw volume.
    CenterVol(i64),
    /// Sets analog Center channel unmute switch.
    CenterMute(bool),
    /// Sets analog LFE / subwoofer channel raw volume.
    LfeVol(i64),
    /// Sets analog LFE channel unmute switch.
    LfeMute(bool),
    /// Sets analog Side surround channel raw volume (7.1 Realtek codecs).
    SideVol(i64),
    /// Sets analog Side surround channel unmute switch.
    SideMute(bool),
    /// Sets "What U Hear" loopback capture raw volume.
    WuhVol(i64),
    /// Sets "What U Hear" loopback capture unmute switch.
    WuhMute(bool),
}

/// Frontend-agnostic control surface implemented by both live ALSA hardware (`AlsaHardwareBackend`)
/// and the offline card simulator (`SimulatedBackend`).
pub trait AudioBackend: Send {
    /// Returns an immutable reference to the synchronized card state snapshot.
    fn state(&self) -> &Ae7State;
    /// Re-reads all hardware ALSA controls (no-op in [`SimulatedBackend`]) into memory.
    fn refresh(&mut self) -> Result<(), String>;
    /// Validates and applies a single [`ControlOp`] to the hardware/simulator state.
    fn apply(&mut self, op: ControlOp) -> Result<(), String>;
    /// Atomically applies all SBX and EQ fields from `profile`.
    fn apply_profile(&mut self, profile: &SbxProfile) -> Result<(), String>;
    /// Lists raw control descriptors for diagnostics, log bundles, and the Mixer inspector.
    fn raw_controls(&self) -> Vec<RawControlInfo>;
}

/// Connects to `preferred_card` (or falls back to [`SimulatedBackend`] with `CardModel::Ae7`).
pub fn create_backend(preferred_card: Option<&str>, force_demo: bool) -> Box<dyn AudioBackend> {
    create_backend_with_demo_model(preferred_card, force_demo, CardModel::Ae7)
}

/// Probes connected ALSA cards and returns `(card_index, display_name)` for the
/// first supported Sound Blaster device.
pub fn probe_sound_blaster_card(preferred: Option<&str>) -> Result<(i32, String), String> {
    find_supported_card(preferred)
}

/// Connects to the requested Sound Blaster card, falling back transparently to `SimulatedBackend`
/// when `--demo` is set or no compatible hardware is present (e.g. inside containers/WSL2).
pub fn create_backend_with_demo_model(
    preferred_card: Option<&str>,
    force_demo: bool,
    demo_model: CardModel,
) -> Box<dyn AudioBackend> {
    if force_demo {
        return Box::new(SimulatedBackend::with_model(demo_model));
    }
    match AlsaHardwareBackend::connect(preferred_card) {
        Ok(backend) => Box::new(backend),
        Err(_) => Box::new(SimulatedBackend::with_model(demo_model)),
    }
}

/// Live ALSA [`AudioBackend`] driving `/dev/snd/controlC*` via `alsa::hctl` and `alsa::mixer`.
pub struct AlsaHardwareBackend {
    hw_dev: String,
    state: Ae7State,
    /// Tracks whether `FX: Equalizer Playback Switch` has been explicitly written to hardware DSP
    /// after boot (`ca0132.c` initializes `effects_switch[EQUALIZER] = 1` while DSP receives `0`).
    eq_switch_synced: bool,
    /// Marks bands whose kernel `cur_ctl_vals` may disagree with DSP after a hardware preset write.
    eq_band_cache_stale: [bool; 10],
}

impl AlsaHardwareBackend {
    /// Opens the matching supported Sound Blaster ALSA card (`preferred` index/name or auto-detect).
    ///
    /// # Errors
    /// Returns an error if no supported card is found or initial `HCtl` read fails.
    pub fn connect(preferred: Option<&str>) -> Result<Self, String> {
        let (card_idx, label) = find_supported_card(preferred)?;
        let hw_dev = format!("hw:{card_idx}");
        let mut backend = Self {
            hw_dev,
            state: Ae7State {
                backend_label: label,
                is_demo: false,
                card_index: Some(card_idx),
                ..Ae7State::default()
            },
            eq_switch_synced: false,
            eq_band_cache_stale: [false; 10],
        };
        backend.refresh()?;
        Ok(backend)
    }

    /// Ensures the CA0132 DSP equalizer signal path is actually active (`Direct Mode` off,
    /// `Enable OutFX` on, and `FX: Equalizer Playback Switch` explicitly written to DSP).
    fn ensure_eq_enabled_on_dsp(&mut self) -> Result<(), String> {
        if self.state.caps.has_direct_mode && self.state.direct_mode {
            self.write_bool(ctl_names::DIRECT_MODE, false)?;
            self.state.direct_mode = false;
        }
        if self.state.caps.has_sbx_dsp && !self.state.out_fx_enabled {
            self.write_bool(ctl_names::OUT_FX_ENABLE, true)?;
            self.state.out_fx_enabled = true;
        }
        let has_eq_sw = self
            .open_hctl()
            .map(|h| Self::has_ctl(&h, ctl_names::EQ_SW))
            .unwrap_or(false);
        if has_eq_sw {
            self.write_bool(ctl_names::EQ_SW, true)?;
        }
        self.state.eq_on = true;
        self.eq_switch_synced = true;
        Ok(())
    }

    /// Writes signed `db` (`-24..=+24`) to hardware `EQ BandN`, working around stale kernel cache state.
    fn write_eq_band_hw(&mut self, idx: usize, db: i64) -> Result<(), String> {
        let name = ctl_names::EQ_BANDS
            .get(idx)
            .ok_or_else(|| format!("Invalid EQ band {idx}"))?;
        let raw = db_to_alsa_eq_raw(db);
        if self.eq_band_cache_stale[idx] {
            if let Ok(hctl) = self.open_hctl() {
                if Self::read_int(&hctl, name) == Some(raw) {
                    // Kernel `equalizer_ctl_put()` skips DSP write if `cur_ctl_vals[idx] == raw`;
                    // nudge by 1 step first so stale preset state in DSP is overwritten cleanly.
                    let nudge = if raw < 48 { raw + 1 } else { raw - 1 };
                    let _ = self.write_int(name, nudge);
                }
            }
            self.eq_band_cache_stale[idx] = false;
        }
        self.write_int(name, raw)?;
        self.state.eq_bands_db[idx] = db;
        Ok(())
    }

    /// Opens and loads an ALSA `HCtl` handle for `self.hw_dev`.
    fn open_hctl(&self) -> Result<HCtl, String> {
        let cstr = CString::new(self.hw_dev.as_str()).map_err(|e| e.to_string())?;
        let hctl = HCtl::open(&cstr, false).map_err(|e| format!("HCtl::open failed: {e}"))?;
        hctl.load().map_err(|e| format!("HCtl::load failed: {e}"))?;
        Ok(hctl)
    }

    /// Reads channel 0 of a Mixer boolean control element if present.
    fn read_bool(hctl: &HCtl, name: &str) -> Option<bool> {
        let id = make_mixer_id(name);
        let elem = hctl.find_elem(&id)?;
        let val = elem.read().ok()?;
        val.get_boolean(0)
    }

    /// Reads channel 0 of a Mixer integer control element as `i64`.
    fn read_int(hctl: &HCtl, name: &str) -> Option<i64> {
        Self::read_int_iface(hctl, ElemIface::Mixer, name)
    }

    /// Reads channel 0 of an integer control element on `iface`.
    fn read_int_iface(hctl: &HCtl, iface: ElemIface, name: &str) -> Option<i64> {
        let id = make_elem_id(iface, name);
        let elem = hctl.find_elem(&id)?;
        let val = elem.read().ok()?;
        val.get_integer(0).map(i64::from)
    }

    /// Reads up to `max_len` bytes from an ALSA `Bytes` control element on `iface`.
    fn read_bytes(hctl: &HCtl, iface: ElemIface, name: &str, max_len: usize) -> Option<Vec<u8>> {
        let id = make_elem_id(iface, name);
        let elem = hctl.find_elem(&id)?;
        let info = elem.info().ok()?;
        let count = info.get_count().min(max_len as u32);
        let val = elem.read().ok()?;
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            out.push(val.get_byte(i)?);
        }
        Some(out)
    }

    /// Reads channel 0 of a Mixer enumerated control element.
    fn read_enum(hctl: &HCtl, name: &str) -> Option<usize> {
        let id = make_mixer_id(name);
        let elem = hctl.find_elem(&id)?;
        let val = elem.read().ok()?;
        val.get_enumerated(0).map(|v| v as usize)
    }

    /// Returns `true` if Mixer control `name` exists on `hctl`.
    fn has_ctl(hctl: &HCtl, name: &str) -> bool {
        hctl.find_elem(&make_mixer_id(name)).is_some()
    }

    /// Returns the first control name from `names` exposed by `hctl`.
    fn resolve_first<'a>(hctl: &HCtl, names: &[&'a str]) -> Option<&'a str> {
        names.iter().copied().find(|n| Self::has_ctl(hctl, n))
    }

    /// Returns `true` if `ElemIface::Card` control `name` exists on `hctl`.
    fn has_card_ctl(hctl: &HCtl, name: &str) -> bool {
        hctl.find_elem(&make_elem_id(ElemIface::Card, name)).is_some()
    }

    /// Determines whether this card exposes a 3rd front-panel microphone input option.
    fn has_front_mic_input(&self, card_model: CardModel) -> bool {
        // AE-7 and AE-9 expose only Rear Mic + Line In on their ACM / breakout link (no front-panel header).
        if card_model == CardModel::Ae7 || card_model == CardModel::Ae9 {
            return false;
        }
        if let Ok(mixer) = Mixer::new(&self.hw_dev, false) {
            let selem = mixer
                .find_selem(&SelemId::new(ctl_names::INPUT_SOURCE, 0))
                .or_else(|| mixer.find_selem(&SelemId::new(ctl_names::CAPTURE_SOURCE, 0)));
            if let Some(elem) = selem {
                return elem.get_enum_items().unwrap_or(0) >= 3;
            }
        }
        matches!(
            card_model,
            CardModel::Ae5 | CardModel::Sbz | CardModel::AudigyFxV2 | CardModel::AudigyFxPro
        )
    }

    /// Enumerates item display labels for the first matching ALSA simple-mixer enum control.
    fn read_selem_enum_names(&self, names: &[&str]) -> Vec<String> {
        let Ok(mixer) = Mixer::new(&self.hw_dev, false) else {
            return Vec::new();
        };
        for &name in names {
            if let Some(selem) = mixer.find_selem(&SelemId::new(name, 0)) {
                if let Ok(count) = selem.get_enum_items() {
                    let mut items = Vec::with_capacity(count as usize);
                    for idx in 0..count {
                        if let Ok(label) = selem.get_enum_item_name(idx) {
                            items.push(label);
                        }
                    }
                    if !items.is_empty() {
                        return items;
                    }
                }
            }
        }
        Vec::new()
    }

    /// Writes integer value `v` to the first present control among `candidates`.
    fn write_resolved_int(&self, candidates: &[&str], v: i64) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        let name = Self::resolve_first(&hctl, candidates).ok_or_else(|| {
            format!("None of [{}] exposed by kernel driver", candidates.join(", "))
        })?;
        self.write_int(name, v)
    }

    /// Writes boolean value `v` to the first present control among `candidates`.
    fn write_resolved_bool(&self, candidates: &[&str], v: bool) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        let name = Self::resolve_first(&hctl, candidates).ok_or_else(|| {
            format!("None of [{}] exposed by kernel driver", candidates.join(", "))
        })?;
        self.write_bool(name, v)
    }

    /// Writes enumerated index `idx` to the first present control among `candidates`.
    fn write_resolved_enum(&self, candidates: &[&str], idx: usize) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        let name = Self::resolve_first(&hctl, candidates).ok_or_else(|| {
            format!("None of [{}] exposed by kernel driver", candidates.join(", "))
        })?;
        self.write_enum(name, idx)
    }

    /// Writes boolean value `v` across all channels of Mixer control `name`.
    fn write_bool(&self, name: &str, v: bool) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        let id = make_mixer_id(name);
        let elem = hctl
            .find_elem(&id)
            .ok_or_else(|| format!("Control '{name}' not exposed by kernel driver"))?;
        let info = elem.info().map_err(|e| e.to_string())?;
        let count = info.get_count().max(1);
        let mut val = ElemValue::new(ElemType::Boolean).map_err(|e| e.to_string())?;
        for ch in 0..count {
            val.set_boolean(ch, v);
        }
        elem.write(&val).map_err(|e| format!("Failed writing '{name}': {e}"))?;
        Ok(())
    }

    /// Writes integer value `v` across all channels of Mixer control `name`.
    fn write_int(&self, name: &str, v: i64) -> Result<(), String> {
        self.write_int_iface(ElemIface::Mixer, name, v)
    }

    /// Writes integer value `v` (clamped to `i32`) across all channels of control `(iface, name)`.
    fn write_int_iface(&self, iface: ElemIface, name: &str, v: i64) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        let id = make_elem_id(iface, name);
        let elem = hctl
            .find_elem(&id)
            .ok_or_else(|| format!("Control '{name}' not exposed by kernel driver"))?;
        let info = elem.info().map_err(|e| e.to_string())?;
        let count = info.get_count().max(1);
        let clamped = v.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let mut val = ElemValue::new(ElemType::Integer).map_err(|e| e.to_string())?;
        for ch in 0..count {
            val.set_integer(ch, clamped);
        }
        elem.write(&val).map_err(|e| format!("Failed writing '{name}': {e}"))?;
        Ok(())
    }

    /// Writes raw byte slice `bytes` into an `ElemIface::Card` bytes control element.
    fn write_card_bytes(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        let id = make_elem_id(ElemIface::Card, name);
        let elem = hctl
            .find_elem(&id)
            .ok_or_else(|| format!("Control '{name}' not exposed by kernel driver"))?;
        let info = elem.info().map_err(|e| e.to_string())?;
        let count = info.get_count().max(1) as usize;
        let mut val = ElemValue::new(ElemType::Bytes).map_err(|e| e.to_string())?;
        for (idx, &byte) in bytes.iter().enumerate().take(count) {
            val.set_byte(idx as u32, byte);
        }
        elem.write(&val).map_err(|e| format!("Failed writing '{name}': {e}"))?;
        Ok(())
    }

    /// Writes enumerated index `idx` to Mixer control `name`.
    fn write_enum(&self, name: &str, idx: usize) -> Result<(), String> {
        let idx_u32 = u32::try_from(idx)
            .map_err(|_| format!("Enum index {idx} out of u32 range for '{name}'"))?;
        let hctl = self.open_hctl()?;
        let id = make_mixer_id(name);
        let elem = hctl
            .find_elem(&id)
            .ok_or_else(|| format!("Control '{name}' not exposed by kernel driver"))?;
        let mut val = ElemValue::new(ElemType::Enumerated).map_err(|e| e.to_string())?;
        val.set_enumerated(0, idx_u32);
        elem.write(&val).map_err(|e| format!("Failed writing '{name}': {e}"))?;
        Ok(())
    }

    /// Returns whichever headphone impedance gain control name (`AE-7` or `AE-5`) is exposed.
    fn resolve_hp_gain_name(&self, hctl: &HCtl) -> &'static str {
        if Self::has_ctl(hctl, ctl_names::HP_GAIN_AE7) {
            ctl_names::HP_GAIN_AE7
        } else {
            ctl_names::HP_GAIN_AE5
        }
    }

    /// Returns whichever DAC reconstruction filter control name (`AE-7` or `AE-5`) is exposed.
    fn resolve_sound_filter_name(&self, hctl: &HCtl) -> &'static str {
        if Self::has_ctl(hctl, ctl_names::SOUND_FILTER_AE7) {
            ctl_names::SOUND_FILTER_AE7
        } else {
            ctl_names::SOUND_FILTER_AE5
        }
    }

    /// Probes kernel slider maxima so `master_percent` and mixers scale accurately across
    /// CA0132 (`0..99`), Realtek HDA (`0..87`/`63`), and USB ALC4082 (`0..100`).
    fn query_volume_ranges(&mut self) {
        if let Ok(mixer) = Mixer::new(&self.hw_dev, false) {
            // Fall back across PCM/Speaker/Headphone when a card omits Master (e.g. USB Audio Class).
            for name in ["Master", "PCM", "Speaker", "Headphone"] {
                if let Some(selem) = mixer.find_selem(&SelemId::new(name, 0)) {
                    let (_, max) = selem.get_playback_volume_range();
                    if max > 0 {
                        self.state.master_vol_max = max;
                        break;
                    }
                }
            }
            if let Some(cap) = mixer.find_selem(&SelemId::new("Capture", 0)) {
                let (_, max) = cap.get_capture_volume_range();
                if max > 0 {
                    self.state.capture_vol_max = max;
                }
            }
            if let Some(el) = mixer.find_selem(&SelemId::new("Front", 0)) {
                let (_, max) = el.get_playback_volume_range();
                if max > 0 {
                    self.state.front_vol_max = max;
                }
            }
            if let Some(el) = mixer.find_selem(&SelemId::new("Surround", 0)) {
                let (_, max) = el.get_playback_volume_range();
                if max > 0 {
                    self.state.surround_ch_vol_max = max;
                }
            }
            if let Some(el) = mixer.find_selem(&SelemId::new("Center", 0)) {
                let (_, max) = el.get_playback_volume_range();
                if max > 0 {
                    self.state.center_vol_max = max;
                }
            }
            if let Some(el) = mixer.find_selem(&SelemId::new("LFE", 0)) {
                let (_, max) = el.get_playback_volume_range();
                if max > 0 {
                    self.state.lfe_vol_max = max;
                }
            }
            if let Some(el) = mixer.find_selem(&SelemId::new("Side", 0)) {
                let (_, max) = el.get_playback_volume_range();
                if max > 0 {
                    self.state.side_vol_max = max;
                }
            }
        }
    }
}

impl AudioBackend for AlsaHardwareBackend {
    fn state(&self) -> &Ae7State {
        &self.state
    }

    fn refresh(&mut self) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        self.query_volume_ranges();

        let (card_model, model_title) = self
            .state
            .card_index
            .map(|idx| detect_card_model(idx, &self.state.backend_label, &hctl))
            .unwrap_or((
                CardModel::GenericCa0132,
                CardModel::GenericCa0132.display_name().to_string(),
            ));

        let family = card_model.driver_family();
        let has_sbx_dsp = Self::has_ctl(&hctl, ctl_names::OUT_FX_ENABLE)
            || Self::has_ctl(&hctl, ctl_names::SURROUND_FX_SW);
        let has_eq_bands = Self::has_ctl(&hctl, ctl_names::EQ_BANDS[0]);
        let has_eq_preset = Self::has_ctl(&hctl, ctl_names::EQ_PRESET);
        let has_hardware_eq =
            Self::has_ctl(&hctl, ctl_names::EQ_SW) || has_eq_bands || has_eq_preset;
        let has_hp_gain = Self::has_ctl(&hctl, ctl_names::HP_GAIN_AE7)
            || Self::has_ctl(&hctl, ctl_names::HP_GAIN_AE5);
        let has_sound_filter = Self::has_ctl(&hctl, ctl_names::SOUND_FILTER_AE7)
            || Self::has_ctl(&hctl, ctl_names::SOUND_FILTER_AE5);
        let has_led_strip = Self::has_card_ctl(&hctl, ctl_names::LED_STRIP);
        // Safety guard matching verzic/sb-ae9 (Hazard 4): analog Capture without full ADC bring-up
        // can freeze the AE-9 DSP/PCIe bridge, so capture controls stay disabled on AE-9.
        let has_capture = card_model != CardModel::Ae9
            && (Self::has_ctl(&hctl, ctl_names::CAPTURE_VOL)
                || Self::has_ctl(&hctl, ctl_names::CAPTURE_SW)
                || Self::has_ctl(&hctl, ctl_names::INPUT_SOURCE));
        let has_crystalvoice = has_capture
            && (Self::has_ctl(&hctl, ctl_names::IN_FX_ENABLE)
                || Self::has_ctl(&hctl, ctl_names::NR_SW));
        let has_output_select = Self::has_ctl(&hctl, ctl_names::OUTPUT_SELECT)
            || Self::has_ctl(&hctl, ctl_names::OUTPUT_SELECT_AE9);
        let has_hp_auto_detect = Self::has_ctl(&hctl, ctl_names::HP_AUTO_DETECT)
            || Self::has_ctl(&hctl, ctl_names::AUTO_MUTE_MODE);
        let has_speaker_cfg = Self::has_ctl(&hctl, ctl_names::SPEAKER_CFG)
            || Self::has_ctl(&hctl, ctl_names::CHANNEL_MODE);
        let has_bass_redirection = Self::has_ctl(&hctl, ctl_names::BASS_REDIRECTION);
        let has_front_mic = self.has_front_mic_input(card_model);
        let has_side_channel = Self::has_ctl(&hctl, ctl_names::SIDE_VOL)
            || Self::has_ctl(&hctl, ctl_names::SIDE_SW);

        let speaker_cfg_options = if Self::has_ctl(&hctl, ctl_names::CHANNEL_MODE) {
            let names = self.read_selem_enum_names(&["Channel", ctl_names::CHANNEL_MODE]);
            if names.is_empty() {
                vec![
                    "2ch".to_string(),
                    "4ch".to_string(),
                    "6ch".to_string(),
                    "8ch".to_string(),
                ]
            } else {
                names
            }
        } else if Self::has_ctl(&hctl, ctl_names::SPEAKER_CFG) {
            SPEAKER_CONFIGS.iter().map(|v| (*v).to_string()).collect()
        } else {
            Vec::new()
        };
        let input_source_options = if family == DriverFamily::Ca0132 {
            Vec::new()
        } else {
            self.read_selem_enum_names(&[ctl_names::INPUT_SOURCE, ctl_names::CAPTURE_SOURCE])
        };

        let s = &mut self.state;
        s.card_model = card_model;
        s.driver_family = family;
        s.model_title = model_title;
        s.speaker_cfg_options = speaker_cfg_options;
        s.input_source_options = input_source_options;
        s.caps = KernelCapabilities {
            has_sbx_dsp,
            has_hardware_eq,
            has_eq_bands,
            has_eq_preset,
            has_crystalvoice,
            has_capture,
            has_output_select,
            has_hp_auto_detect,
            has_speaker_cfg,
            has_bass_redirection,
            has_eq_preamp: Self::has_ctl(&hctl, ctl_names::EQ_PREAMP),
            has_direct_mode: Self::has_ctl(&hctl, ctl_names::DIRECT_MODE),
            has_nr_level: Self::has_ctl(&hctl, ctl_names::NR_VOL),
            has_sub_gain: Self::has_ctl(&hctl, ctl_names::BASS_REDIRECTION_SUB_GAIN),
            has_spk_calibration: Self::has_ctl(&hctl, ctl_names::SPK_CAL_VOLS[0]),
            has_echo_cancel: Self::has_ctl(&hctl, ctl_names::ECHO_CANCEL_SW),
            has_hp_gain,
            has_sound_filter,
            has_led_strip,
            has_front_mic,
            has_side_channel,
        };

        if let Some(v) = Self::read_int_iface(&hctl, ElemIface::Card, ctl_names::LED_STRIP_COUNT) {
            s.led_strip_count = v.clamp(1, 100);
        }
        if let Some(bytes) = Self::read_bytes(&hctl, ElemIface::Card, ctl_names::LED_STRIP, 3) {
            if bytes.len() >= 3 {
                s.led_strip_rgb = [bytes[0], bytes[1], bytes[2]];
            }
        }

        if let Some(ctl) = Self::resolve_first(
            &hctl,
            &[
                ctl_names::MASTER_VOL,
                ctl_names::PCM_VOL,
                ctl_names::SPEAKER_VOL,
                ctl_names::HP_VOL,
            ],
        ) {
            if let Some(v) = Self::read_int(&hctl, ctl) {
                s.master_vol = v;
            }
        }
        if let Some(ctl) = Self::resolve_first(
            &hctl,
            &[
                ctl_names::MASTER_SW,
                ctl_names::PCM_SW,
                ctl_names::SPEAKER_SW,
                ctl_names::HP_SW,
            ],
        ) {
            if let Some(v) = Self::read_bool(&hctl, ctl) {
                s.master_unmuted = v;
            }
        }
        if let Some(ctl) = Self::resolve_first(
            &hctl,
            &[ctl_names::OUTPUT_SELECT, ctl_names::OUTPUT_SELECT_AE9],
        ) {
            if let Some(v) = Self::read_enum(&hctl, ctl) {
                s.output_target = v;
            }
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::HP_AUTO_DETECT) {
            s.hp_auto_detect = v;
        } else if let Some(v) = Self::read_enum(&hctl, ctl_names::AUTO_MUTE_MODE) {
            s.hp_auto_detect = v > 0;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::DIRECT_MODE) {
            s.direct_mode = v;
        }

        let hp_gain_ctl = if Self::has_ctl(&hctl, ctl_names::HP_GAIN_AE7) {
            ctl_names::HP_GAIN_AE7
        } else {
            ctl_names::HP_GAIN_AE5
        };
        if let Some(v) = Self::read_enum(&hctl, hp_gain_ctl) {
            s.headphone_gain = v;
        }
        let filter_ctl = if Self::has_ctl(&hctl, ctl_names::SOUND_FILTER_AE7) {
            ctl_names::SOUND_FILTER_AE7
        } else {
            ctl_names::SOUND_FILTER_AE5
        };
        if let Some(v) = Self::read_enum(&hctl, filter_ctl) {
            s.sound_filter = v;
        }
        if let Some(ctl) =
            Self::resolve_first(&hctl, &[ctl_names::SPEAKER_CFG, ctl_names::CHANNEL_MODE])
        {
            if let Some(v) = Self::read_enum(&hctl, ctl) {
                s.speaker_cfg = v;
            }
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::FULL_RANGE_FRONT) {
            s.full_range_front = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::FULL_RANGE_REAR) {
            s.full_range_rear = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::BASS_REDIRECTION) {
            s.bass_redirection = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::BASS_REDIRECTION_XOVER) {
            s.bass_redirection_xover_step = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::BASS_REDIRECTION_SUB_GAIN) {
            s.bass_redirection_sub_gain_db = alsa_eq_raw_to_db(v);
        }

        if let Some(v) = Self::read_bool(&hctl, ctl_names::OUT_FX_ENABLE) {
            s.out_fx_enabled = v;
            if !s.caps.has_direct_mode {
                s.direct_mode = !v;
            }
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::SURROUND_FX_SW) {
            s.surround_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::SURROUND_FX_VOL) {
            s.surround_level = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::CRYSTALIZER_SW) {
            s.crystalizer_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::CRYSTALIZER_VOL) {
            s.crystalizer_level = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::XBASS_SW) {
            s.xbass_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::XBASS_VOL) {
            s.xbass_level = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::XBASS_XOVER) {
            s.xbass_xover_step = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::SMART_VOL_SW) {
            s.smart_vol_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::SMART_VOL_LVL) {
            s.smart_vol_level = v;
        }
        if let Some(v) = Self::read_enum(&hctl, ctl_names::SMART_VOL_MODE) {
            s.smart_vol_mode = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::DIALOG_PLUS_SW) {
            s.dialog_plus_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::DIALOG_PLUS_VOL) {
            s.dialog_plus_level = v;
        }

        if let Some(v) = Self::read_bool(&hctl, ctl_names::EQ_SW) {
            s.eq_on = v;
        }
        if let Some(v) = Self::read_enum(&hctl, ctl_names::EQ_PRESET) {
            s.eq_preset = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::EQ_PREAMP) {
            s.eq_preamp_db = alsa_eq_raw_to_db(v);
        }
        let has_eq_bands = s.caps.has_eq_bands;
        let has_eq_preset = s.caps.has_eq_preset;
        let cur_preset = s.eq_preset;
        if has_eq_bands {
            for (idx, name) in ctl_names::EQ_BANDS.iter().enumerate() {
                if let Some(v) = Self::read_int(&hctl, name) {
                    s.eq_bands_db[idx] = alsa_eq_raw_to_db(v);
                }
            }
            if has_eq_preset && cur_preset > 0 && s.eq_bands_db == [0; 10] {
                self.eq_band_cache_stale = [true; 10];
                s.eq_bands_db = eq_preset_bands_db(cur_preset);
            }
        } else if has_eq_preset {
            s.eq_bands_db = eq_preset_bands_db(cur_preset);
        }
        for (idx, name) in ctl_names::SPK_CAL_VOLS.iter().enumerate() {
            if let Some(v) = Self::read_int(&hctl, name) {
                s.spk_cal_vol_db[idx] = alsa_eq_raw_to_db(v);
            }
        }
        for (idx, name) in ctl_names::SPK_CAL_DELAYS.iter().enumerate() {
            if let Some(v) = Self::read_int(&hctl, name) {
                s.spk_cal_delay_ms[idx] = v;
            }
        }

        if let Some(ctl) =
            Self::resolve_first(&hctl, &[ctl_names::INPUT_SOURCE, ctl_names::CAPTURE_SOURCE])
        {
            if let Some(v) = Self::read_enum(&hctl, ctl) {
                s.input_source = v;
            }
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::CAPTURE_VOL) {
            s.capture_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::CAPTURE_SW) {
            s.capture_unmuted = v;
        }
        if let Some(v) = Self::read_enum(&hctl, ctl_names::MIC_BOOST) {
            s.mic_boost = v;
        } else if let Some(ctl) = Self::resolve_first(
            &hctl,
            &[
                ctl_names::REAR_MIC_BOOST_REALTEK,
                ctl_names::MIC_BOOST_REALTEK,
                ctl_names::FRONT_MIC_BOOST_REALTEK,
            ],
        ) {
            if let Some(v) = Self::read_int(&hctl, ctl) {
                s.mic_boost = (v.clamp(0, 3)) as usize;
            }
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::IN_FX_ENABLE) {
            s.in_fx_enabled = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::NR_SW) {
            s.nr_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::NR_VOL) {
            s.nr_level = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::MIC_SVM_SW) {
            s.mic_svm_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::MIC_SVM_LVL) {
            s.mic_svm_level = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::VOICE_FOCUS_SW) {
            s.voice_focus_on = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::VOICE_FOCUS_ANGLE) {
            s.voice_focus_angle = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::ECHO_CANCEL_SW) {
            s.echo_cancel_on = v;
        }
        if let Some(v) = Self::read_enum(&hctl, ctl_names::VOICEFX_PRESET) {
            s.voicefx_preset = v;
        }

        if let Some(v) = Self::read_int(&hctl, ctl_names::FRONT_VOL) {
            s.front_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::FRONT_SW) {
            s.front_unmuted = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::SURROUND_VOL) {
            s.surround_ch_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::SURROUND_SW) {
            s.surround_ch_unmuted = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::CENTER_VOL) {
            s.center_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::CENTER_SW) {
            s.center_unmuted = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::LFE_VOL) {
            s.lfe_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::LFE_SW) {
            s.lfe_unmuted = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::SIDE_VOL) {
            s.side_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::SIDE_SW) {
            s.side_unmuted = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::WUH_VOL) {
            s.wuh_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::WUH_SW) {
            s.wuh_unmuted = v;
        } else if let Some(v) = Self::read_enum(&hctl, ctl_names::LOOPBACK_MIXING) {
            s.wuh_unmuted = v > 0;
        }

        Ok(())
    }

    fn apply(&mut self, op: ControlOp) -> Result<(), String> {
        validate_op_capabilities(&self.state, op)?;
        match op {
            ControlOp::MasterVol(v) => {
                self.write_resolved_int(
                    &[
                        ctl_names::MASTER_VOL,
                        ctl_names::PCM_VOL,
                        ctl_names::SPEAKER_VOL,
                        ctl_names::HP_VOL,
                    ],
                    v,
                )?;
                self.state.master_vol = v;
            }
            ControlOp::MasterMute(v) => {
                self.write_resolved_bool(
                    &[
                        ctl_names::MASTER_SW,
                        ctl_names::PCM_SW,
                        ctl_names::SPEAKER_SW,
                        ctl_names::HP_SW,
                    ],
                    v,
                )?;
                self.state.master_unmuted = v;
            }
            ControlOp::OutputTarget(v) => {
                // Disable auto-detect first so manual Output Select / AE-9 Output always sticks.
                let _ = self.write_bool(ctl_names::HP_AUTO_DETECT, false);
                self.write_resolved_enum(
                    &[ctl_names::OUTPUT_SELECT, ctl_names::OUTPUT_SELECT_AE9],
                    v,
                )?;
                self.state.hp_auto_detect = false;
                self.state.output_target = v;
            }
            ControlOp::HpAutoDetect(v) => {
                // CA0132 exposes a boolean auto-detect switch, while Realtek HDA exposes an Auto-Mute Mode enum (0=Disabled, 1=Enabled).
                let hctl = self.open_hctl()?;
                if Self::has_ctl(&hctl, ctl_names::HP_AUTO_DETECT) {
                    drop(hctl);
                    self.write_bool(ctl_names::HP_AUTO_DETECT, v)?;
                } else if Self::has_ctl(&hctl, ctl_names::AUTO_MUTE_MODE) {
                    drop(hctl);
                    self.write_enum(ctl_names::AUTO_MUTE_MODE, if v { 1 } else { 0 })?;
                } else {
                    return Err("Auto-detect control not exposed by kernel driver".to_string());
                }
                self.state.hp_auto_detect = v;
                let _ = self.refresh();
            }
            ControlOp::DirectMode(v) => {
                if self.state.caps.has_direct_mode {
                    // DKMS-patched driver provides dedicated hardware Direct Mode switch.
                    self.write_bool(ctl_names::DIRECT_MODE, v)?;
                    self.state.direct_mode = v;
                    let _ = self.refresh();
                } else {
                    // Stock ca0132 lacks Direct Mode switch; approximate bypass by toggling OutFX inversely.
                    self.write_bool(ctl_names::OUT_FX_ENABLE, !v)?;
                    self.state.direct_mode = v;
                    self.state.out_fx_enabled = !v;
                }
            }
            ControlOp::HeadphoneGain(v) => {
                let hctl = self.open_hctl()?;
                let name = self.resolve_hp_gain_name(&hctl);
                drop(hctl);
                self.write_enum(name, v)?;
                self.state.headphone_gain = v;
            }
            ControlOp::SoundFilter(v) => {
                let hctl = self.open_hctl()?;
                let name = self.resolve_sound_filter_name(&hctl);
                drop(hctl);
                self.write_enum(name, v)?;
                self.state.sound_filter = v;
            }
            ControlOp::LedStripColor(r, g, b) => {
                // `AE-5 LED Strip` is a Card-iface 300-byte control encoding up to 100 RGB triplets cleanly at once.
                let mut buf = [0u8; 300];
                for chunk in buf.chunks_exact_mut(3) {
                    chunk[0] = r;
                    chunk[1] = g;
                    chunk[2] = b;
                }
                self.write_card_bytes(ctl_names::LED_STRIP, &buf)?;
                self.state.led_strip_rgb = [r, g, b];
            }
            ControlOp::LedStripCount(n) => {
                let count = n.clamp(1, 100);
                self.write_int_iface(ElemIface::Card, ctl_names::LED_STRIP_COUNT, count)?;
                self.state.led_strip_count = count;
            }
            ControlOp::SpeakerCfg(v) => {
                self.write_resolved_enum(&[ctl_names::SPEAKER_CFG, ctl_names::CHANNEL_MODE], v)?;
                self.state.speaker_cfg = v;
            }
            ControlOp::FullRangeFront(v) => {
                self.write_bool(ctl_names::FULL_RANGE_FRONT, v)?;
                self.state.full_range_front = v;
            }
            ControlOp::FullRangeRear(v) => {
                self.write_bool(ctl_names::FULL_RANGE_REAR, v)?;
                self.state.full_range_rear = v;
            }
            ControlOp::BassRedirection(v) => {
                self.write_bool(ctl_names::BASS_REDIRECTION, v)?;
                self.state.bass_redirection = v;
            }
            ControlOp::BassRedirectionXover(v) => {
                self.write_int(ctl_names::BASS_REDIRECTION_XOVER, v)?;
                self.state.bass_redirection_xover_step = v;
            }
            ControlOp::BassRedirectionSubGainDb(db) => {
                self.write_int(ctl_names::BASS_REDIRECTION_SUB_GAIN, db_to_alsa_eq_raw(db))?;
                self.state.bass_redirection_sub_gain_db = db;
            }
            ControlOp::OutFxEnable(v) => {
                self.write_bool(ctl_names::OUT_FX_ENABLE, v)?;
                self.state.out_fx_enabled = v;
            }
            ControlOp::SurroundOn(v) => {
                self.write_bool(ctl_names::SURROUND_FX_SW, v)?;
                self.state.surround_on = v;
            }
            ControlOp::SurroundLevel(v) => {
                self.write_int(ctl_names::SURROUND_FX_VOL, v)?;
                self.state.surround_level = v;
            }
            ControlOp::CrystalizerOn(v) => {
                self.write_bool(ctl_names::CRYSTALIZER_SW, v)?;
                self.state.crystalizer_on = v;
            }
            ControlOp::CrystalizerLevel(v) => {
                self.write_int(ctl_names::CRYSTALIZER_VOL, v)?;
                self.state.crystalizer_level = v;
            }
            ControlOp::XBassOn(v) => {
                self.write_bool(ctl_names::XBASS_SW, v)?;
                self.state.xbass_on = v;
            }
            ControlOp::XBassLevel(v) => {
                self.write_int(ctl_names::XBASS_VOL, v)?;
                self.state.xbass_level = v;
            }
            ControlOp::XBassXover(v) => {
                self.write_int(ctl_names::XBASS_XOVER, v)?;
                self.state.xbass_xover_step = v;
            }
            ControlOp::SmartVolOn(v) => {
                self.write_bool(ctl_names::SMART_VOL_SW, v)?;
                self.state.smart_vol_on = v;
            }
            ControlOp::SmartVolLevel(v) => {
                self.write_int(ctl_names::SMART_VOL_LVL, v)?;
                self.state.smart_vol_level = v;
            }
            ControlOp::SmartVolMode(v) => {
                self.write_enum(ctl_names::SMART_VOL_MODE, v)?;
                self.state.smart_vol_mode = v;
            }
            ControlOp::DialogPlusOn(v) => {
                self.write_bool(ctl_names::DIALOG_PLUS_SW, v)?;
                self.state.dialog_plus_on = v;
            }
            ControlOp::DialogPlusLevel(v) => {
                self.write_int(ctl_names::DIALOG_PLUS_VOL, v)?;
                self.state.dialog_plus_level = v;
            }
            ControlOp::EqOn(v) => {
                if v {
                    self.ensure_eq_enabled_on_dsp()?;
                    if self.state.caps.has_eq_preamp {
                        self.write_int(
                            ctl_names::EQ_PREAMP,
                            db_to_alsa_eq_raw(self.state.eq_preamp_db),
                        )?;
                    }
                    if self.state.caps.has_eq_bands {
                        let bands = self.state.eq_bands_db;
                        for (idx, db) in bands.into_iter().enumerate() {
                            self.write_eq_band_hw(idx, db)?;
                        }
                    }
                } else {
                    self.write_bool(ctl_names::EQ_SW, false)?;
                    self.state.eq_on = false;
                    self.eq_switch_synced = true;
                }
            }
            ControlOp::EqPreset(v) => {
                let idx = v.min(9);
                if self.state.caps.has_eq_preset {
                    self.write_enum(ctl_names::EQ_PRESET, idx)?;
                }
                self.state.eq_preset = idx;
                let bands = eq_preset_bands_db(idx);
                self.state.eq_bands_db = bands;
                self.state.eq_preamp_db = 0;

                if idx > 0 || self.state.eq_on {
                    self.ensure_eq_enabled_on_dsp()?;
                }
                if self.state.caps.has_eq_preamp {
                    self.write_int(ctl_names::EQ_PREAMP, db_to_alsa_eq_raw(0))?;
                }
                if self.state.caps.has_eq_bands {
                    self.eq_band_cache_stale = [true; 10];
                    for (i, db) in bands.into_iter().enumerate() {
                        if let Some(name) = ctl_names::EQ_BANDS.get(i) {
                            self.write_int(name, db_to_alsa_eq_raw(db))?;
                            if db != 0 || idx == 0 {
                                self.eq_band_cache_stale[i] = false;
                            }
                        }
                    }
                }
            }
            ControlOp::EqPreampDb(db) => {
                let db = db.clamp(-24, 24);
                if self.state.eq_on && !self.eq_switch_synced {
                    self.ensure_eq_enabled_on_dsp()?;
                }
                self.write_int(ctl_names::EQ_PREAMP, db_to_alsa_eq_raw(db))?;
                self.state.eq_preamp_db = db;
            }
            ControlOp::EqBandDb(idx, db) => {
                let db = db.clamp(-24, 24);
                if idx >= 10 {
                    return Err(format!("Invalid EQ band {idx}"));
                }
                if self.state.eq_on && !self.eq_switch_synced {
                    self.ensure_eq_enabled_on_dsp()?;
                }
                self.write_eq_band_hw(idx, db)?;
            }
            ControlOp::EqResetFlat => {
                if self.state.caps.has_eq_preset {
                    self.write_enum(ctl_names::EQ_PRESET, 0)?;
                }
                if self.state.caps.has_eq_preamp {
                    self.write_int(ctl_names::EQ_PREAMP, db_to_alsa_eq_raw(0))?;
                }
                if self.state.caps.has_eq_bands {
                    self.eq_band_cache_stale = [false; 10];
                    for name in &ctl_names::EQ_BANDS {
                        self.write_int(name, db_to_alsa_eq_raw(0))?;
                    }
                }
                self.state.eq_preset = 0;
                self.state.eq_preamp_db = 0;
                self.state.eq_bands_db = [0; 10];
            }
            ControlOp::SpkCalVolDb(idx, db) => {
                let name = ctl_names::SPK_CAL_VOLS
                    .get(idx)
                    .ok_or_else(|| format!("Invalid speaker channel {idx}"))?;
                self.write_int(name, db_to_alsa_eq_raw(db))?;
                self.state.spk_cal_vol_db[idx] = db;
            }
            ControlOp::SpkCalDelayMs(idx, ms) => {
                let name = ctl_names::SPK_CAL_DELAYS
                    .get(idx)
                    .ok_or_else(|| format!("Invalid speaker delay channel {idx}"))?;
                self.write_int(name, ms)?;
                self.state.spk_cal_delay_ms[idx] = ms;
            }
            ControlOp::InputSource(v) => {
                self.write_resolved_enum(&[ctl_names::INPUT_SOURCE, ctl_names::CAPTURE_SOURCE], v)?;
                self.state.input_source = v;
            }
            ControlOp::CaptureVol(v) => {
                self.write_int(ctl_names::CAPTURE_VOL, v)?;
                self.state.capture_vol = v;
            }
            ControlOp::CaptureMute(v) => {
                self.write_bool(ctl_names::CAPTURE_SW, v)?;
                self.state.capture_unmuted = v;
            }
            ControlOp::MicBoost(v) => {
                let hctl = self.open_hctl()?;
                if Self::has_ctl(&hctl, ctl_names::MIC_BOOST) {
                    drop(hctl);
                    self.write_enum(ctl_names::MIC_BOOST, v)?;
                } else if let Some(ctl) = Self::resolve_first(
                    &hctl,
                    &[
                        ctl_names::REAR_MIC_BOOST_REALTEK,
                        ctl_names::MIC_BOOST_REALTEK,
                        ctl_names::FRONT_MIC_BOOST_REALTEK,
                    ],
                ) {
                    drop(hctl);
                    self.write_int(ctl, v.min(3) as i64)?;
                } else {
                    return Err("Mic boost control not exposed by kernel driver".to_string());
                }
                self.state.mic_boost = v;
            }
            ControlOp::InFxEnable(v) => {
                self.write_bool(ctl_names::IN_FX_ENABLE, v)?;
                self.state.in_fx_enabled = v;
            }
            ControlOp::NrOn(v) => {
                self.write_bool(ctl_names::NR_SW, v)?;
                self.state.nr_on = v;
            }
            ControlOp::NrLevel(v) => {
                self.write_int(ctl_names::NR_VOL, v)?;
                self.state.nr_level = v;
            }
            ControlOp::MicSvmOn(v) => {
                self.write_bool(ctl_names::MIC_SVM_SW, v)?;
                self.state.mic_svm_on = v;
            }
            ControlOp::MicSvmLevel(v) => {
                self.write_int(ctl_names::MIC_SVM_LVL, v)?;
                self.state.mic_svm_level = v;
            }
            ControlOp::VoiceFocusOn(v) => {
                self.write_bool(ctl_names::VOICE_FOCUS_SW, v)?;
                self.state.voice_focus_on = v;
            }
            ControlOp::VoiceFocusAngle(v) => {
                self.write_int(ctl_names::VOICE_FOCUS_ANGLE, v)?;
                self.state.voice_focus_angle = v;
            }
            ControlOp::EchoCancelOn(v) => {
                self.write_bool(ctl_names::ECHO_CANCEL_SW, v)?;
                self.state.echo_cancel_on = v;
            }
            ControlOp::VoiceFxPreset(v) => {
                self.write_enum(ctl_names::VOICEFX_PRESET, v)?;
                self.state.voicefx_preset = v;
            }
            ControlOp::FrontVol(v) => {
                self.write_int(ctl_names::FRONT_VOL, v)?;
                self.state.front_vol = v;
            }
            ControlOp::FrontMute(v) => {
                self.write_bool(ctl_names::FRONT_SW, v)?;
                self.state.front_unmuted = v;
            }
            ControlOp::SurroundChVol(v) => {
                self.write_int(ctl_names::SURROUND_VOL, v)?;
                self.state.surround_ch_vol = v;
            }
            ControlOp::SurroundChMute(v) => {
                self.write_bool(ctl_names::SURROUND_SW, v)?;
                self.state.surround_ch_unmuted = v;
            }
            ControlOp::CenterVol(v) => {
                self.write_int(ctl_names::CENTER_VOL, v)?;
                self.state.center_vol = v;
            }
            ControlOp::CenterMute(v) => {
                self.write_bool(ctl_names::CENTER_SW, v)?;
                self.state.center_unmuted = v;
            }
            ControlOp::LfeVol(v) => {
                self.write_int(ctl_names::LFE_VOL, v)?;
                self.state.lfe_vol = v;
            }
            ControlOp::LfeMute(v) => {
                self.write_bool(ctl_names::LFE_SW, v)?;
                self.state.lfe_unmuted = v;
            }
            ControlOp::SideVol(v) => {
                self.write_int(ctl_names::SIDE_VOL, v)?;
                self.state.side_vol = v;
            }
            ControlOp::SideMute(v) => {
                self.write_bool(ctl_names::SIDE_SW, v)?;
                self.state.side_unmuted = v;
            }
            ControlOp::WuhVol(v) => {
                self.write_int(ctl_names::WUH_VOL, v)?;
                self.state.wuh_vol = v;
            }
            ControlOp::WuhMute(v) => {
                let hctl = self.open_hctl()?;
                if Self::has_ctl(&hctl, ctl_names::WUH_SW) {
                    drop(hctl);
                    self.write_bool(ctl_names::WUH_SW, v)?;
                } else if Self::has_ctl(&hctl, ctl_names::LOOPBACK_MIXING) {
                    drop(hctl);
                    self.write_enum(ctl_names::LOOPBACK_MIXING, if v { 1 } else { 0 })?;
                } else {
                    return Err("Loopback switch not exposed by kernel driver".to_string());
                }
                self.state.wuh_unmuted = v;
            }
        }
        Ok(())
    }

    fn apply_profile(&mut self, profile: &SbxProfile) -> Result<(), String> {
        apply_profile_ops(self, profile)
    }

    fn raw_controls(&self) -> Vec<RawControlInfo> {
        let Ok(hctl) = self.open_hctl() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for elem in hctl.elem_iter() {
            let Ok(id) = elem.get_id() else { continue };
            let name = id.get_name().unwrap_or("<unknown>").to_string();
            let Ok(info) = elem.info() else { continue };
            let etype = info.get_type();
            let count = info.get_count();
            let summary = match elem.read() {
                Ok(val) => format_elem_value(&val, etype, count),
                Err(e) => format!("err: {e}"),
            };
            out.push(RawControlInfo {
                name,
                kind: format!("{etype:?} x{count}"),
                summary,
            });
        }
        out
    }
}

/// Formats up to 8 channels of an ALSA [`ElemValue`] into a compact summary string.
fn format_elem_value(val: &ElemValue, etype: ElemType, count: u32) -> String {
    let mut parts = Vec::new();
    for i in 0..count.min(8) {
        let s = match etype {
            ElemType::Boolean => val.get_boolean(i).map(|b| if b { "ON" } else { "OFF" }.to_string()),
            ElemType::Integer => val.get_integer(i).map(|v| v.to_string()),
            ElemType::Integer64 => val.get_integer64(i).map(|v| v.to_string()),
            ElemType::Enumerated => val.get_enumerated(i).map(|v| format!("#{v}")),
            ElemType::Bytes => val.get_byte(i).map(|v| format!("0x{v:02x}")),
            _ => Some("-".to_string()),
        };
        if let Some(s) = s {
            parts.push(s);
        }
    }
    parts.join(", ")
}

/// Constructs an ALSA [`ElemId`] for interface `iface` and control `name`.
fn make_elem_id(iface: ElemIface, name: &str) -> ElemId {
    let mut id = ElemId::new(iface);
    if let Ok(cname) = CString::new(name) {
        id.set_name(&cname);
    }
    id
}

/// Shorthand for constructing an `ElemIface::Mixer` [`ElemId`].
fn make_mixer_id(name: &str) -> ElemId {
    make_elem_id(ElemIface::Mixer, name)
}

/// Reads and parses a hexadecimal sysfs attribute under `/sys/class/sound/cardN/device/`.
fn read_sysfs_hex(card_idx: i32, attr: &str) -> Option<u32> {
    let path = format!("/sys/class/sound/card{card_idx}/device/{attr}");
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim().trim_start_matches("0x").trim_start_matches("0X");
    u32::from_str_radix(trimmed, 16).ok()
}

/// Identifies USB Audio devices (e.g. Audigy Fx Pro / ALC4082 `041e:32b7`) via sysfs modalias or parent USB IDs.
fn read_usb_vid_pid(card_idx: i32) -> Option<(u16, u16)> {
    let modalias_path = format!("/sys/class/sound/card{card_idx}/device/modalias");
    if let Ok(raw) = std::fs::read_to_string(modalias_path) {
        if let Some(rest) = raw.trim().strip_prefix("usb:v") {
            if rest.len() >= 9 && rest.as_bytes().get(4) == Some(&b'p') {
                if let (Ok(vid), Ok(pid)) = (
                    u16::from_str_radix(&rest[..4], 16),
                    u16::from_str_radix(&rest[5..9], 16),
                ) {
                    return Some((vid, pid));
                }
            }
        }
    }
    for rel in ["idVendor", "../idVendor"] {
        let vp = format!("/sys/class/sound/card{card_idx}/device/{rel}");
        let pp = vp.replace("idVendor", "idProduct");
        if let (Ok(vr), Ok(pr)) = (std::fs::read_to_string(&vp), std::fs::read_to_string(&pp)) {
            if let (Ok(v), Ok(p)) = (
                u16::from_str_radix(vr.trim(), 16),
                u16::from_str_radix(pr.trim(), 16),
            ) {
                return Some((v, p));
            }
        }
    }
    None
}

/// Codec identification header parsed from `/proc/asound/cardN/codec#X`.
struct HdaCodecMeta {
    codec_name: String,
    vendor_id: Option<u32>,
    subsystem_id: Option<u32>,
}

/// Reads HDA codec metadata (`Codec`, `Vendor Id`, `Subsystem Id`) from `/proc/asound/cardN/codec#0..2`
/// to distinguish cards sharing the `ca0132` codec or detect Realtek ALC1220/ALC898 (Audigy Fx V2).
fn read_hda_codec_meta(card_idx: i32) -> Option<HdaCodecMeta> {
    for slot in 0..=2 {
        let path = format!("/proc/asound/card{card_idx}/codec#{slot}");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let mut codec_name = String::new();
        let mut vendor_id = None;
        let mut subsystem_id = None;
        for line in raw.lines().take(12) {
            if let Some(rest) = line.strip_prefix("Codec:") {
                codec_name = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("Vendor Id:") {
                let hex = rest.trim().trim_start_matches("0x").trim_start_matches("0X");
                vendor_id = u32::from_str_radix(hex, 16).ok();
            } else if let Some(rest) = line.strip_prefix("Subsystem Id:") {
                let hex = rest.trim().trim_start_matches("0x").trim_start_matches("0X");
                subsystem_id = u32::from_str_radix(hex, 16).ok();
            }
        }
        if !codec_name.is_empty() || vendor_id.is_some() {
            return Some(HdaCodecMeta {
                codec_name,
                vendor_id,
                subsystem_id,
            });
        }
    }
    None
}

/// Resolves exact card model in reliability order: USB VID:PID -> HDA codec IDs -> PCI sysfs IDs -> ALSA kcontrol fingerprints.
fn detect_card_model(card_idx: i32, card_label: &str, hctl: &HCtl) -> (CardModel, String) {
    let lower = card_label.to_ascii_lowercase();
    if read_usb_vid_pid(card_idx) == Some((0x041e, 0x32b7))
        || lower.contains("audigy fx pro")
        || lower.contains("sb1970")
    {
        return (
            CardModel::AudigyFxPro,
            "Sound Blaster Audigy Fx Pro".to_string(),
        );
    }

    if let Some(meta) = read_hda_codec_meta(card_idx) {
        let c_low = meta.codec_name.to_ascii_lowercase();
        if meta.vendor_id == Some(0x10ec1220)
            || meta.subsystem_id == Some(0x11020048)
            || c_low.contains("alc1220")
        {
            return (
                CardModel::AudigyFxV2,
                "Sound Blaster Audigy Fx V2".to_string(),
            );
        }
        if meta.vendor_id == Some(0x10ec0898) || c_low.contains("alc898") {
            return (
                CardModel::AudigyFxV2,
                "Sound Blaster Audigy Fx (ALC898)".to_string(),
            );
        }
        match meta.subsystem_id {
            Some(0x11020071) => return (CardModel::Ae9, "Sound Blaster AE-9".to_string()),
            Some(0x11020073) => return (CardModel::Ae9, "Sound Blaster AE-9 PE".to_string()),
            Some(0x11020081) => return (CardModel::Ae7, "Sound Blaster AE-7".to_string()),
            Some(0x11020191) => return (CardModel::Ae5, "Sound BlasterX AE-5 Plus".to_string()),
            Some(0x11020051) => return (CardModel::Ae5, "Sound BlasterX AE-5".to_string()),
            Some(0x11020033) => return (CardModel::Sbz, "Sound Blaster ZxR".to_string()),
            Some(0x11020010 | 0x11020023 | 0x11020027) => {
                if !AlsaHardwareBackend::has_ctl(hctl, ctl_names::OUT_FX_ENABLE) {
                    return (
                        CardModel::AudigyFxV2,
                        "Sound Blaster Audigy Fx (HDA)".to_string(),
                    );
                }
                return (CardModel::Sbz, "Sound Blaster Z / Z SE".to_string());
            }
            _ => {}
        }
    }

    if AlsaHardwareBackend::has_ctl(hctl, ctl_names::CHANNEL_MODE)
        && !AlsaHardwareBackend::has_ctl(hctl, ctl_names::SURROUND_FX_SW)
    {
        return (
            CardModel::AudigyFxV2,
            "Sound Blaster Audigy Fx V2".to_string(),
        );
    }

    if read_sysfs_hex(card_idx, "vendor") == Some(0x1102) {
        match read_sysfs_hex(card_idx, "subsystem_device") {
            Some(0x0071) => return (CardModel::Ae9, "Sound Blaster AE-9".to_string()),
            Some(0x0073) => return (CardModel::Ae9, "Sound Blaster AE-9 PE".to_string()),
            Some(0x0081) => return (CardModel::Ae7, "Sound Blaster AE-7".to_string()),
            Some(0x0191) => return (CardModel::Ae5, "Sound BlasterX AE-5 Plus".to_string()),
            Some(0x0051) => return (CardModel::Ae5, "Sound BlasterX AE-5".to_string()),
            Some(0x0048) => return (CardModel::AudigyFxV2, "Sound Blaster Audigy Fx V2".to_string()),
            Some(0x0033) => return (CardModel::Sbz, "Sound Blaster ZxR".to_string()),
            Some(0x0010 | 0x0023 | 0x0027) => {
                return (CardModel::Sbz, "Sound Blaster Z / Z SE".to_string());
            }
            _ => {}
        }
    }

    if AlsaHardwareBackend::has_ctl(hctl, ctl_names::OUTPUT_SELECT_AE9) || lower.contains("ae-9") {
        return (CardModel::Ae9, "Sound Blaster AE-9".to_string());
    }
    if AlsaHardwareBackend::has_card_ctl(hctl, ctl_names::LED_STRIP)
        || lower.contains("ae-5")
        || lower.contains("ae5")
    {
        let title = if lower.contains("plus") {
            "Sound BlasterX AE-5 Plus"
        } else {
            "Sound BlasterX AE-5"
        };
        return (CardModel::Ae5, title.to_string());
    }
    if AlsaHardwareBackend::has_ctl(hctl, ctl_names::HP_GAIN_AE7)
        || lower.contains("ae-7")
        || lower.contains("ae7")
    {
        return (CardModel::Ae7, "Sound Blaster AE-7".to_string());
    }
    if lower.contains("z se")
        || lower.contains("blaster z")
        || lower.contains("zxr")
        || (AlsaHardwareBackend::has_ctl(hctl, ctl_names::OUT_FX_ENABLE)
            && !AlsaHardwareBackend::has_ctl(hctl, ctl_names::HP_GAIN_AE5)
            && !AlsaHardwareBackend::has_ctl(hctl, ctl_names::HP_GAIN_AE7))
    {
        return (CardModel::Sbz, "Sound Blaster Z / Z SE".to_string());
    }
    (CardModel::GenericCa0132, "Creative CA0132".to_string())
}

/// Resolves the target ALSA sound card index and display title.
///
/// If `preferred` is provided (index string or card name), binds directly to that card;
/// otherwise scans enumerated cards by Creative names, USB VID:PID (`041e:32b7`),
/// CA0132 control fingerprints, and Creative PCI vendor ID (`0x1102`).
fn find_supported_card(preferred: Option<&str>) -> Result<(i32, String), String> {
    if let Some(pref) = preferred {
        if let Ok(idx) = pref.parse::<i32>() {
            let ctl = Ctl::new(&format!("hw:{idx}"), false).map_err(|e| e.to_string())?;
            let info = ctl.card_info().map_err(|e| e.to_string())?;
            let name = info.get_longname().unwrap_or("Sound Blaster").to_string();
            return Ok((idx, name));
        }
        let cstr = CString::new(pref).map_err(|e| e.to_string())?;
        let card = alsa::Card::from_str(&cstr).map_err(|e| e.to_string())?;
        let name = card.get_longname().unwrap_or_else(|_| pref.to_string());
        return Ok((card.get_index(), name));
    }

    for entry in CardIter::new() {
        let Ok(card) = entry else { continue };
        let idx = card.get_index();
        let name = card.get_name().unwrap_or_default();
        let longname = card.get_longname().unwrap_or_default();
        let hay = format!("{name} {longname}").to_ascii_lowercase();
        let display = if longname.is_empty() {
            name.clone()
        } else {
            longname.clone()
        };

        if hay.contains("ae-9")
            || hay.contains("ae-7")
            || hay.contains("ae-5")
            || hay.contains("blaster z")
            || hay.contains("audigy fx")
            || hay.contains("sb1970")
            || hay.contains("sb1870")
            || hay.contains("ca0132")
        {
            return Ok((idx, display));
        }

        if read_usb_vid_pid(idx) == Some((0x041e, 0x32b7)) {
            return Ok((idx, display));
        }

        if let Ok(hctl) = HCtl::from_card(&card, false) {
            if hctl.load().is_ok()
                && (hctl.find_elem(&make_mixer_id(ctl_names::OUTPUT_SELECT)).is_some()
                    || hctl.find_elem(&make_mixer_id(ctl_names::OUTPUT_SELECT_AE9)).is_some())
                && hctl.find_elem(&make_mixer_id(ctl_names::SURROUND_FX_SW)).is_some()
            {
                return Ok((idx, display));
            }
        }

        if read_sysfs_hex(idx, "vendor") == Some(0x1102) {
            return Ok((idx, display));
        }
    }

    Err("No supported Sound Blaster ALSA card found".to_string())
}

/// Offline capability simulator for testing or `--demo-model` previews without hardware.
/// Tracks `saved_outfx` so toggling Direct Mode off restores the pre-bypass OutFX state just like hardware.
pub struct SimulatedBackend {
    state: Ae7State,
    saved_outfx: bool,
}

impl SimulatedBackend {
    /// Creates a simulator preconfigured for [`CardModel::Ae7`].
    pub fn new() -> Self {
        Self::with_model(CardModel::Ae7)
    }

    /// Creates a simulator preconfigured for `model` with realistic capability gates.
    pub fn with_model(model: CardModel) -> Self {
        Self {
            state: Ae7State::demo_for(model),
            saved_outfx: true,
        }
    }
}

impl AudioBackend for SimulatedBackend {
    fn state(&self) -> &Ae7State {
        &self.state
    }

    fn refresh(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn apply(&mut self, op: ControlOp) -> Result<(), String> {
        validate_op_capabilities(&self.state, op)?;
        let s = &mut self.state;
        match op {
            ControlOp::MasterVol(v) => s.master_vol = v.clamp(0, s.master_vol_max),
            ControlOp::MasterMute(v) => s.master_unmuted = v,
            ControlOp::OutputTarget(v) => {
                s.hp_auto_detect = false;
                s.output_target = v.min(1);
            }
            ControlOp::HpAutoDetect(v) => s.hp_auto_detect = v,
            ControlOp::DirectMode(v) => {
                if v != s.direct_mode {
                    s.direct_mode = v;
                    if v {
                        self.saved_outfx = s.out_fx_enabled;
                        s.out_fx_enabled = false;
                    } else {
                        s.out_fx_enabled = self.saved_outfx;
                    }
                }
            }
            ControlOp::HeadphoneGain(v) => {
                if s.caps.has_hp_gain {
                    s.headphone_gain = v.min(2);
                }
            }
            ControlOp::SoundFilter(v) => {
                if s.caps.has_sound_filter {
                    s.sound_filter = v.min(2);
                }
            }
            ControlOp::LedStripColor(r, g, b) => {
                s.led_strip_rgb = [r, g, b];
            }
            ControlOp::LedStripCount(n) => {
                s.led_strip_count = n.clamp(1, 100);
            }
            ControlOp::SpeakerCfg(v) => {
                let max_idx = s.speaker_cfg_options.len().saturating_sub(1);
                s.speaker_cfg = v.min(max_idx);
            }
            ControlOp::FullRangeFront(v) => s.full_range_front = v,
            ControlOp::FullRangeRear(v) => s.full_range_rear = v,
            ControlOp::BassRedirection(v) => s.bass_redirection = v,
            ControlOp::BassRedirectionXover(v) => s.bass_redirection_xover_step = v.clamp(1, 100),
            ControlOp::BassRedirectionSubGainDb(v) => {
                s.bass_redirection_sub_gain_db = v.clamp(-24, 24);
            }
            ControlOp::OutFxEnable(v) => s.out_fx_enabled = v,
            ControlOp::SurroundOn(v) => s.surround_on = v,
            ControlOp::SurroundLevel(v) => s.surround_level = v.clamp(0, 100),
            ControlOp::CrystalizerOn(v) => s.crystalizer_on = v,
            ControlOp::CrystalizerLevel(v) => s.crystalizer_level = v.clamp(0, 100),
            ControlOp::XBassOn(v) => s.xbass_on = v,
            ControlOp::XBassLevel(v) => s.xbass_level = v.clamp(0, 100),
            ControlOp::XBassXover(v) => s.xbass_xover_step = v.clamp(1, 100),
            ControlOp::SmartVolOn(v) => s.smart_vol_on = v,
            ControlOp::SmartVolLevel(v) => s.smart_vol_level = v.clamp(0, 100),
            ControlOp::SmartVolMode(v) => s.smart_vol_mode = v.min(2),
            ControlOp::DialogPlusOn(v) => s.dialog_plus_on = v,
            ControlOp::DialogPlusLevel(v) => s.dialog_plus_level = v.clamp(0, 100),
            ControlOp::EqOn(v) => {
                s.eq_on = v;
                if v && s.direct_mode {
                    s.direct_mode = false;
                    if s.caps.has_sbx_dsp {
                        s.out_fx_enabled = true;
                    }
                }
            }
            ControlOp::EqPreset(v) => {
                s.eq_preset = v.min(9);
                s.eq_bands_db = eq_preset_bands_db(s.eq_preset);
                s.eq_preamp_db = 0;
                if s.eq_preset > 0 {
                    s.eq_on = true;
                    s.direct_mode = false;
                    if s.caps.has_sbx_dsp {
                        s.out_fx_enabled = true;
                    }
                }
            }
            ControlOp::EqPreampDb(v) => s.eq_preamp_db = v.clamp(-24, 24),
            ControlOp::EqBandDb(i, v) => {
                if i < 10 {
                    s.eq_bands_db[i] = v.clamp(-24, 24);
                }
            }
            ControlOp::EqResetFlat => {
                s.eq_preset = 0;
                s.eq_preamp_db = 0;
                s.eq_bands_db = [0; 10];
            }
            ControlOp::SpkCalVolDb(i, v) => {
                if i < 6 {
                    s.spk_cal_vol_db[i] = v.clamp(-24, 24);
                }
            }
            ControlOp::SpkCalDelayMs(i, v) => {
                if i < 6 {
                    s.spk_cal_delay_ms[i] = v.clamp(0, 25);
                }
            }
            ControlOp::InputSource(v) => {
                let max_idx = if !s.input_source_options.is_empty() {
                    s.input_source_options.len().saturating_sub(1)
                } else if s.caps.has_front_mic {
                    2
                } else {
                    1
                };
                s.input_source = v.min(max_idx);
            }
            ControlOp::CaptureVol(v) => s.capture_vol = v.clamp(0, s.capture_vol_max),
            ControlOp::CaptureMute(v) => s.capture_unmuted = v,
            ControlOp::MicBoost(v) => s.mic_boost = v.min(3),
            ControlOp::InFxEnable(v) => s.in_fx_enabled = v,
            ControlOp::NrOn(v) => s.nr_on = v,
            ControlOp::NrLevel(v) => s.nr_level = v.clamp(0, 100),
            ControlOp::MicSvmOn(v) => s.mic_svm_on = v,
            ControlOp::MicSvmLevel(v) => s.mic_svm_level = v.clamp(0, 100),
            ControlOp::VoiceFocusOn(v) => s.voice_focus_on = v,
            ControlOp::VoiceFocusAngle(v) => s.voice_focus_angle = v.clamp(20, 180),
            ControlOp::EchoCancelOn(v) => s.echo_cancel_on = v,
            ControlOp::VoiceFxPreset(v) => s.voicefx_preset = v.min(13),
            ControlOp::FrontVol(v) => s.front_vol = v.clamp(0, s.front_vol_max),
            ControlOp::FrontMute(v) => s.front_unmuted = v,
            ControlOp::SurroundChVol(v) => {
                s.surround_ch_vol = v.clamp(0, s.surround_ch_vol_max)
            }
            ControlOp::SurroundChMute(v) => s.surround_ch_unmuted = v,
            ControlOp::CenterVol(v) => s.center_vol = v.clamp(0, s.center_vol_max),
            ControlOp::CenterMute(v) => s.center_unmuted = v,
            ControlOp::LfeVol(v) => s.lfe_vol = v.clamp(0, s.lfe_vol_max),
            ControlOp::LfeMute(v) => s.lfe_unmuted = v,
            ControlOp::SideVol(v) => s.side_vol = v.clamp(0, s.side_vol_max),
            ControlOp::SideMute(v) => s.side_unmuted = v,
            ControlOp::WuhVol(v) => s.wuh_vol = v.clamp(0, s.wuh_vol_max),
            ControlOp::WuhMute(v) => s.wuh_unmuted = v,
        }
        Ok(())
    }

    fn apply_profile(&mut self, profile: &SbxProfile) -> Result<(), String> {
        apply_profile_ops(self, profile)
    }

    fn raw_controls(&self) -> Vec<RawControlInfo> {
        let s = &self.state;
        let master_name = if s.driver_family == DriverFamily::UsbAudio {
            ctl_names::PCM_VOL
        } else {
            ctl_names::MASTER_VOL
        };
        let mut out = vec![RawControlInfo {
            name: master_name.into(),
            kind: "Integer x2".into(),
            summary: format!("{}/{}", s.master_vol, s.master_vol_max),
        }];
        if s.driver_family == DriverFamily::RealtekHda {
            out.push(RawControlInfo {
                name: ctl_names::AUTO_MUTE_MODE.into(),
                kind: "Enumerated x1".into(),
                summary: if s.hp_auto_detect { "Enabled" } else { "Disabled" }.into(),
            });
            out.push(RawControlInfo {
                name: ctl_names::CHANNEL_MODE.into(),
                kind: "Enumerated x1".into(),
                summary: s
                    .speaker_cfg_options
                    .get(s.speaker_cfg)
                    .cloned()
                    .unwrap_or_else(|| format!("#{}", s.speaker_cfg)),
            });
            out.push(RawControlInfo {
                name: ctl_names::SIDE_VOL.into(),
                kind: "Integer x2".into(),
                summary: format!("{}", s.side_vol),
            });
            out.push(RawControlInfo {
                name: ctl_names::REAR_MIC_BOOST_REALTEK.into(),
                kind: "Integer x2".into(),
                summary: format!("{}", s.mic_boost),
            });
            return out;
        }
        if s.driver_family == DriverFamily::UsbAudio {
            out.push(RawControlInfo {
                name: ctl_names::SIDE_VOL.into(),
                kind: "Integer x2".into(),
                summary: format!("{}", s.side_vol),
            });
            out.push(RawControlInfo {
                name: ctl_names::CAPTURE_VOL.into(),
                kind: "Integer x2".into(),
                summary: format!("{}", s.capture_vol),
            });
            return out;
        }
        let out_name = if s.card_model == CardModel::Ae9 {
            ctl_names::OUTPUT_SELECT_AE9
        } else {
            ctl_names::OUTPUT_SELECT
        };
        out.extend([
            RawControlInfo { name: ctl_names::MASTER_SW.into(), kind: "Boolean x2".into(), summary: bool_str(s.master_unmuted) },
            RawControlInfo { name: out_name.into(), kind: "Enumerated x1".into(), summary: format!("#{}", s.output_target) },
            RawControlInfo { name: ctl_names::DIRECT_MODE.into(), kind: "Boolean x1".into(), summary: bool_str(s.direct_mode) },
        ]);
        if s.caps.has_hp_gain {
            let hp_name = if s.card_model == CardModel::Ae7 {
                ctl_names::HP_GAIN_AE7
            } else {
                ctl_names::HP_GAIN_AE5
            };
            out.push(RawControlInfo {
                name: hp_name.into(),
                kind: "Enumerated x1".into(),
                summary: format!("#{}", s.headphone_gain),
            });
        }
        if s.caps.has_sound_filter {
            let flt_name = if s.card_model == CardModel::Ae7 {
                ctl_names::SOUND_FILTER_AE7
            } else {
                ctl_names::SOUND_FILTER_AE5
            };
            out.push(RawControlInfo {
                name: flt_name.into(),
                kind: "Enumerated x1".into(),
                summary: format!("#{}", s.sound_filter),
            });
        }
        if s.caps.has_led_strip {
            out.push(RawControlInfo {
                name: ctl_names::LED_STRIP.into(),
                kind: "Bytes x300".into(),
                summary: format!(
                    "RGB({},{},{}) x{}",
                    s.led_strip_rgb[0], s.led_strip_rgb[1], s.led_strip_rgb[2], s.led_strip_count
                ),
            });
            out.push(RawControlInfo {
                name: ctl_names::LED_STRIP_COUNT.into(),
                kind: "Integer x1".into(),
                summary: format!("{}", s.led_strip_count),
            });
        }
        out.extend([
            RawControlInfo { name: ctl_names::OUT_FX_ENABLE.into(), kind: "Boolean x1".into(), summary: bool_str(s.out_fx_enabled) },
            RawControlInfo { name: ctl_names::SURROUND_FX_VOL.into(), kind: "Integer x1".into(), summary: format!("{}", s.surround_level) },
            RawControlInfo { name: ctl_names::CRYSTALIZER_VOL.into(), kind: "Integer x1".into(), summary: format!("{}", s.crystalizer_level) },
            RawControlInfo { name: ctl_names::XBASS_VOL.into(), kind: "Integer x1".into(), summary: format!("{}", s.xbass_level) },
            RawControlInfo { name: ctl_names::EQ_PREAMP.into(), kind: "Integer x1".into(), summary: format!("{}", db_to_alsa_eq_raw(s.eq_preamp_db)) },
        ]);
        if s.caps.has_capture {
            out.push(RawControlInfo { name: ctl_names::NR_VOL.into(), kind: "Integer x1".into(), summary: format!("{}", s.nr_level) });
            out.push(RawControlInfo { name: ctl_names::VOICEFX_PRESET.into(), kind: "Enumerated x1".into(), summary: format!("#{}", s.voicefx_preset) });
        }
        out
    }
}

/// Enforces card capability flags and safety guards (including AE-9 Hazard 4 capture lock)
/// at the backend boundary so UI masking cannot be bypassed via FFI or tampered configs.
fn validate_op_capabilities(state: &Ae7State, op: ControlOp) -> Result<(), String> {
    let caps = &state.caps;
    let reject = |msg: &str| Err(msg.to_string());
    match op {
        ControlOp::OutputTarget(_) if !caps.has_output_select => {
            reject("Output selection is unavailable on this card")
        }
        ControlOp::HpAutoDetect(_) if !caps.has_hp_auto_detect => {
            reject("Headphone auto-detect is unavailable on this card")
        }
        ControlOp::DirectMode(_) if !caps.has_direct_mode && !caps.has_sbx_dsp => {
            reject("Direct Mode / DSP bypass is unavailable on this card")
        }
        ControlOp::HeadphoneGain(_) if !caps.has_hp_gain => {
            reject("Headphone Gain is not exposed on this card")
        }
        ControlOp::SoundFilter(_) if !caps.has_sound_filter => {
            reject("DAC Sound Filter is not exposed on this card")
        }
        ControlOp::LedStripColor(..) | ControlOp::LedStripCount(_) if !caps.has_led_strip => {
            reject("RGB LED Strip control is not exposed on this card")
        }
        ControlOp::SpeakerCfg(_) if !caps.has_speaker_cfg => {
            reject("Speaker configuration is unavailable on this card")
        }
        ControlOp::FullRangeFront(_)
        | ControlOp::FullRangeRear(_)
        | ControlOp::BassRedirection(_)
        | ControlOp::BassRedirectionXover(_)
            if !caps.has_bass_redirection =>
        {
            reject("Bass redirection is unavailable on this card")
        }
        ControlOp::BassRedirectionSubGainDb(_) if !caps.has_sub_gain => {
            reject("Subwoofer gain requires DKMS CA0132 driver extensions")
        }
        ControlOp::OutFxEnable(_)
        | ControlOp::SurroundOn(_)
        | ControlOp::SurroundLevel(_)
        | ControlOp::CrystalizerOn(_)
        | ControlOp::CrystalizerLevel(_)
        | ControlOp::XBassOn(_)
        | ControlOp::XBassLevel(_)
        | ControlOp::XBassXover(_)
        | ControlOp::SmartVolOn(_)
        | ControlOp::SmartVolLevel(_)
        | ControlOp::SmartVolMode(_)
        | ControlOp::DialogPlusOn(_)
        | ControlOp::DialogPlusLevel(_)
            if !caps.has_sbx_dsp =>
        {
            reject("Hardware SBX DSP is not exposed by this card")
        }
        ControlOp::EqOn(_) | ControlOp::EqResetFlat if !caps.has_hardware_eq => {
            reject("Hardware equalizer is not exposed by this card")
        }
        ControlOp::EqPreset(_) if !caps.has_hardware_eq || (!caps.has_eq_preset && !caps.has_eq_bands) => {
            reject("Hardware EQ presets are unavailable on this card")
        }
        ControlOp::EqBandDb(..) if !caps.has_hardware_eq || !caps.has_eq_bands => {
            reject("Hardware 10-band EQ tuning controls are disabled in this kernel (<= 6.16 without DKMS)")
        }
        ControlOp::EqPreampDb(_) if !caps.has_hardware_eq || !caps.has_eq_preamp => {
            reject("Hardware EQ Preamp is unavailable on this card")
        }
        ControlOp::SpkCalVolDb(..) | ControlOp::SpkCalDelayMs(..)
            if !caps.has_spk_calibration =>
        {
            reject("Speaker calibration requires DKMS CA0132 driver extensions")
        }
        ControlOp::InputSource(_)
        | ControlOp::CaptureVol(_)
        | ControlOp::CaptureMute(_)
        | ControlOp::MicBoost(_)
        | ControlOp::WuhVol(_)
        | ControlOp::WuhMute(_)
            if !caps.has_capture =>
        {
            reject("Capture controls are disabled for this device (AE-9 safety guard)")
        }
        ControlOp::NrLevel(_) if !caps.has_crystalvoice || !caps.has_nr_level => {
            reject("CrystalVoice NR level is unavailable on this device")
        }
        ControlOp::EchoCancelOn(_) if !caps.has_crystalvoice || !caps.has_echo_cancel => {
            reject("Hardware Echo Cancellation is unavailable on this device")
        }
        ControlOp::InFxEnable(_)
        | ControlOp::NrOn(_)
        | ControlOp::MicSvmOn(_)
        | ControlOp::MicSvmLevel(_)
        | ControlOp::VoiceFocusOn(_)
        | ControlOp::VoiceFocusAngle(_)
        | ControlOp::VoiceFxPreset(_)
            if !caps.has_crystalvoice =>
        {
            reject("CrystalVoice DSP is unavailable on this device")
        }
        ControlOp::SideVol(_) | ControlOp::SideMute(_) if !caps.has_side_channel => {
            reject("7.1 Side channel is not exposed on this card")
        }
        _ => Ok(()),
    }
}

/// Decomposes `profile` into sequential [`ControlOp`] updates filtered by card capabilities.
fn apply_profile_ops<B: AudioBackend + ?Sized>(
    backend: &mut B,
    profile: &SbxProfile,
) -> Result<(), String> {
    let caps = backend.state().caps.clone();
    if !caps.has_sbx_dsp {
        return Err("Hardware SBX DSP is not exposed by this card".to_string());
    }
    backend.apply(ControlOp::OutFxEnable(profile.out_fx_enabled))?;
    backend.apply(ControlOp::SurroundOn(profile.surround_on))?;
    backend.apply(ControlOp::SurroundLevel(profile.surround_level))?;
    backend.apply(ControlOp::CrystalizerOn(profile.crystalizer_on))?;
    backend.apply(ControlOp::CrystalizerLevel(profile.crystalizer_level))?;
    backend.apply(ControlOp::XBassOn(profile.xbass_on))?;
    backend.apply(ControlOp::XBassLevel(profile.xbass_level))?;
    backend.apply(ControlOp::XBassXover(profile.xbass_xover_step))?;
    backend.apply(ControlOp::SmartVolOn(profile.smart_vol_on))?;
    backend.apply(ControlOp::SmartVolLevel(profile.smart_vol_level))?;
    backend.apply(ControlOp::SmartVolMode(profile.smart_vol_mode))?;
    backend.apply(ControlOp::DialogPlusOn(profile.dialog_plus_on))?;
    backend.apply(ControlOp::DialogPlusLevel(profile.dialog_plus_level))?;
    if caps.has_hardware_eq {
        backend.apply(ControlOp::EqOn(profile.eq_on))?;
        if caps.has_eq_preamp {
            backend.apply(ControlOp::EqPreampDb(profile.eq_preamp_db))?;
        }
        if caps.has_eq_bands {
            for (i, &db) in profile.eq_bands_db.iter().enumerate() {
                backend.apply(ControlOp::EqBandDb(i, db))?;
            }
        }
    }
    Ok(())
}

/// Formats a boolean switch as `"ON"` or `"OFF"` for raw control tables.
fn bool_str(v: bool) -> String {
    if v { "ON" } else { "OFF" }.to_string()
}
