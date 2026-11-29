use std::ffi::CString;

use alsa::card::Iter as CardIter;
use alsa::ctl::{Ctl, ElemId, ElemIface, ElemType, ElemValue};
use alsa::hctl::HCtl;
use alsa::mixer::{Mixer, SelemId};
use serde::{Deserialize, Serialize};

use crate::model::{
    Ae7State, CardModel, KernelCapabilities, SbxProfile, alsa_eq_raw_to_db, ctl_names,
    db_to_alsa_eq_raw,
};
use crate::profiles::eq_preset_bands_db;

#[derive(Debug, Clone, Serialize)]
pub struct RawControlInfo {
    pub name: String,
    pub kind: String,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlOp {
    MasterVol(i64),
    MasterMute(bool),
    OutputTarget(usize),
    HpAutoDetect(bool),
    DirectMode(bool),

    HeadphoneGain(usize),
    SoundFilter(usize),
    LedStripColor(u8, u8, u8),
    LedStripCount(i64),
    SpeakerCfg(usize),
    FullRangeFront(bool),
    FullRangeRear(bool),
    BassRedirection(bool),
    BassRedirectionXover(i64),
    BassRedirectionSubGainDb(i64),

    OutFxEnable(bool),
    SurroundOn(bool),
    SurroundLevel(i64),
    CrystalizerOn(bool),
    CrystalizerLevel(i64),
    XBassOn(bool),
    XBassLevel(i64),
    XBassXover(i64),
    SmartVolOn(bool),
    SmartVolLevel(i64),
    SmartVolMode(usize),
    DialogPlusOn(bool),
    DialogPlusLevel(i64),

    EqOn(bool),
    EqPreset(usize),
    EqPreampDb(i64),
    EqBandDb(usize, i64),

    SpkCalVolDb(usize, i64),
    SpkCalDelayMs(usize, i64),

    InputSource(usize),
    CaptureVol(i64),
    CaptureMute(bool),
    MicBoost(usize),
    InFxEnable(bool),
    NrOn(bool),
    NrLevel(i64),
    MicSvmOn(bool),
    MicSvmLevel(i64),
    VoiceFocusOn(bool),
    VoiceFocusAngle(i64),
    EchoCancelOn(bool),
    VoiceFxPreset(usize),

    FrontVol(i64),
    FrontMute(bool),
    SurroundChVol(i64),
    SurroundChMute(bool),
    CenterVol(i64),
    CenterMute(bool),
    LfeVol(i64),
    LfeMute(bool),
    WuhVol(i64),
    WuhMute(bool),
}

pub trait AudioBackend {
    fn state(&self) -> &Ae7State;
    fn refresh(&mut self) -> Result<(), String>;
    fn apply(&mut self, op: ControlOp) -> Result<(), String>;
    fn apply_profile(&mut self, profile: &SbxProfile) -> Result<(), String>;
    fn raw_controls(&self) -> Vec<RawControlInfo>;
}

pub fn create_backend(preferred_card: Option<&str>, force_demo: bool) -> Box<dyn AudioBackend> {
    create_backend_with_demo_model(preferred_card, force_demo, CardModel::Ae7)
}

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

pub struct AlsaHardwareBackend {
    hw_dev: String,
    state: Ae7State,
}

impl AlsaHardwareBackend {
    pub fn connect(preferred: Option<&str>) -> Result<Self, String> {
        let (card_idx, label) = find_ca0132_card(preferred)?;
        let hw_dev = format!("hw:{card_idx}");
        let mut backend = Self {
            hw_dev,
            state: Ae7State {
                backend_label: label,
                is_demo: false,
                card_index: Some(card_idx),
                ..Ae7State::default()
            },
        };
        backend.refresh()?;
        Ok(backend)
    }

    fn open_hctl(&self) -> Result<HCtl, String> {
        let cstr = CString::new(self.hw_dev.as_str()).map_err(|e| e.to_string())?;
        let hctl = HCtl::open(&cstr, false).map_err(|e| format!("HCtl::open failed: {e}"))?;
        hctl.load().map_err(|e| format!("HCtl::load failed: {e}"))?;
        Ok(hctl)
    }

    fn read_bool(hctl: &HCtl, name: &str) -> Option<bool> {
        let id = make_mixer_id(name);
        let elem = hctl.find_elem(&id)?;
        let val = elem.read().ok()?;
        val.get_boolean(0)
    }

