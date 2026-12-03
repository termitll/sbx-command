// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! GTK4 Analog Mixer, System Diagnostics, and Raw ALSA Control Inspector tab.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Button, Label, Orientation, Scale, ScrolledWindow, Switch};

use crate::alsa_backend::{ControlOp, RawControlInfo};
use crate::diagnostics::{CheckStatus, collect_diagnostics};
use crate::i18n::text;
use crate::model::{Ae7State, DriverFamily};
use crate::settings::Lang;

/// Widget references returned by [`build_mixer_tab`] for syncing and localization.
#[derive(Clone)]
pub struct MixerTabRefs {
    hdr: Label,
    lbl_front: Label,
    lbl_surr: Label,
    lbl_side: Label,
    lbl_center: Label,
    lbl_lfe: Label,
    lbl_wuh: Label,
    r_side: GtkBox,
    r_wuh: GtkBox,
    front_sw: Switch,
    front_scale: Scale,
    surr_sw: Switch,
    surr_scale: Scale,
    side_sw: Switch,
    side_scale: Scale,
    center_sw: Switch,
    center_scale: Scale,
    lfe_sw: Switch,
    lfe_scale: Scale,
    wuh_sw: Switch,
    wuh_scale: Scale,
    diag_hdr: Label,
    recheck_btn: Button,
    raw_hdr: Label,
    raw_btn: Button,
    diag_box: GtkBox,
    raw_box: GtkBox,
}

/// Constructs the analog channel mixer, diagnostics check list, and raw ALSA inspector tab.
pub fn build_mixer_tab(
    dispatch: Rc<dyn Fn(ControlOp)>,
    refresh_raw: Rc<dyn Fn() -> Vec<RawControlInfo>>,
    on_refresh_hw: Rc<dyn Fn()>,
    syncing: Rc<RefCell<bool>>,
) -> (ScrolledWindow, MixerTabRefs) {
    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(16);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // Channel mixer card
    let mixer_card = GtkBox::new(Orientation::Vertical, 10);
    mixer_card.add_css_class("sbx-card");
    mixer_card.add_css_class("sbx-hero-card");
    let hdr = Label::new(None);
    hdr.set_halign(gtk4::Align::Start);
    hdr.add_css_class("sbx-section-title");
    mixer_card.append(&hdr);

    let (r_front, lbl_front, front_sw, front_scale) = make_channel_row(
        &dispatch,
        &syncing,
        ControlOp::FrontMute,
        ControlOp::FrontVol,
    );
    let (r_surr, lbl_surr, surr_sw, surr_scale) = make_channel_row(
        &dispatch,
        &syncing,
        ControlOp::SurroundChMute,
        ControlOp::SurroundChVol,
    );
    let (r_side, lbl_side, side_sw, side_scale) = make_channel_row(
        &dispatch,
        &syncing,
        ControlOp::SideMute,
        ControlOp::SideVol,
    );
    let (r_center, lbl_center, center_sw, center_scale) = make_channel_row(
        &dispatch,
        &syncing,
        ControlOp::CenterMute,
        ControlOp::CenterVol,
    );
    let (r_lfe, lbl_lfe, lfe_sw, lfe_scale) = make_channel_row(
        &dispatch,
        &syncing,
        ControlOp::LfeMute,
        ControlOp::LfeVol,
    );
    let (r_wuh, lbl_wuh, wuh_sw, wuh_scale) = make_channel_row(
        &dispatch,
        &syncing,
        ControlOp::WuhMute,
        ControlOp::WuhVol,
    );

    mixer_card.append(&r_front);
    mixer_card.append(&r_surr);
    mixer_card.append(&r_side);
    mixer_card.append(&r_center);
    mixer_card.append(&r_lfe);
    mixer_card.append(&r_wuh);
    root.append(&mixer_card);

    // Ubuntu / AE-7 Diagnostics card
    let diag_card = GtkBox::new(Orientation::Vertical, 8);
    diag_card.add_css_class("sbx-card");
    let diag_top = GtkBox::new(Orientation::Horizontal, 10);
    let diag_hdr = Label::new(None);
    diag_hdr.set_halign(gtk4::Align::Start);
    diag_hdr.set_hexpand(true);
    diag_hdr.add_css_class("sbx-card-title");
    let recheck_btn = Button::new();
    recheck_btn.add_css_class("sbx-chip-btn");
    {
        let on_refresh_hw = on_refresh_hw.clone();
        recheck_btn.connect_clicked(move |_| on_refresh_hw());
    }
    diag_top.append(&diag_hdr);
    diag_top.append(&recheck_btn);
    diag_card.append(&diag_top);

    let diag_box = GtkBox::new(Orientation::Vertical, 8);
    diag_card.append(&diag_box);
    root.append(&diag_card);

    // Raw ALSA kcontrol inspector
    let raw_card = GtkBox::new(Orientation::Vertical, 8);
    raw_card.add_css_class("sbx-card");
    let raw_top = GtkBox::new(Orientation::Horizontal, 10);
    let raw_hdr = Label::new(None);
    raw_hdr.set_halign(gtk4::Align::Start);
    raw_hdr.set_hexpand(true);
    raw_hdr.add_css_class("sbx-card-title");
    let raw_btn = Button::new();
    raw_btn.add_css_class("sbx-chip-btn");
    let raw_box = GtkBox::new(Orientation::Vertical, 4);
    {
        let raw_box_c = raw_box.clone();
        let refresh_raw = refresh_raw.clone();
        raw_btn.connect_clicked(move |_| {
            populate_raw_controls(&raw_box_c, &refresh_raw());
        });
    }
    raw_top.append(&raw_hdr);
    raw_top.append(&raw_btn);
    raw_card.append(&raw_top);
    raw_card.append(&raw_box);
    root.append(&raw_card);

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&root)
        .build();

    let refs = MixerTabRefs {
        hdr,
        lbl_front,
        lbl_surr,
        lbl_side,
        lbl_center,
        lbl_lfe,
        lbl_wuh,
        r_side,
        r_wuh,
        front_sw,
        front_scale,
        surr_sw,
        surr_scale,
        side_sw,
        side_scale,
        center_sw,
        center_scale,
        lfe_sw,
        lfe_scale,
        wuh_sw,
        wuh_scale,
        diag_hdr,
        recheck_btn,
        raw_hdr,
        raw_btn,
        diag_box,
        raw_box,
    };
    (scroller, refs)
}

