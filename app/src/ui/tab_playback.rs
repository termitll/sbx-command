// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! GTK4 Playback, Output Routing, DAC Filter, AE-5 LED Strip, and Speaker Calibration tab.

use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, DropDown, FlowBox, Grid, Label, Orientation, Scale, ScrolledWindow,
    StringList, Switch,
};

/// Preset RGB color triples rendered as one-click palette buttons on AE-5 / AE-5 Plus cards.
const LED_PRESET_COLORS: [(u8, u8, u8); 6] = [
    (255, 30, 38),
    (0, 229, 255),
    (0, 220, 120),
    (255, 170, 0),
    (255, 255, 255),
    (0, 0, 0),
];

use crate::alsa_backend::ControlOp;
use crate::i18n::text;
use crate::model::{Ae7State, SPEAKER_CONFIGS};
use crate::settings::Lang;
use crate::ui::sync_dropdown_options;

/// Widget references returned by [`build_playback_tab`] for syncing and localization.
#[derive(Clone)]
pub struct PlaybackTabRefs {
    hdr: Label,
    lbl_output: Label,
    lbl_auto_detect: Label,
    lbl_direct_mode: Label,
    lbl_hp_gain: Label,
    lbl_dac_filter: Label,
    output_dd: DropDown,
    output_cache: Rc<RefCell<Vec<String>>>,
    auto_detect_sw: Switch,
    direct_mode_sw: Switch,
    hp_gain_dd: DropDown,
    hp_gain_cache: Rc<RefCell<Vec<String>>>,
    filter_dd: DropDown,
    filter_cache: Rc<RefCell<Vec<String>>>,
    dac_hint: Label,
    test_btn: Button,
    test_status: Label,

    led_card: GtkBox,
    led_hdr: Label,
    led_hint: Label,
    led_count_lbl: Label,
    led_count_scale: Scale,
    led_count_val: Label,
    led_color_lbl: Label,
    led_hex_lbl: Label,
    led_preset_btns: Vec<Button>,
    led_r_scale: Scale,
    led_g_scale: Scale,
    led_b_scale: Scale,

    spk_hdr: Label,
    lbl_spk_cfg: Label,
    lbl_full_front: Label,
    lbl_full_rear: Label,
    lbl_bass_redir: Label,
    xover_lbl: Label,
    sub_lbl: Label,
    spk_cfg_dd: DropDown,
    spk_cfg_cache: Rc<RefCell<Vec<String>>>,
    full_front_sw: Switch,
    full_rear_sw: Switch,
    bass_redir_sw: Switch,
    bass_xover_scale: Scale,
    bass_xover_val: Label,
    sub_gain_scale: Scale,
    sub_gain_val: Label,

    cal_hdr: Label,
    cal_col_ch: Label,
    cal_col_gain: Label,
    cal_col_delay: Label,
    cal_ch_labels: Vec<Label>,
    cal_vol_scales: Vec<Scale>,
    cal_delay_scales: Vec<Scale>,
    cal_hint: Label,
}