    fn read_int(hctl: &HCtl, name: &str) -> Option<i64> {
        Self::read_int_iface(hctl, ElemIface::Mixer, name)
    }

    fn read_int_iface(hctl: &HCtl, iface: ElemIface, name: &str) -> Option<i64> {
        let id = make_elem_id(iface, name);
        let elem = hctl.find_elem(&id)?;
        let val = elem.read().ok()?;
        val.get_integer(0).map(i64::from)
    }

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

    fn read_enum(hctl: &HCtl, name: &str) -> Option<usize> {
        let id = make_mixer_id(name);
        let elem = hctl.find_elem(&id)?;
        let val = elem.read().ok()?;
        val.get_enumerated(0).map(|v| v as usize)
    }

    fn has_front_mic_input(&self, card_model: CardModel) -> bool {
        if card_model == CardModel::Ae7 {
            return false;
        }
        if let Ok(mixer) = Mixer::new(&self.hw_dev, false) {
            let selem = mixer
                .find_selem(&SelemId::new(ctl_names::INPUT_SOURCE, 0))
                .or_else(|| mixer.find_selem(&SelemId::new("Capture Source", 0)));
            if let Some(elem) = selem {
                return elem.get_enum_items().unwrap_or(0) >= 3;
            }
        }
        matches!(card_model, CardModel::Ae5 | CardModel::Sbz)
    }

    fn has_ctl(hctl: &HCtl, name: &str) -> bool {
        hctl.find_elem(&make_mixer_id(name)).is_some()
    }

    fn has_card_ctl(hctl: &HCtl, name: &str) -> bool {
        hctl.find_elem(&make_elem_id(ElemIface::Card, name)).is_some()
    }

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

    fn write_int(&self, name: &str, v: i64) -> Result<(), String> {
        self.write_int_iface(ElemIface::Mixer, name, v)
    }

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

    fn write_enum(&self, name: &str, idx: usize) -> Result<(), String> {
        let hctl = self.open_hctl()?;
        let id = make_mixer_id(name);
        let elem = hctl
            .find_elem(&id)
            .ok_or_else(|| format!("Control '{name}' not exposed by kernel driver"))?;
        let mut val = ElemValue::new(ElemType::Enumerated).map_err(|e| e.to_string())?;
        val.set_enumerated(0, idx as u32);
        elem.write(&val).map_err(|e| format!("Failed writing '{name}': {e}"))?;
        Ok(())
    }

    fn resolve_hp_gain_name(&self, hctl: &HCtl) -> &'static str {
        if Self::has_ctl(hctl, ctl_names::HP_GAIN_AE7) {
            ctl_names::HP_GAIN_AE7
        } else {
            ctl_names::HP_GAIN_AE5
        }
    }