impl MixerTabRefs {
    /// Applies localized mixer channel labels and diagnostics/inspector headings.
    pub fn apply_lang(&self, lang: Lang) {
        let t = text(lang);
        self.hdr.set_text(t.mix_title);
        self.lbl_front.set_text(t.mix_front);
        self.lbl_surr.set_text(t.mix_surround);
        self.lbl_side.set_text(t.mix_side);
        self.lbl_center.set_text(t.mix_center);
        self.lbl_lfe.set_text(t.mix_lfe);
        self.lbl_wuh.set_text(t.mix_wuh);
        self.diag_hdr.set_text(t.diag_title);
        self.recheck_btn.set_label(t.diag_rescan);
        self.raw_hdr.set_text(t.raw_title);
        self.raw_btn.set_label(t.raw_reload);
    }

    /// Syncs mixer channel sliders, visibility gates, diagnostics badges, and raw kcontrols.
    pub fn sync(&self, s: &Ae7State, raw: &[RawControlInfo], lang: Lang) {
        self.r_side.set_visible(s.caps.has_side_channel);
        self.r_wuh
            .set_visible(s.driver_family == DriverFamily::Ca0132 && s.caps.has_capture);

        self.front_scale.set_range(0.0, s.front_vol_max.max(1) as f64);
        self.front_sw.set_active(s.front_unmuted);
        self.front_scale.set_value(s.front_vol as f64);

        self.surr_scale
            .set_range(0.0, s.surround_ch_vol_max.max(1) as f64);
        self.surr_sw.set_active(s.surround_ch_unmuted);
        self.surr_scale.set_value(s.surround_ch_vol as f64);

        self.side_scale.set_range(0.0, s.side_vol_max.max(1) as f64);
        self.side_sw.set_active(s.side_unmuted);
        self.side_scale.set_value(s.side_vol as f64);

        self.center_scale
            .set_range(0.0, s.center_vol_max.max(1) as f64);
        self.center_sw.set_active(s.center_unmuted);
        self.center_scale.set_value(s.center_vol as f64);

        self.lfe_scale.set_range(0.0, s.lfe_vol_max.max(1) as f64);
        self.lfe_sw.set_active(s.lfe_unmuted);
        self.lfe_scale.set_value(s.lfe_vol as f64);

        self.wuh_scale.set_range(0.0, s.wuh_vol_max.max(1) as f64);
        self.wuh_sw.set_active(s.wuh_unmuted);
        self.wuh_scale.set_value(s.wuh_vol as f64);

        while let Some(c) = self.diag_box.first_child() {
            self.diag_box.remove(&c);
        }
        for item in collect_diagnostics(s, lang) {
            let row = GtkBox::new(Orientation::Horizontal, 10);
            let badge_txt = match item.status {
                CheckStatus::Ok => "OK",
                CheckStatus::Warning => "WARN",
                CheckStatus::Error => "ERR",
                CheckStatus::Info => "INFO",
            };
            let badge = Label::new(Some(badge_txt));
            badge.set_width_chars(5);
            badge.set_valign(gtk4::Align::Start);
            badge.add_css_class(match item.status {
                CheckStatus::Ok => "sbx-badge-ok",
                CheckStatus::Warning => "sbx-badge-warn",
                CheckStatus::Error => "sbx-badge-err",
                CheckStatus::Info => "sbx-badge-info",
            });

            let col = GtkBox::new(Orientation::Vertical, 1);
            let t = Label::new(Some(&item.title));
            t.set_halign(gtk4::Align::Start);
            t.add_css_class("sbx-label-strong");
            let d = Label::new(Some(&item.detail));
            d.set_halign(gtk4::Align::Start);
            d.set_wrap(true);
            d.add_css_class("sbx-muted");
            col.append(&t);
            col.append(&d);

            row.append(&badge);
            row.append(&col);
            self.diag_box.append(&row);
        }

        populate_raw_controls(&self.raw_box, raw);
    }
}

