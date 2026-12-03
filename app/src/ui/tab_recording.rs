// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! GTK4 Recording, Input Routing, Mic Boost, and CrystalVoice DSP tab.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, DropDown, Grid, Label, Orientation, Scale, ScrolledWindow, StringList, Switch,
};

use crate::alsa_backend::ControlOp;
use crate::i18n::text;
use crate::model::{Ae7State, DriverFamily, MIC_BOOST_STEPS, VOICEFX_PRESETS};
use crate::settings::Lang;
use crate::ui::tab_sbx::make_fx_slider_row;

/// Widget references returned by [`build_recording_tab`] for syncing and localization.
#[derive(Clone)]
pub struct RecordingTabRefs {
    title: Label,
    sub: Label,
    infx_lbl: Label,
    infx_sw: Switch,
    rec_banner: Label,

    lbl_src: Label,
    lbl_boost: Label,
    lbl_mute: Label,
    vol_title: Label,
    input_dd: DropDown,
    input_cache: Rc<RefCell<Vec<String>>>,
    cap_unmute_sw: Switch,
    cap_vol_scale: Scale,
    cap_vol_lbl: Label,
    boost_dd: DropDown,

    nr_lbl: Label,
    nr_desc: Label,
    nr_sw: Switch,
    nr_scale: Scale,

    svm_lbl: Label,
    svm_desc: Label,
    svm_sw: Switch,
    svm_scale: Scale,

    vf_lbl: Label,
    vf_desc: Label,
    vf_sw: Switch,
    vf_scale: Scale,

    aec_lbl: Label,
    aec_sw: Switch,
    aec_hint: Label,
    morph_lbl: Label,
    voicefx_dd: DropDown,
}