/// Constructs the Playback, DAC/HP gain, AE-5 RGB LED, speaker layout, and calibration tab.
pub fn build_playback_tab(
    dispatch: Rc<dyn Fn(ControlOp)>,
    state_ref: Rc<RefCell<Ae7State>>,
    lang_ref: Rc<RefCell<Lang>>,
    syncing: Rc<RefCell<bool>>,
) -> (ScrolledWindow, PlaybackTabRefs) {
    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(16);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // Output Routing + Direct Mode + DAC card
    let routing_card = GtkBox::new(Orientation::Vertical, 10);
    routing_card.add_css_class("sbx-card");
    routing_card.add_css_class("sbx-hero-card");
    let hdr = Label::new(None);
    hdr.set_halign(gtk4::Align::Start);
    hdr.add_css_class("sbx-section-title");
    routing_card.append(&hdr);

    let grid = Grid::builder()
        .row_spacing(10)
        .column_spacing(16)
        .build();

    let output_dd = DropDown::new(Some(StringList::new(&["Speakers"])), gtk4::Expression::NONE);
    let auto_detect_sw = Switch::new();
    auto_detect_sw.set_halign(gtk4::Align::Start);
    let direct_mode_sw = Switch::new();
    direct_mode_sw.set_halign(gtk4::Align::Start);
    let hp_gain_dd = DropDown::new(Some(StringList::new(&["Low"])), gtk4::Expression::NONE);
    let filter_dd = DropDown::new(Some(StringList::new(&["Slow Roll Off"])), gtk4::Expression::NONE);

    let lbl_output = add_grid_row(&grid, 0, &output_dd);
    let lbl_auto_detect = add_grid_row(&grid, 1, &auto_detect_sw);
    let lbl_direct_mode = add_grid_row(&grid, 2, &direct_mode_sw);
    let lbl_hp_gain = add_grid_row(&grid, 3, &hp_gain_dd);
    let lbl_dac_filter = add_grid_row(&grid, 4, &filter_dd);
    routing_card.append(&grid);

    let dac_hint = Label::new(None);
    dac_hint.set_halign(gtk4::Align::Start);
    dac_hint.set_wrap(true);
    dac_hint.add_css_class("sbx-muted");
    routing_card.append(&dac_hint);

    let test_row = GtkBox::new(Orientation::Horizontal, 10);
    let test_btn = Button::new();
    test_btn.add_css_class("sbx-accent-btn");
    let test_status = Label::new(Some(""));
    test_status.add_css_class("sbx-muted");
    {
        let state_ref = state_ref.clone();
        let lang_ref = lang_ref.clone();
        let test_status = test_status.clone();
        test_btn.connect_clicked(move |_| {
            let st = state_ref.borrow().clone();
            let t = text(*lang_ref.borrow());
            if st.is_demo {
                test_status.set_text(t.pb_test_demo);
                return;
            }
            let card_idx = st.card_index.unwrap_or(0);
            let dev = format!("plughw:{card_idx},0");
            match Command::new("speaker-test")
                .args(["-D", &dev, "-c", "2", "-l", "1", "-t", "wav"])
                .spawn()
            {
                Ok(_) => test_status.set_text(&format!("{} {dev}...", t.pb_test_playing)),
                Err(e) => test_status.set_text(&format!("speaker-test failed: {e}")),
            }
        });
    }
    test_row.append(&test_btn);
    test_row.append(&test_status);
    routing_card.append(&test_row);
    root.append(&routing_card);

    // AE-5 / AE-5 Plus RGB LED Strip (shown dynamically when card exposes LED Strip kcontrols)
    let led_card = GtkBox::new(Orientation::Vertical, 10);
    led_card.add_css_class("sbx-card");
    let led_hdr = Label::new(None);
    led_hdr.set_halign(gtk4::Align::Start);
    led_hdr.add_css_class("sbx-card-title");
    let led_hint = Label::new(None);
    led_hint.set_halign(gtk4::Align::Start);
    led_hint.set_wrap(true);
    led_hint.add_css_class("sbx-muted");
    led_card.append(&led_hdr);
    led_card.append(&led_hint);

    let led_presets_flow = FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .min_children_per_line(3)
        .max_children_per_line(6)
        .row_spacing(6)
        .column_spacing(6)
        .build();
    let mut led_preset_btns = Vec::new();
    for &(r, g, b) in &LED_PRESET_COLORS {
        let btn = Button::with_label("");
        let dispatch = dispatch.clone();
        btn.connect_clicked(move |_| dispatch(ControlOp::LedStripColor(r, g, b)));
        led_presets_flow.insert(&btn, -1);
        led_preset_btns.push(btn);
    }
    led_card.append(&led_presets_flow);

    let led_count_row = GtkBox::new(Orientation::Horizontal, 10);
    let led_count_lbl = Label::new(None);
    led_count_lbl.set_width_chars(24);
    led_count_lbl.set_halign(gtk4::Align::Start);
    let led_count_scale = Scale::with_range(Orientation::Horizontal, 1.0, 100.0, 1.0);
    led_count_scale.set_hexpand(true);
    let led_count_val = Label::new(Some("20/100"));
    led_count_val.set_width_chars(8);
    led_count_val.add_css_class("sbx-value");
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let led_count_val = led_count_val.clone();
        led_count_scale.connect_value_changed(move |sc| {
            let count = sc.value().round() as i64;
            led_count_val.set_text(&format!("{count}/100"));
            if !*syncing.borrow() {
                dispatch(ControlOp::LedStripCount(count));
            }
        });
    }
    led_count_row.append(&led_count_lbl);
    led_count_row.append(&led_count_scale);
    led_count_row.append(&led_count_val);
    led_card.append(&led_count_row);

    let led_color_hdr = GtkBox::new(Orientation::Horizontal, 10);
    let led_color_lbl = Label::new(None);
    led_color_lbl.set_hexpand(true);
    led_color_lbl.set_halign(gtk4::Align::Start);
    let led_hex_lbl = Label::new(Some("#FF1E26"));
    led_hex_lbl.add_css_class("sbx-value");
    led_color_hdr.append(&led_color_lbl);
    led_color_hdr.append(&led_hex_lbl);
    led_card.append(&led_color_hdr);

    let led_r_scale = make_led_rgb_scale(&led_card, "R");
    let led_g_scale = make_led_rgb_scale(&led_card, "G");
    let led_b_scale = make_led_rgb_scale(&led_card, "B");
    for sc in [&led_r_scale, &led_g_scale, &led_b_scale] {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let rs = led_r_scale.clone();
        let gs = led_g_scale.clone();
        let bs = led_b_scale.clone();
        let hex = led_hex_lbl.clone();
        sc.connect_value_changed(move |_| {
            let r = rs.value().round().clamp(0.0, 255.0) as u8;
            let g = gs.value().round().clamp(0.0, 255.0) as u8;
            let b = bs.value().round().clamp(0.0, 255.0) as u8;
            hex.set_text(&format!("#{r:02X}{g:02X}{b:02X}"));
            if !*syncing.borrow() {
                dispatch(ControlOp::LedStripColor(r, g, b));
            }
        });
    }
    root.append(&led_card);

    // Speaker Configuration & Bass Redirection
    let spk_card = GtkBox::new(Orientation::Vertical, 10);
    spk_card.add_css_class("sbx-card");
    let spk_hdr = Label::new(None);
    spk_hdr.set_halign(gtk4::Align::Start);
    spk_hdr.add_css_class("sbx-card-title");
    spk_card.append(&spk_hdr);

    let spk_grid = Grid::builder()
        .row_spacing(10)
        .column_spacing(16)
        .build();
    let spk_cfg_dd = DropDown::new(Some(StringList::new(&SPEAKER_CONFIGS)), gtk4::Expression::NONE);
    let full_front_sw = Switch::new();
    full_front_sw.set_halign(gtk4::Align::Start);
    let full_rear_sw = Switch::new();
    full_rear_sw.set_halign(gtk4::Align::Start);
    let bass_redir_sw = Switch::new();
    bass_redir_sw.set_halign(gtk4::Align::Start);

    let lbl_spk_cfg = add_grid_row(&spk_grid, 0, &spk_cfg_dd);
    let lbl_full_front = add_grid_row(&spk_grid, 1, &full_front_sw);
    let lbl_full_rear = add_grid_row(&spk_grid, 2, &full_rear_sw);
    let lbl_bass_redir = add_grid_row(&spk_grid, 3, &bass_redir_sw);
    spk_card.append(&spk_grid);

    // Crossover + Sub Gain sliders
    let xover_row = GtkBox::new(Orientation::Horizontal, 10);
    let xover_lbl = Label::new(None);
    xover_lbl.set_width_chars(24);
    xover_lbl.set_halign(gtk4::Align::Start);
    let bass_xover_scale = Scale::with_range(Orientation::Horizontal, 1.0, 100.0, 1.0);
    bass_xover_scale.set_hexpand(true);
    let bass_xover_val = Label::new(Some("80 Hz"));
    bass_xover_val.set_width_chars(8);
    bass_xover_val.add_css_class("sbx-value");
    xover_row.append(&xover_lbl);
    xover_row.append(&bass_xover_scale);
    xover_row.append(&bass_xover_val);
    spk_card.append(&xover_row);

    let sub_row = GtkBox::new(Orientation::Horizontal, 10);
    let sub_lbl = Label::new(None);
    sub_lbl.set_width_chars(24);
    sub_lbl.set_halign(gtk4::Align::Start);
    let sub_gain_scale = Scale::with_range(Orientation::Horizontal, -24.0, 24.0, 1.0);
    sub_gain_scale.set_hexpand(true);
    let sub_gain_val = Label::new(Some("0 dB"));
    sub_gain_val.set_width_chars(8);
    sub_gain_val.add_css_class("sbx-value");
    sub_row.append(&sub_lbl);
    sub_row.append(&sub_gain_scale);
    sub_row.append(&sub_gain_val);
    spk_card.append(&sub_row);
    root.append(&spk_card);

    // Speaker Calibration (Level & Delay per channel)
    let cal_card = GtkBox::new(Orientation::Vertical, 10);
    cal_card.add_css_class("sbx-card");
    let cal_hdr = Label::new(None);
    cal_hdr.set_halign(gtk4::Align::Start);
    cal_hdr.add_css_class("sbx-card-title");
    let cal_hint = Label::new(None);
    cal_hint.set_halign(gtk4::Align::Start);
    cal_hint.add_css_class("sbx-muted");
    cal_card.append(&cal_hdr);
    cal_card.append(&cal_hint);

    let cal_grid = Grid::builder()
        .row_spacing(8)
        .column_spacing(12)
        .build();
    let cal_col_ch = header_lbl();
    let cal_col_gain = header_lbl();
    let cal_col_delay = header_lbl();
    cal_grid.attach(&cal_col_ch, 0, 0, 1, 1);
    cal_grid.attach(&cal_col_gain, 1, 0, 1, 1);
    cal_grid.attach(&cal_col_delay, 2, 0, 1, 1);

    let mut cal_ch_labels = Vec::with_capacity(6);
    let mut cal_vol_scales = Vec::with_capacity(6);
    let mut cal_delay_scales = Vec::with_capacity(6);
    for idx in 0..6 {
        let ch_lbl = Label::new(None);
        ch_lbl.set_halign(gtk4::Align::Start);
        ch_lbl.set_width_chars(12);

        let v_scale = Scale::with_range(Orientation::Horizontal, -24.0, 24.0, 1.0);
        v_scale.set_draw_value(true);
        v_scale.set_hexpand(true);
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            v_scale.connect_value_changed(move |sc| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::SpkCalVolDb(idx, sc.value().round() as i64));
                }
            });
        }

        let d_scale = Scale::with_range(Orientation::Horizontal, 0.0, 25.0, 1.0);
        d_scale.set_draw_value(true);
        d_scale.set_hexpand(true);
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            d_scale.connect_value_changed(move |sc| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::SpkCalDelayMs(idx, sc.value().round() as i64));
                }
            });
        }

        cal_grid.attach(&ch_lbl, 0, (idx + 1) as i32, 1, 1);
        cal_grid.attach(&v_scale, 1, (idx + 1) as i32, 1, 1);
        cal_grid.attach(&d_scale, 2, (idx + 1) as i32, 1, 1);
        cal_ch_labels.push(ch_lbl);
        cal_vol_scales.push(v_scale);
        cal_delay_scales.push(d_scale);
    }
    cal_card.append(&cal_grid);
    root.append(&cal_card);

    // Wire signals
    wire_dd(&output_dd, &dispatch, &syncing, ControlOp::OutputTarget);
    wire_sw(&auto_detect_sw, &dispatch, &syncing, ControlOp::HpAutoDetect);
    wire_sw(&direct_mode_sw, &dispatch, &syncing, ControlOp::DirectMode);
    wire_dd(&hp_gain_dd, &dispatch, &syncing, ControlOp::HeadphoneGain);
    wire_dd(&filter_dd, &dispatch, &syncing, ControlOp::SoundFilter);
    wire_dd(&spk_cfg_dd, &dispatch, &syncing, ControlOp::SpeakerCfg);
    wire_sw(&full_front_sw, &dispatch, &syncing, ControlOp::FullRangeFront);
    wire_sw(&full_rear_sw, &dispatch, &syncing, ControlOp::FullRangeRear);
    wire_sw(&bass_redir_sw, &dispatch, &syncing, ControlOp::BassRedirection);

    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let bass_xover_val = bass_xover_val.clone();
        bass_xover_scale.connect_value_changed(move |sc| {
            let step = sc.value().round() as i64;
            bass_xover_val.set_text(&format!("{} Hz", step * 10));
            if !*syncing.borrow() {
                dispatch(ControlOp::BassRedirectionXover(step));
            }
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let sub_gain_val = sub_gain_val.clone();
        sub_gain_scale.connect_value_changed(move |sc| {
            let db = sc.value().round() as i64;
            sub_gain_val.set_text(&format!("{db:+} dB"));
            if !*syncing.borrow() {
                dispatch(ControlOp::BassRedirectionSubGainDb(db));
            }
        });
    }

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&root)
        .build();

    let refs = PlaybackTabRefs {
        hdr,
        lbl_output,
        lbl_auto_detect,
        lbl_direct_mode,
        lbl_hp_gain,
        lbl_dac_filter,
        output_dd,
        output_cache: Rc::new(RefCell::new(vec!["Speakers".to_string()])),
        auto_detect_sw,
        direct_mode_sw,
        hp_gain_dd,
        hp_gain_cache: Rc::new(RefCell::new(vec!["Normal".to_string()])),
        filter_dd,
        filter_cache: Rc::new(RefCell::new(vec!["Fast".to_string()])),
        dac_hint,
        test_btn,
        test_status,
        led_card,
        led_hdr,
        led_hint,
        led_count_lbl,
        led_count_scale,
        led_count_val,
        led_color_lbl,
        led_hex_lbl,
        led_preset_btns,
        led_r_scale,
        led_g_scale,
        led_b_scale,
        spk_hdr,
        lbl_spk_cfg,
        lbl_full_front,
        lbl_full_rear,
        lbl_bass_redir,
        xover_lbl,
        sub_lbl,
        spk_cfg_dd,
        spk_cfg_cache: Rc::new(RefCell::new(Vec::new())),
        full_front_sw,
        full_rear_sw,
        bass_redir_sw,
        bass_xover_scale,
        bass_xover_val,
        sub_gain_scale,
        sub_gain_val,
        cal_hdr,
        cal_col_ch,
        cal_col_gain,
        cal_col_delay,
        cal_ch_labels,
        cal_vol_scales,
        cal_delay_scales,
        cal_hint,
    };
    (scroller, refs)
}