    fn resolve_sound_filter_name(&self, hctl: &HCtl) -> &'static str {
        if Self::has_ctl(hctl, ctl_names::SOUND_FILTER_AE7) {
            ctl_names::SOUND_FILTER_AE7
        } else {
            ctl_names::SOUND_FILTER_AE5
        }
    }

    fn query_volume_ranges(&mut self) {
        if let Ok(mixer) = Mixer::new(&self.hw_dev, false) {
            if let Some(master) = mixer.find_selem(&SelemId::new("Master", 0)) {
                let (_, max) = master.get_playback_volume_range();
                if max > 0 {
                    self.state.master_vol_max = max;
                }
            }
            if let Some(cap) = mixer.find_selem(&SelemId::new("Capture", 0)) {
                let (_, max) = cap.get_capture_volume_range();
                if max > 0 {
                    self.state.capture_vol_max = max;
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
            .unwrap_or((CardModel::GenericCa0132, CardModel::GenericCa0132.display_name().to_string()));

        let has_hp_gain = Self::has_ctl(&hctl, ctl_names::HP_GAIN_AE7)
            || Self::has_ctl(&hctl, ctl_names::HP_GAIN_AE5);
        let has_sound_filter = Self::has_ctl(&hctl, ctl_names::SOUND_FILTER_AE7)
            || Self::has_ctl(&hctl, ctl_names::SOUND_FILTER_AE5);
        let has_led_strip = Self::has_card_ctl(&hctl, ctl_names::LED_STRIP);
        let has_front_mic = self.has_front_mic_input(card_model);

        let s = &mut self.state;
        s.card_model = card_model;
        s.model_title = model_title;
        s.caps = KernelCapabilities {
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
        };

        if let Some(v) = Self::read_int_iface(&hctl, ElemIface::Card, ctl_names::LED_STRIP_COUNT) {
            s.led_strip_count = v.clamp(1, 100);
        }
        if let Some(bytes) = Self::read_bytes(&hctl, ElemIface::Card, ctl_names::LED_STRIP, 3) {
            if bytes.len() >= 3 {
                s.led_strip_rgb = [bytes[0], bytes[1], bytes[2]];
            }
        }

        if let Some(v) = Self::read_int(&hctl, ctl_names::MASTER_VOL) {
            s.master_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::MASTER_SW) {
            s.master_unmuted = v;
        }
        if let Some(v) = Self::read_enum(&hctl, ctl_names::OUTPUT_SELECT) {
            s.output_target = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::HP_AUTO_DETECT) {
            s.hp_auto_detect = v;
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
        if let Some(v) = Self::read_enum(&hctl, ctl_names::SPEAKER_CFG) {
            s.speaker_cfg = v;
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
        for (idx, name) in ctl_names::EQ_BANDS.iter().enumerate() {
            if let Some(v) = Self::read_int(&hctl, name) {
                s.eq_bands_db[idx] = alsa_eq_raw_to_db(v);
            }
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

        if let Some(v) = Self::read_enum(&hctl, ctl_names::INPUT_SOURCE) {
            s.input_source = v;
        }
        if let Some(v) = Self::read_int(&hctl, ctl_names::CAPTURE_VOL) {
            s.capture_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::CAPTURE_SW) {
            s.capture_unmuted = v;
        }
        if let Some(v) = Self::read_enum(&hctl, ctl_names::MIC_BOOST) {
            s.mic_boost = v;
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
        if let Some(v) = Self::read_int(&hctl, ctl_names::WUH_VOL) {
            s.wuh_vol = v;
        }
        if let Some(v) = Self::read_bool(&hctl, ctl_names::WUH_SW) {
            s.wuh_unmuted = v;
        }

        Ok(())
    }

    fn apply(&mut self, op: ControlOp) -> Result<(), String> {
        match op {
            ControlOp::MasterVol(v) => {
                self.write_int(ctl_names::MASTER_VOL, v)?;
                self.state.master_vol = v;
            }
            ControlOp::MasterMute(v) => {
                self.write_bool(ctl_names::MASTER_SW, v)?;
                self.state.master_unmuted = v;
            }
            ControlOp::OutputTarget(v) => {
                // Disable auto-detect first so manual Output Select always sticks.
                let _ = self.write_bool(ctl_names::HP_AUTO_DETECT, false);
                self.write_enum(ctl_names::OUTPUT_SELECT, v)?;
                self.state.hp_auto_detect = false;
                self.state.output_target = v;
            }
            ControlOp::HpAutoDetect(v) => {
                self.write_bool(ctl_names::HP_AUTO_DETECT, v)?;
                self.state.hp_auto_detect = v;
                let _ = self.refresh();
            }
            ControlOp::DirectMode(v) => {
                if self.state.caps.has_direct_mode {
                    self.write_bool(ctl_names::DIRECT_MODE, v)?;
                    self.state.direct_mode = v;
                    let _ = self.refresh();
                } else {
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
                self.write_enum(ctl_names::SPEAKER_CFG, v)?;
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
                self.write_bool(ctl_names::EQ_SW, v)?;
                self.state.eq_on = v;
            }
            ControlOp::EqPreset(v) => {
                self.write_enum(ctl_names::EQ_PRESET, v)?;
                self.state.eq_preset = v;
                self.state.eq_bands_db = eq_preset_bands_db(v);
                self.state.eq_preamp_db = 0;
            }
            ControlOp::EqPreampDb(db) => {
                self.write_int(ctl_names::EQ_PREAMP, db_to_alsa_eq_raw(db))?;
                self.state.eq_preamp_db = db;
            }
            ControlOp::EqBandDb(idx, db) => {
                let name = ctl_names::EQ_BANDS
                    .get(idx)
                    .ok_or_else(|| format!("Invalid EQ band {idx}"))?;
                self.write_int(name, db_to_alsa_eq_raw(db))?;
                self.state.eq_bands_db[idx] = db;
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
                self.write_enum(ctl_names::INPUT_SOURCE, v)?;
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
                self.write_enum(ctl_names::MIC_BOOST, v)?;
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
            ControlOp::WuhVol(v) => {
                self.write_int(ctl_names::WUH_VOL, v)?;
                self.state.wuh_vol = v;
            }
            ControlOp::WuhMute(v) => {
                self.write_bool(ctl_names::WUH_SW, v)?;
                self.state.wuh_unmuted = v;
            }
        }
        Ok(())
    }

    fn apply_profile(&mut self, profile: &SbxProfile) -> Result<(), String> {
        self.apply(ControlOp::OutFxEnable(profile.out_fx_enabled))?;
        self.apply(ControlOp::SurroundOn(profile.surround_on))?;
        self.apply(ControlOp::SurroundLevel(profile.surround_level))?;
        self.apply(ControlOp::CrystalizerOn(profile.crystalizer_on))?;
        self.apply(ControlOp::CrystalizerLevel(profile.crystalizer_level))?;
        self.apply(ControlOp::XBassOn(profile.xbass_on))?;
        self.apply(ControlOp::XBassLevel(profile.xbass_level))?;
        self.apply(ControlOp::XBassXover(profile.xbass_xover_step))?;
        self.apply(ControlOp::SmartVolOn(profile.smart_vol_on))?;
        self.apply(ControlOp::SmartVolLevel(profile.smart_vol_level))?;
        self.apply(ControlOp::SmartVolMode(profile.smart_vol_mode))?;
        self.apply(ControlOp::DialogPlusOn(profile.dialog_plus_on))?;
        self.apply(ControlOp::DialogPlusLevel(profile.dialog_plus_level))?;
        self.apply(ControlOp::EqOn(profile.eq_on))?;
        if self.state.caps.has_eq_preamp {
            self.apply(ControlOp::EqPreampDb(profile.eq_preamp_db))?;
        }
        for (i, &db) in profile.eq_bands_db.iter().enumerate() {
            self.apply(ControlOp::EqBandDb(i, db))?;
        }
        Ok(())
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

fn make_elem_id(iface: ElemIface, name: &str) -> ElemId {
    let mut id = ElemId::new(iface);
    if let Ok(cname) = CString::new(name) {
        id.set_name(&cname);
    }
    id
}

fn make_mixer_id(name: &str) -> ElemId {
    make_elem_id(ElemIface::Mixer, name)
}

fn read_sysfs_hex(card_idx: i32, attr: &str) -> Option<u32> {
    let path = format!("/sys/class/sound/card{card_idx}/device/{attr}");
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim().trim_start_matches("0x").trim_start_matches("0X");
    u32::from_str_radix(trimmed, 16).ok()
}

fn detect_card_model(card_idx: i32, card_label: &str, hctl: &HCtl) -> (CardModel, String) {
    if read_sysfs_hex(card_idx, "vendor") == Some(0x1102) {
        match read_sysfs_hex(card_idx, "subsystem_device") {
            Some(0x0081) => return (CardModel::Ae7, "Sound Blaster AE-7".to_string()),
            Some(0x0191) => return (CardModel::Ae5, "Sound BlasterX AE-5 Plus".to_string()),
            Some(0x0051) => return (CardModel::Ae5, "Sound BlasterX AE-5".to_string()),
            Some(0x0033) => return (CardModel::Sbz, "Sound Blaster ZxR".to_string()),
            Some(0x0010 | 0x0023 | 0x0027) => {
                return (CardModel::Sbz, "Sound Blaster Z / Z SE".to_string());
            }
            _ => {}
        }
    }
    let lower = card_label.to_ascii_lowercase();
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

fn find_ca0132_card(preferred: Option<&str>) -> Result<(i32, String), String> {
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

        if hay.contains("ae-7")
            || hay.contains("ae-5")
            || hay.contains("blaster z")
            || hay.contains("ca0132")
        {
            return Ok((idx, display));
        }

        if let Ok(hctl) = HCtl::from_card(&card, false) {
            if hctl.load().is_ok()
                && hctl.find_elem(&make_mixer_id(ctl_names::OUTPUT_SELECT)).is_some()
                && hctl.find_elem(&make_mixer_id(ctl_names::SURROUND_FX_SW)).is_some()
            {
                return Ok((idx, display));
            }
        }

        if read_sysfs_hex(idx, "vendor") == Some(0x1102)
            && matches!(
                read_sysfs_hex(idx, "subsystem_device"),
                Some(0x0081 | 0x0191 | 0x0051 | 0x0010 | 0x0023 | 0x0027 | 0x0033)
            )
        {
            return Ok((idx, display));
        }
    }

    Err("No Creative CA0132 / Sound Blaster ALSA card found".to_string())
}

pub struct SimulatedBackend {
    state: Ae7State,
    saved_outfx: bool,
}

impl SimulatedBackend {
    pub fn new() -> Self {
        Self::with_model(CardModel::Ae7)
    }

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
            ControlOp::SpeakerCfg(v) => s.speaker_cfg = v.min(4),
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
            ControlOp::EqOn(v) => s.eq_on = v,
            ControlOp::EqPreset(v) => {
                s.eq_preset = v.min(9);
                s.eq_bands_db = eq_preset_bands_db(s.eq_preset);
                s.eq_preamp_db = 0;
            }
            ControlOp::EqPreampDb(v) => s.eq_preamp_db = v.clamp(-24, 24),
            ControlOp::EqBandDb(i, v) => {
                if i < 10 {
                    s.eq_bands_db[i] = v.clamp(-24, 24);
                }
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
                let max_idx = if s.caps.has_front_mic { 2 } else { 1 };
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
            ControlOp::FrontVol(v) => s.front_vol = v.clamp(0, 99),
            ControlOp::FrontMute(v) => s.front_unmuted = v,
            ControlOp::SurroundChVol(v) => s.surround_ch_vol = v.clamp(0, 99),
            ControlOp::SurroundChMute(v) => s.surround_ch_unmuted = v,
            ControlOp::CenterVol(v) => s.center_vol = v.clamp(0, 99),
            ControlOp::CenterMute(v) => s.center_unmuted = v,
            ControlOp::LfeVol(v) => s.lfe_vol = v.clamp(0, 99),
            ControlOp::LfeMute(v) => s.lfe_unmuted = v,
            ControlOp::WuhVol(v) => s.wuh_vol = v.clamp(0, 99),
            ControlOp::WuhMute(v) => s.wuh_unmuted = v,
        }
        Ok(())
    }

    fn apply_profile(&mut self, profile: &SbxProfile) -> Result<(), String> {
        self.apply(ControlOp::OutFxEnable(profile.out_fx_enabled))?;
        self.apply(ControlOp::SurroundOn(profile.surround_on))?;
        self.apply(ControlOp::SurroundLevel(profile.surround_level))?;
        self.apply(ControlOp::CrystalizerOn(profile.crystalizer_on))?;
        self.apply(ControlOp::CrystalizerLevel(profile.crystalizer_level))?;
        self.apply(ControlOp::XBassOn(profile.xbass_on))?;
        self.apply(ControlOp::XBassLevel(profile.xbass_level))?;
        self.apply(ControlOp::XBassXover(profile.xbass_xover_step))?;
        self.apply(ControlOp::SmartVolOn(profile.smart_vol_on))?;
        self.apply(ControlOp::SmartVolLevel(profile.smart_vol_level))?;
        self.apply(ControlOp::SmartVolMode(profile.smart_vol_mode))?;
        self.apply(ControlOp::DialogPlusOn(profile.dialog_plus_on))?;
        self.apply(ControlOp::DialogPlusLevel(profile.dialog_plus_level))?;
        self.apply(ControlOp::EqOn(profile.eq_on))?;
        self.apply(ControlOp::EqPreampDb(profile.eq_preamp_db))?;
        for (i, &db) in profile.eq_bands_db.iter().enumerate() {
            self.apply(ControlOp::EqBandDb(i, db))?;
        }
        Ok(())
    }

    fn raw_controls(&self) -> Vec<RawControlInfo> {
        let s = &self.state;
        let mut out = vec![
            RawControlInfo { name: ctl_names::MASTER_VOL.into(), kind: "Integer x2".into(), summary: format!("{}", s.master_vol) },
            RawControlInfo { name: ctl_names::MASTER_SW.into(), kind: "Boolean x2".into(), summary: bool_str(s.master_unmuted) },
            RawControlInfo { name: ctl_names::OUTPUT_SELECT.into(), kind: "Enumerated x1".into(), summary: format!("#{}", s.output_target) },
            RawControlInfo { name: ctl_names::DIRECT_MODE.into(), kind: "Boolean x1".into(), summary: bool_str(s.direct_mode) },
        ];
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
            RawControlInfo { name: ctl_names::NR_VOL.into(), kind: "Integer x1".into(), summary: format!("{}", s.nr_level) },
            RawControlInfo { name: ctl_names::VOICEFX_PRESET.into(), kind: "Enumerated x1".into(), summary: format!("#{}", s.voicefx_preset) },
        ]);
        out
    }
}

fn bool_str(v: bool) -> String {
    if v { "ON" } else { "OFF" }.to_string()
}