/// Constructs the microphone capture, boost, and CrystalVoice processing tab.
pub fn build_recording_tab(
    dispatch: Rc<dyn Fn(ControlOp)>,
    syncing: Rc<RefCell<bool>>,
) -> (ScrolledWindow, RecordingTabRefs) {
    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(16);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // Header + CrystalVoice master switch
    let header = GtkBox::new(Orientation::Horizontal, 12);
    header.add_css_class("sbx-card");
    header.add_css_class("sbx-hero-card");

    let title_box = GtkBox::new(Orientation::Vertical, 3);
    title_box.set_hexpand(true);
    let title = Label::new(None);
    title.set_halign(gtk4::Align::Start);
    title.add_css_class("sbx-section-title");
    let sub = Label::new(None);
    sub.set_halign(gtk4::Align::Start);
    sub.set_wrap(true);
    sub.add_css_class("sbx-muted");
    title_box.append(&title);
    title_box.append(&sub);

    let infx_lbl = Label::new(None);
    infx_lbl.add_css_class("sbx-label-strong");
    let infx_sw = Switch::new();
    infx_sw.set_valign(gtk4::Align::Center);
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        infx_sw.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(ControlOp::InFxEnable(active));
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    header.append(&title_box);
    header.append(&infx_lbl);
    header.append(&infx_sw);
    root.append(&header);

    let rec_banner = Label::new(None);
    rec_banner.set_halign(gtk4::Align::Start);
    rec_banner.set_wrap(true);
    rec_banner.add_css_class("sbx-banner-warn");
    rec_banner.set_visible(false);
    root.append(&rec_banner);

    // Input Source, Capture Volume & Boost
    let mic_card = GtkBox::new(Orientation::Vertical, 10);
    mic_card.add_css_class("sbx-card");

    let grid = Grid::builder()
        .row_spacing(10)
        .column_spacing(16)
        .build();

    let input_dd = DropDown::new(Some(StringList::new(&["Microphone"])), gtk4::Expression::NONE);
    let boost_dd = DropDown::new(Some(StringList::new(&MIC_BOOST_STEPS)), gtk4::Expression::NONE);
    let cap_unmute_sw = Switch::new();
    cap_unmute_sw.set_halign(gtk4::Align::Start);

    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        input_dd.connect_selected_notify(move |dd| {
            if !*syncing.borrow() {
                dispatch(ControlOp::InputSource(dd.selected() as usize));
            }
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        boost_dd.connect_selected_notify(move |dd| {
            if !*syncing.borrow() {
                dispatch(ControlOp::MicBoost(dd.selected() as usize));
            }
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        cap_unmute_sw.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(ControlOp::CaptureMute(active));
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    let lbl_src = Label::new(None);
    lbl_src.set_halign(gtk4::Align::Start);
    lbl_src.set_hexpand(true);
    let lbl_boost = Label::new(None);
    lbl_boost.set_halign(gtk4::Align::Start);
    let lbl_mute = Label::new(None);
    lbl_mute.set_halign(gtk4::Align::Start);

    grid.attach(&lbl_src, 0, 0, 1, 1);
    grid.attach(&input_dd, 1, 0, 1, 1);
    grid.attach(&lbl_boost, 0, 1, 1, 1);
    grid.attach(&boost_dd, 1, 1, 1, 1);
    grid.attach(&lbl_mute, 0, 2, 1, 1);
    grid.attach(&cap_unmute_sw, 1, 2, 1, 1);
    mic_card.append(&grid);

    let vol_row = GtkBox::new(Orientation::Horizontal, 10);
    let vol_title = Label::new(None);
    vol_title.set_width_chars(20);
    vol_title.set_halign(gtk4::Align::Start);
    let cap_vol_scale = Scale::with_range(Orientation::Horizontal, 0.0, 99.0, 1.0);
    cap_vol_scale.set_hexpand(true);
    let cap_vol_lbl = Label::new(Some("80"));
    cap_vol_lbl.set_width_chars(6);
    cap_vol_lbl.add_css_class("sbx-value");
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let cap_vol_lbl = cap_vol_lbl.clone();
        cap_vol_scale.connect_value_changed(move |sc| {
            let v = sc.value().round() as i64;
            cap_vol_lbl.set_text(&format!("{v}"));
            if !*syncing.borrow() {
                dispatch(ControlOp::CaptureVol(v));
            }
        });
    }
    vol_row.append(&vol_title);
    vol_row.append(&cap_vol_scale);
    vol_row.append(&cap_vol_lbl);
    mic_card.append(&vol_row);
    root.append(&mic_card);

    // Noise Reduction
    let (nr_card, nr_lbl, nr_desc, nr_sw, nr_scale, _) = make_fx_slider_row(
        0.0,
        100.0,
        1.0,
        "%",
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |on| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::NrOn(on));
                }
            }
        },
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |v| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::NrLevel(v as i64));
                }
            }
        },
    );
    root.append(&nr_card);

    // Mic Smart Volume
    let (svm_card, svm_lbl, svm_desc, svm_sw, svm_scale, _) = make_fx_slider_row(
        0.0,
        100.0,
        1.0,
        "%",
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |on| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::MicSvmOn(on));
                }
            }
        },
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |v| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::MicSvmLevel(v as i64));
                }
            }
        },
    );
    root.append(&svm_card);

    // Voice Focus (20..180 deg)
    let (vf_card, vf_lbl, vf_desc, vf_sw, vf_scale, _) = make_fx_slider_row(
        20.0,
        180.0,
        1.0,
        "deg",
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |on| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::VoiceFocusOn(on));
                }
            }
        },
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |v| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::VoiceFocusAngle(v as i64));
                }
            }
        },
    );
    root.append(&vf_card);

    // Acoustic Echo Cancellation & VoiceFX Morphing
    let vfx_card = GtkBox::new(Orientation::Vertical, 10);
    vfx_card.add_css_class("sbx-card");

    let aec_row = GtkBox::new(Orientation::Horizontal, 10);
    let aec_col = GtkBox::new(Orientation::Vertical, 2);
    aec_col.set_hexpand(true);
    let aec_lbl = Label::new(None);
    aec_lbl.set_halign(gtk4::Align::Start);
    aec_lbl.add_css_class("sbx-card-title");
    let aec_hint = Label::new(None);
    aec_hint.set_halign(gtk4::Align::Start);
    aec_hint.set_wrap(true);
    aec_hint.add_css_class("sbx-muted");
    aec_col.append(&aec_lbl);
    aec_col.append(&aec_hint);
    let aec_sw = Switch::new();
    aec_sw.set_valign(gtk4::Align::Center);
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        aec_sw.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(ControlOp::EchoCancelOn(active));
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    aec_row.append(&aec_col);
    aec_row.append(&aec_sw);
    vfx_card.append(&aec_row);

    let morph_row = GtkBox::new(Orientation::Horizontal, 10);
    let morph_lbl = Label::new(None);
    morph_lbl.set_halign(gtk4::Align::Start);
    morph_lbl.set_hexpand(true);
    morph_lbl.add_css_class("sbx-card-title");
    let voicefx_dd = DropDown::new(
        Some(StringList::new(&VOICEFX_PRESETS)),
        gtk4::Expression::NONE,
    );
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        voicefx_dd.connect_selected_notify(move |dd| {
            if !*syncing.borrow() {
                dispatch(ControlOp::VoiceFxPreset(dd.selected() as usize));
            }
        });
    }
    morph_row.append(&morph_lbl);
    morph_row.append(&voicefx_dd);
    vfx_card.append(&morph_row);
    root.append(&vfx_card);

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&root)
        .build();

    let refs = RecordingTabRefs {
        title,
        sub,
        infx_lbl,
        infx_sw,
        rec_banner,
        lbl_src,
        lbl_boost,
        lbl_mute,
        vol_title,
        input_dd,
        input_cache: Rc::new(RefCell::new(Vec::new())),
        cap_unmute_sw,
        cap_vol_scale,
        cap_vol_lbl,
        boost_dd,
        nr_lbl,
        nr_desc,
        nr_sw,
        nr_scale,
        svm_lbl,
        svm_desc,
        svm_sw,
        svm_scale,
        vf_lbl,
        vf_desc,
        vf_sw,
        vf_scale,
        aec_lbl,
        aec_sw,
        aec_hint,
        morph_lbl,
        voicefx_dd,
    };
    (scroller, refs)
}