impl PlaybackTabRefs {
    /// Applies localized labels and refreshes output, headphone gain, and filter dropdown items.
    pub fn apply_lang(&self, lang: Lang, s: &Ae7State) {
        let t = text(lang);
        self.hdr.set_text(t.pb_title);
        self.lbl_output.set_text(t.pb_active_output);
        self.lbl_auto_detect.set_text(t.pb_auto_detect);
        self.lbl_direct_mode.set_text(t.pb_direct_mode);
        self.lbl_hp_gain.set_text(t.pb_hp_gain);
        self.lbl_dac_filter.set_text(t.pb_dac_filter);
        self.dac_hint.set_text(t.pb_dac_missing);
        self.dac_hint
            .set_visible(s.caps.has_sbx_dsp && !s.caps.has_hp_gain && !s.caps.has_sound_filter);
        self.test_btn.set_label(t.pb_test_btn);
        self.test_status.set_text("");

        self.led_hdr.set_text(t.pb_led_title);
        self.led_hint.set_text(t.pb_led_hint);
        self.led_count_lbl.set_text(t.pb_led_count);
        self.led_color_lbl.set_text(t.pb_led_color);
        for (idx, btn) in self.led_preset_btns.iter().enumerate() {
            btn.set_label(t.pb_led_presets[idx]);
        }

        sync_dropdown_options(
            &self.output_dd,
            &self.output_cache,
            &t.output_targets,
            s.output_target,
        );
        sync_dropdown_options(
            &self.hp_gain_dd,
            &self.hp_gain_cache,
            &t.hp_gains,
            s.headphone_gain,
        );
        sync_dropdown_options(
            &self.filter_dd,
            &self.filter_cache,
            &t.dac_filters,
            s.sound_filter,
        );

        self.spk_hdr.set_text(t.pb_spk_title);
        self.lbl_spk_cfg.set_text(t.pb_spk_cfg);
        self.lbl_full_front.set_text(t.pb_full_front);
        self.lbl_full_rear.set_text(t.pb_full_rear);
        self.lbl_bass_redir.set_text(t.pb_bass_redir);
        self.xover_lbl.set_text(t.pb_bass_xover);
        self.sub_lbl.set_text(t.pb_sub_gain);

        self.cal_hdr.set_text(t.pb_cal_title);
        self.cal_col_ch.set_text(t.pb_cal_ch);
        self.cal_col_gain.set_text(t.pb_cal_gain);
        self.cal_col_delay.set_text(t.pb_cal_delay);
        for (idx, lbl) in self.cal_ch_labels.iter().enumerate() {
            lbl.set_text(t.pb_cal_channels[idx]);
        }
        self.cal_hint.set_text(if s.caps.has_spk_calibration {
            t.pb_cal_ok
        } else {
            t.pb_cal_missing
        });
    }