/// Rebuilds the scrollable list of raw ALSA control rows inside `raw_box`.
fn populate_raw_controls(raw_box: &GtkBox, items: &[RawControlInfo]) {
    while let Some(c) = raw_box.first_child() {
        raw_box.remove(&c);
    }
    for item in items {
        let row = GtkBox::new(Orientation::Horizontal, 8);
        let name = Label::new(Some(&item.name));
        name.set_halign(gtk4::Align::Start);
        name.set_hexpand(true);
        let kind = Label::new(Some(&item.kind));
        kind.set_width_chars(16);
        kind.add_css_class("sbx-muted");
        let val = Label::new(Some(&item.summary));
        val.set_width_chars(12);
        val.add_css_class("sbx-value");
        row.append(&name);
        row.append(&kind);
        row.append(&val);
        raw_box.append(&row);
    }
}

/// Creates a horizontal mixer row with a localized label, volume slider, readout, and mute switch.
fn make_channel_row<FM, FV>(
    dispatch: &Rc<dyn Fn(ControlOp)>,
    syncing: &Rc<RefCell<bool>>,
    op_mute: FM,
    op_vol: FV,
) -> (GtkBox, Label, Switch, Scale)
where
    FM: Fn(bool) -> ControlOp + 'static,
    FV: Fn(i64) -> ControlOp + 'static,
{
    let row = GtkBox::new(Orientation::Horizontal, 10);
    let lbl = Label::new(None);
    lbl.set_width_chars(24);
    lbl.set_halign(gtk4::Align::Start);

    let scale = Scale::with_range(Orientation::Horizontal, 0.0, 99.0, 1.0);
    scale.set_hexpand(true);
    let val_lbl = Label::new(Some("90"));
    val_lbl.set_width_chars(4);
    val_lbl.add_css_class("sbx-value");

    let sw = Switch::new();
    sw.set_valign(gtk4::Align::Center);

    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        sw.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(op_mute(active));
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let val_lbl = val_lbl.clone();
        scale.connect_value_changed(move |sc| {
            let v = sc.value().round() as i64;
            val_lbl.set_text(&format!("{v}"));
            if !*syncing.borrow() {
                dispatch(op_vol(v));
            }
        });
    }

    row.append(&lbl);
    row.append(&scale);
    row.append(&val_lbl);
    row.append(&sw);
    (row, lbl, sw, scale)
}