impl RecordingTabRefs {
    /// Updates capability warning banners and dynamically populates available capture inputs.
    fn sync_banner_and_inputs(&self, s: &Ae7State, lang: Lang) {
        let t = text(lang);
        // Surface an explicit explanation banner when AE-9 capture is safety-locked or CrystalVoice APOs are absent.
        if !s.caps.has_capture {
            self.rec_banner.set_text(t.rec_ae9_disabled_banner);
            self.rec_banner.set_visible(true);
        } else if !s.caps.has_crystalvoice {
            self.rec_banner.set_text(t.rec_no_cv_banner);
            self.rec_banner.set_visible(true);
        } else {
            self.rec_banner.set_visible(false);
        }

        // Non-CA0132 codecs (Realtek/USB) supply ALSA capture enum names dynamically; CA0132 uses 2 or 3 localized inputs.
        let items: Vec<&str> = if !s.input_source_options.is_empty() {
            s.input_source_options.iter().map(String::as_str).collect()
        } else {
            let input_count = if s.caps.has_front_mic { 3 } else { 2 };
            t.input_sources[..input_count].to_vec()
        };
        super::sync_dropdown_options(&self.input_dd, &self.input_cache, &items, s.input_source);
        self.input_dd
            .set_sensitive(s.caps.has_capture && !items.is_empty());
    }

    /// Applies localized CrystalVoice headings, capture labels, and input source options.
    pub fn apply_lang(&self, lang: Lang, s: &Ae7State) {
        let t = text(lang);
        self.title.set_text(t.rec_title);
        self.sub.set_text(t.rec_desc);
        self.infx_lbl.set_text(t.rec_crystalvoice);
        self.lbl_src.set_text(t.rec_input_src);
        self.lbl_boost.set_text(t.rec_mic_boost);
        self.lbl_mute.set_text(t.rec_capture_en);
        self.vol_title.set_text(t.rec_capture_vol);
        self.sync_banner_and_inputs(s, lang);

        self.nr_lbl.set_text(t.rec_nr);
        self.nr_desc.set_text(t.rec_nr_desc);
        self.svm_lbl.set_text(t.rec_svm);
        self.svm_desc.set_text(t.rec_svm_desc);
        self.vf_lbl.set_text(t.rec_vf);
        self.vf_desc.set_text(t.rec_vf_desc);
        self.aec_lbl.set_text(t.rec_aec);
        self.aec_hint.set_text(if s.caps.has_echo_cancel {
            t.rec_aec_ok
        } else {
            t.rec_aec_disabled
        });
        self.morph_lbl.set_text(t.rec_voicefx);
    }

    /// Syncs capture controls, CrystalVoice switches/sliders, VoiceFX selection, and AE-9 lock gates.
    pub fn sync(&self, s: &Ae7State, lang: Lang) {
        let t = text(lang);
        let cap_ok = s.caps.has_capture;
        let cv_ok = s.caps.has_crystalvoice;

        self.sync_banner_and_inputs(s, lang);
        self.boost_dd
            .set_sensitive(cap_ok && s.driver_family != DriverFamily::UsbAudio);
        self.boost_dd.set_selected(s.mic_boost as u32);
        self.cap_unmute_sw.set_sensitive(cap_ok);
        self.cap_unmute_sw.set_active(s.capture_unmuted);
        self.cap_vol_scale.set_sensitive(cap_ok);
        self.cap_vol_scale
            .set_range(0.0, s.capture_vol_max.max(1) as f64);
        self.cap_vol_scale.set_value(s.capture_vol as f64);
        self.cap_vol_lbl.set_text(&format!("{}", s.capture_vol));

        self.infx_sw.set_sensitive(cv_ok);
        self.infx_sw.set_active(s.in_fx_enabled);
        self.nr_sw.set_sensitive(cv_ok);
        self.nr_sw.set_active(s.nr_on);
        self.nr_scale.set_sensitive(cv_ok && s.caps.has_nr_level);
        self.nr_scale.set_value(s.nr_level as f64);
        self.svm_sw.set_sensitive(cv_ok);
        self.svm_sw.set_active(s.mic_svm_on);
        self.svm_scale.set_sensitive(cv_ok);
        self.svm_scale.set_value(s.mic_svm_level as f64);
        self.vf_sw.set_sensitive(cv_ok);
        self.vf_sw.set_active(s.voice_focus_on);
        self.vf_scale.set_sensitive(cv_ok);
        self.vf_scale.set_value(s.voice_focus_angle as f64);
        self.aec_sw.set_sensitive(cv_ok && s.caps.has_echo_cancel);
        self.aec_sw.set_active(s.echo_cancel_on);
        self.aec_hint.set_visible(cv_ok);
        self.aec_hint.set_text(if s.caps.has_echo_cancel {
            t.rec_aec_ok
        } else {
            t.rec_aec_disabled
        });
        self.voicefx_dd.set_sensitive(cv_ok);
        self.voicefx_dd.set_selected(s.voicefx_preset as u32);
    }
}