    /// Syncs all playback controls, LED RGB sliders, speaker calibration trims, and card capability gates.
    pub fn sync(&self, s: &Ae7State, lang: Lang) {
        let t = text(lang);
        self.output_dd.set_sensitive(s.caps.has_output_select);
        self.output_dd.set_selected(s.output_target as u32);
        self.auto_detect_sw.set_sensitive(s.caps.has_hp_auto_detect);
        self.auto_detect_sw.set_active(s.hp_auto_detect);
        self.direct_mode_sw.set_sensitive(s.caps.has_direct_mode);
        self.direct_mode_sw.set_active(s.direct_mode);
        self.hp_gain_dd.set_sensitive(s.caps.has_hp_gain);
        self.hp_gain_dd.set_selected(s.headphone_gain as u32);
        self.filter_dd.set_sensitive(s.caps.has_sound_filter);
        self.filter_dd.set_selected(s.sound_filter as u32);
        self.dac_hint.set_text(t.pb_dac_missing);
        self.dac_hint
            .set_visible(s.caps.has_sbx_dsp && !s.caps.has_hp_gain && !s.caps.has_sound_filter);

        self.led_card.set_visible(s.caps.has_led_strip);
        self.led_count_scale.set_value(s.led_strip_count as f64);
        self.led_count_val
            .set_text(&format!("{}/100", s.led_strip_count));
        self.led_r_scale.set_value(s.led_strip_rgb[0] as f64);
        self.led_g_scale.set_value(s.led_strip_rgb[1] as f64);
        self.led_b_scale.set_value(s.led_strip_rgb[2] as f64);
        self.led_hex_lbl.set_text(&format!(
            "#{:02X}{:02X}{:02X}",
            s.led_strip_rgb[0], s.led_strip_rgb[1], s.led_strip_rgb[2]
        ));

        let spk_opts: Vec<&str> = if !s.speaker_cfg_options.is_empty() {
            s.speaker_cfg_options.iter().map(String::as_str).collect()
        } else {
            SPEAKER_CONFIGS.to_vec()
        };
        super::sync_dropdown_options(
            &self.spk_cfg_dd,
            &self.spk_cfg_cache,
            &spk_opts,
            s.speaker_cfg,
        );
        self.spk_cfg_dd
            .set_sensitive(s.caps.has_speaker_cfg && !s.speaker_cfg_options.is_empty());

        let bass_ok = s.caps.has_bass_redirection;
        self.full_front_sw.set_sensitive(bass_ok);
        self.full_front_sw.set_active(s.full_range_front);
        self.full_rear_sw.set_sensitive(bass_ok);
        self.full_rear_sw.set_active(s.full_range_rear);
        self.bass_redir_sw.set_sensitive(bass_ok);
        self.bass_redir_sw.set_active(s.bass_redirection);
        self.bass_xover_scale.set_sensitive(bass_ok);
        self.bass_xover_scale
            .set_value(s.bass_redirection_xover_step as f64);
        self.bass_xover_val
            .set_text(&format!("{} Hz", s.bass_redirection_xover_step * 10));
        self.sub_gain_scale.set_sensitive(s.caps.has_sub_gain);
        self.sub_gain_scale
            .set_value(s.bass_redirection_sub_gain_db as f64);
        self.sub_gain_val
            .set_text(&format!("{:+} dB", s.bass_redirection_sub_gain_db));

        for (i, sc) in self.cal_vol_scales.iter().enumerate() {
            sc.set_sensitive(s.caps.has_spk_calibration);
            sc.set_value(s.spk_cal_vol_db[i] as f64);
        }
        for (i, sc) in self.cal_delay_scales.iter().enumerate() {
            sc.set_sensitive(s.caps.has_spk_calibration);
            sc.set_value(s.spk_cal_delay_ms[i] as f64);
        }
        self.cal_hint.set_text(if s.caps.has_spk_calibration {
            t.pb_cal_ok
        } else {
            t.pb_cal_missing
        });
    }
}

/// Attaches an expandable label on column 0 and `widget` on column 1 of `grid`.
fn add_grid_row(grid: &Grid, row: i32, widget: &impl IsA<gtk4::Widget>) -> Label {
    let lbl = Label::new(None);
    lbl.set_halign(gtk4::Align::Start);
    lbl.set_hexpand(true);
    grid.attach(&lbl, 0, row, 1, 1);
    grid.attach(widget, 1, row, 1, 1);
    lbl
}

/// Creates a muted left-aligned column header label for the speaker calibration matrix.
fn header_lbl() -> Label {
    let lbl = Label::new(None);
    lbl.set_halign(gtk4::Align::Start);
    lbl.add_css_class("sbx-muted");
    lbl
}

/// Appends a `0..=255` horizontal channel slider (`"R"`, `"G"`, or `"B"`) into `parent`.
fn make_led_rgb_scale(parent: &GtkBox, tag: &str) -> Scale {
    let row = GtkBox::new(Orientation::Horizontal, 10);
    let lbl = Label::new(Some(tag));
    lbl.set_width_chars(4);
    lbl.set_halign(gtk4::Align::Start);
    let scale = Scale::with_range(Orientation::Horizontal, 0.0, 255.0, 1.0);
    scale.set_hexpand(true);
    row.append(&lbl);
    row.append(&scale);
    parent.append(&row);
    scale
}

/// Connects a DropDown selection change while ignoring programmatic updates under `syncing`.
fn wire_dd<F>(dd: &DropDown, dispatch: &Rc<dyn Fn(ControlOp)>, syncing: &Rc<RefCell<bool>>, op: F)
where
    F: Fn(usize) -> ControlOp + 'static,
{
    let dispatch = dispatch.clone();
    let syncing = syncing.clone();
    dd.connect_selected_notify(move |d| {
        if !*syncing.borrow() {
            dispatch(op(d.selected() as usize));
        }
    });
}

/// Connects a GTK [`Switch`] state toggle while ignoring programmatic updates under `syncing`.
fn wire_sw<F>(sw: &Switch, dispatch: &Rc<dyn Fn(ControlOp)>, syncing: &Rc<RefCell<bool>>, op: F)
where
    F: Fn(bool) -> ControlOp + 'static,
{
    let dispatch = dispatch.clone();
    let syncing = syncing.clone();
    sw.connect_state_set(move |_, active| {
        if !*syncing.borrow() {
            dispatch(op(active));
        }
        gtk4::glib::Propagation::Proceed
    });
}
