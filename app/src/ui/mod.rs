// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! GTK4 desktop frontend for SBX Command (`sbx-command`).
//!
//! Coordinates the header bar (theme/language selectors, live/demo card badge),
//! left sidebar navigation `Stack`, persistent output/Direct Mode/Master footer,
//! and the six functional tab modules under [`crate::ui`].

/// Interactive Cairo frequency-response curve canvas for the Equalizer view.
pub mod eq_curve;
/// About application metadata card and sandboxed diagnostic log collector tab.
pub mod tab_about;
/// Hardware 10-band graphic equalizer, presets, and preamp control tab.
pub mod tab_eq;
/// Multi-channel analog mixer, diagnostics panel, and raw kcontrol inspector tab.
pub mod tab_mixer;
/// Output routing, DAC filter/headphone gain, AE-5 LED strip, speaker config & calibration tab.
pub mod tab_playback;
/// Capture gain, input source, mic boost, and CrystalVoice DSP tab.
pub mod tab_recording;
/// SBX Acoustic Engine profile manager and FX sliders tab.
pub mod tab_sbx;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, DropDown, HeaderBar,
    Image, Label, Orientation, Scale, Stack, StringList, Switch, ToggleButton, gdk, glib,
};

use crate::alsa_backend::{AudioBackend, ControlOp, RawControlInfo, create_backend_with_demo_model};
use crate::i18n::text;
use crate::model::{Ae7State, CardModel, DriverFamily, SbxProfile, master_percent};
use crate::settings::{
    AppSettings, Lang, LangPreference, ThemePreference, load_settings, resolve_is_dark,
    save_settings,
};
use crate::ui::tab_about::build_about_tab;
use crate::ui::tab_eq::build_eq_tab;
use crate::ui::tab_mixer::build_mixer_tab;
use crate::ui::tab_playback::build_playback_tab;
use crate::ui::tab_recording::build_recording_tab;
use crate::ui::tab_sbx::build_sbx_tab;

/// Embedded dark stylesheet matching Creative Sound Blaster Command aesthetics.
const DARK_CSS: &str = r#"
window {
    background-color: #0b0e14;
    color: #e8ecf5;
}
headerbar {
    background-color: #121620;
    border-bottom: 1px solid #232a3b;
    padding: 4px 10px;
}
.sbx-sidebar {
    background-color: #10141e;
    border-right: 1px solid #22293a;
    padding: 12px 10px;
}
.sbx-brand-card {
    background-color: #171c29;
    border: 1px solid #283146;
    border-radius: 12px;
    padding: 12px;
}
.sbx-brand-title {
    font-size: 13px;
    font-weight: 800;
    color: #ffffff;
    letter-spacing: 0.3px;
}
.sbx-nav-btn {
    background-image: none;
    background-color: transparent;
    color: #b7c0d4;
    border: none;
    border-radius: 9px;
    padding: 9px 11px;
    font-weight: 600;
}
.sbx-nav-btn:hover {
    background-color: rgba(255, 255, 255, 0.06);
    color: #ffffff;
}
.sbx-nav-btn:checked {
    background-color: rgba(230, 40, 50, 0.18);
    color: #ffffff;
    border-left: 3px solid #e62832;
}
.sbx-card {
    background-color: #141925;
    border: 1px solid #242c3e;
    border-radius: 12px;
    padding: 15px;
}
.sbx-hero-card {
    border-top: 2px solid rgba(230, 40, 50, 0.72);
}
.sbx-footer {
    background-color: #10141e;
    border-top: 1px solid #22293a;
    padding: 10px 16px;
}
.sbx-section-title {
    font-size: 16px;
    font-weight: 800;
    color: #f4f7fd;
}
.sbx-card-title {
    font-size: 13px;
    font-weight: 700;
    color: #edf1fa;
}
.sbx-label-strong {
    font-weight: 600;
    color: #e2e7f4;
}
.sbx-muted {
    font-size: 11px;
    color: #8f99b2;
}
.sbx-value {
    font-weight: 700;
    color: #ff545e;
}
.sbx-value-warn {
    font-weight: 800;
    color: #ffbd4a;
}
.sbx-accent-btn {
    background-image: none;
    background-color: #e3222b;
    color: #ffffff;
    border-radius: 8px;
    font-weight: 700;
    padding: 6px 14px;
    border: none;
}
.sbx-accent-btn:hover {
    background-color: #f3363f;
}
.sbx-chip-btn {
    background-image: none;
    background-color: #1d2332;
    color: #dfe5f2;
    border: 1px solid #2f384e;
    border-radius: 8px;
    padding: 5px 11px;
    font-weight: 600;
}
.sbx-chip-btn:hover {
    background-color: #262e42;
}
.sbx-chip-btn:checked {
    background-color: #e3222b;
    border-color: #ff4d56;
    color: #ffffff;
}
.sbx-seg-btn {
    background-image: none;
    background-color: #1a202d;
    color: #bcc5d9;
    border: 1px solid #2c3448;
    border-radius: 7px;
    padding: 3px 9px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-seg-btn:checked {
    background-color: #e3222b;
    border-color: #ff4d56;
    color: #ffffff;
}
.sbx-banner-warn {
    background-color: rgba(241, 196, 15, 0.14);
    border: 1px solid rgba(241, 196, 15, 0.35);
    color: #f8cf4e;
    border-radius: 10px;
    padding: 10px 14px;
    font-size: 12px;
    font-weight: 600;
}
.sbx-badge-ok {
    background-color: rgba(46, 204, 113, 0.18);
    color: #5ee694;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-badge-warn {
    background-color: rgba(241, 196, 15, 0.18);
    color: #f8cf4e;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-badge-err {
    background-color: rgba(231, 76, 60, 0.22);
    color: #ff7070;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-badge-info {
    background-color: rgba(56, 152, 236, 0.18);
    color: #74bef7;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
scale trough {
    background-color: #242b3b;
    border-radius: 99px;
}
scale highlight {
    background-color: #e62832;
    border-radius: 99px;
}
switch:checked {
    background-color: #e62832;
}
.sbx-log-view {
    background-color: #0e121c;
    color: #dbe2f0;
    border: 1px solid #242c3e;
    border-radius: 8px;
    font-family: monospace;
    font-size: 11px;
}
"#;

/// Embedded light stylesheet applied when resolved theme is `Light`.
const LIGHT_CSS: &str = r#"
window {
    background-color: #f2f5fa;
    color: #182030;
}
headerbar {
    background-color: #ffffff;
    border-bottom: 1px solid #dce2ee;
    padding: 4px 10px;
}
.sbx-sidebar {
    background-color: #e9eef6;
    border-right: 1px solid #d5dce9;
    padding: 12px 10px;
}
.sbx-brand-card {
    background-color: #ffffff;
    border: 1px solid #d5dce9;
    border-radius: 12px;
    padding: 12px;
    box-shadow: 0 1px 3px rgba(15, 23, 42, 0.05);
}
.sbx-brand-title {
    font-size: 13px;
    font-weight: 800;
    color: #141b29;
    letter-spacing: 0.3px;
}
.sbx-nav-btn {
    background-image: none;
    background-color: transparent;
    color: #465269;
    border: none;
    border-radius: 9px;
    padding: 9px 11px;
    font-weight: 600;
}
.sbx-nav-btn:hover {
    background-color: rgba(20, 30, 50, 0.06);
    color: #141b29;
}
.sbx-nav-btn:checked {
    background-color: rgba(212, 28, 38, 0.12);
    color: #b5121b;
    border-left: 3px solid #d41c26;
}
.sbx-card {
    background-color: #ffffff;
    border: 1px solid #dce2ee;
    border-radius: 12px;
    padding: 15px;
    box-shadow: 0 1px 3px rgba(15, 23, 42, 0.05);
}
.sbx-hero-card {
    border-top: 2px solid #d41c26;
}
.sbx-footer {
    background-color: #ffffff;
    border-top: 1px solid #dce2ee;
    padding: 10px 16px;
}
.sbx-section-title {
    font-size: 16px;
    font-weight: 800;
    color: #141b29;
}
.sbx-card-title {
    font-size: 13px;
    font-weight: 700;
    color: #1c2436;
}
.sbx-label-strong {
    font-weight: 600;
    color: #242e42;
}
.sbx-muted {
    font-size: 11px;
    color: #5c6780;
}
.sbx-value {
    font-weight: 700;
    color: #c91822;
}
.sbx-value-warn {
    font-weight: 800;
    color: #b56500;
}
.sbx-accent-btn {
    background-image: none;
    background-color: #d41c26;
    color: #ffffff;
    border-radius: 8px;
    font-weight: 700;
    padding: 6px 14px;
    border: none;
}
.sbx-accent-btn:hover {
    background-color: #e62832;
}
.sbx-chip-btn {
    background-image: none;
    background-color: #eef2f8;
    color: #232c3f;
    border: 1px solid #cfd7e6;
    border-radius: 8px;
    padding: 5px 11px;
    font-weight: 600;
}
.sbx-chip-btn:hover {
    background-color: #e3e9f3;
}
.sbx-chip-btn:checked {
    background-color: #d41c26;
    border-color: #b8141d;
    color: #ffffff;
}
.sbx-seg-btn {
    background-image: none;
    background-color: #edf1f7;
    color: #364157;
    border: 1px solid #ccd4e3;
    border-radius: 7px;
    padding: 3px 9px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-seg-btn:checked {
    background-color: #d41c26;
    border-color: #b8141d;
    color: #ffffff;
}
.sbx-banner-warn {
    background-color: rgba(217, 130, 0, 0.12);
    border: 1px solid rgba(217, 130, 0, 0.32);
    color: #8a4b00;
    border-radius: 10px;
    padding: 10px 14px;
    font-size: 12px;
    font-weight: 600;
}
.sbx-badge-ok {
    background-color: rgba(24, 158, 82, 0.14);
    color: #11753d;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-badge-warn {
    background-color: rgba(217, 130, 0, 0.16);
    color: #965700;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-badge-err {
    background-color: rgba(212, 28, 38, 0.14);
    color: #b3121c;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
.sbx-badge-info {
    background-color: rgba(25, 118, 210, 0.14);
    color: #135ca8;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
}
scale trough {
    background-color: #d8dfec;
    border-radius: 99px;
}
scale highlight {
    background-color: #d41c26;
    border-radius: 99px;
}
switch:checked {
    background-color: #d41c26;
}
.sbx-log-view {
    background-color: #f6f8fc;
    color: #182030;
    border: 1px solid #d5dce9;
    border-radius: 8px;
    font-family: monospace;
    font-size: 11px;
}
"#;

/// Builds and presents the primary GTK4 application window, initializing the
/// backend connection, header bar controls, navigation tabs, and global Master footer.
pub fn build_and_present(
    app: &Application,
    preferred_card: Option<String>,
    force_demo: bool,
    demo_model: CardModel,
    forced_lang: Option<LangPreference>,
) {
    let mut initial_settings = load_settings();
    if let Some(l) = forced_lang {
        initial_settings.lang = l;
    }
    let settings_ref = Rc::new(RefCell::new(initial_settings.clone()));
    let is_dark = Rc::new(RefCell::new(resolve_is_dark(initial_settings.theme)));
    let lang_pref_ref = Rc::new(RefCell::new(initial_settings.lang));
    let lang_ref = Rc::new(RefCell::new(initial_settings.lang.resolve()));

    let css_provider = CssProvider::new();
    apply_css_theme(&css_provider, initial_settings.theme, &is_dark);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css_provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let backend: Rc<RefCell<Box<dyn AudioBackend>>> = Rc::new(RefCell::new(
        create_backend_with_demo_model(preferred_card.as_deref(), force_demo, demo_model),
    ));
    let state_ref: Rc<RefCell<Ae7State>> =
        Rc::new(RefCell::new(backend.borrow().state().clone()));
    let syncing = Rc::new(RefCell::new(false));

    let window = ApplicationWindow::builder()
        .application(app)
        .default_width(1100)
        .default_height(740)
        .build();

    // Header bar with Title + Theme Switcher + Language Switcher + Status
    let header = HeaderBar::new();
    let hdr_title_box = GtkBox::new(Orientation::Vertical, 0);
    let hdr_title = Label::new(None);
    hdr_title.add_css_class("sbx-card-title");
    let hdr_sub = Label::new(None);
    hdr_sub.add_css_class("sbx-muted");
    hdr_title_box.append(&hdr_title);
    hdr_title_box.append(&hdr_sub);
    header.set_title_widget(Some(&hdr_title_box));

    let status_lbl = Label::new(None);
    status_lbl.add_css_class("sbx-muted");
    header.pack_start(&status_lbl);

    let controls_cluster = GtkBox::new(Orientation::Horizontal, 8);
    let theme_lbl = Label::new(None);
    theme_lbl.add_css_class("sbx-muted");
    let theme_dd = DropDown::new(
        Some(StringList::new(&["System", "Dark", "Light"])),
        gtk4::Expression::NONE,
    );
    theme_dd.set_valign(gtk4::Align::Center);
    let theme_cache: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![
        "System".to_string(),
        "Dark".to_string(),
        "Light".to_string(),
    ]));

    let lang_lbl = Label::new(None);
    lang_lbl.add_css_class("sbx-muted");
    let mut init_lang_items: Vec<&str> = Vec::with_capacity(Lang::ALL.len() + 1);
    init_lang_items.push("System");
    init_lang_items.extend(Lang::ALL.iter().map(|l| l.display_name()));
    let lang_dd = DropDown::new(
        Some(StringList::new(&init_lang_items)),
        gtk4::Expression::NONE,
    );
    lang_dd.set_valign(gtk4::Align::Center);

    controls_cluster.append(&theme_lbl);
    controls_cluster.append(&theme_dd);
    controls_cluster.append(&lang_lbl);
    controls_cluster.append(&lang_dd);
    header.pack_end(&controls_cluster);
    window.set_titlebar(Some(&header));

    let outer = GtkBox::new(Orientation::Vertical, 0);
    let body = GtkBox::new(Orientation::Horizontal, 0);
    body.set_vexpand(true);

    // Branded Sidebar
    let sidebar = GtkBox::new(Orientation::Vertical, 10);
    sidebar.set_size_request(238, -1);
    sidebar.add_css_class("sbx-sidebar");

    let brand_card = GtkBox::new(Orientation::Vertical, 6);
    brand_card.add_css_class("sbx-brand-card");
    let brand_top = GtkBox::new(Orientation::Horizontal, 8);
    let card_icon = Image::from_icon_name("audio-card-symbolic");
    let brand_title = Label::new(Some("SOUND BLASTER"));
    brand_title.set_wrap(true);
    brand_title.set_halign(gtk4::Align::Start);
    brand_title.add_css_class("sbx-brand-title");
    brand_top.append(&card_icon);
    brand_top.append(&brand_title);
    let badge_lbl = Label::new(None);
    badge_lbl.set_halign(gtk4::Align::Start);
    badge_lbl.add_css_class("sbx-badge-info");
    let cap_lbl = Label::new(None);
    cap_lbl.set_halign(gtk4::Align::Start);
    cap_lbl.add_css_class("sbx-muted");
    brand_card.append(&brand_top);
    brand_card.append(&badge_lbl);
    brand_card.append(&cap_lbl);
    sidebar.append(&brand_card);

    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    let (nav_sbx, nav_sbx_lbl) = make_nav_btn("audio-speakers-symbolic", &stack, "sbx", None);
    let (nav_eq, nav_eq_lbl) =
        make_nav_btn("multimedia-equalizer-symbolic", &stack, "eq", Some(&nav_sbx));
    let (nav_pb, nav_pb_lbl) = make_nav_btn("audio-headphones-symbolic", &stack, "playback", Some(&nav_sbx));
    let (nav_rec, nav_rec_lbl) =
        make_nav_btn("audio-input-microphone-symbolic", &stack, "recording", Some(&nav_sbx));
    let (nav_mix, nav_mix_lbl) =
        make_nav_btn("utilities-system-monitor-symbolic", &stack, "mixer", Some(&nav_sbx));
    let (nav_about, nav_about_lbl) =
        make_nav_btn("help-about-symbolic", &stack, "about", Some(&nav_sbx));

    sidebar.append(&nav_sbx);
    sidebar.append(&nav_eq);
    sidebar.append(&nav_pb);
    sidebar.append(&nav_rec);
    sidebar.append(&nav_mix);
    sidebar.append(&nav_about);

    let spacer = GtkBox::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    sidebar.append(&spacer);

    let sidebar_hw_lbl = Label::new(None);
    sidebar_hw_lbl.set_halign(gtk4::Align::Start);
    sidebar_hw_lbl.set_wrap(true);
    sidebar_hw_lbl.add_css_class("sbx-muted");
    sidebar.append(&sidebar_hw_lbl);

    type SyncFn = Rc<dyn Fn()>;
    let sync_holder: Rc<RefCell<Option<SyncFn>>> = Rc::new(RefCell::new(None));

    // Central UI action dispatcher: writes one ControlOp to ALSA/Sim, refreshes state snapshot, and re-syncs all tabs.
    let dispatch: Rc<dyn Fn(ControlOp)> = {
        let backend = backend.clone();
        let state_ref = state_ref.clone();
        let status_lbl = status_lbl.clone();
        let lang_ref = lang_ref.clone();
        let sync_holder = sync_holder.clone();
        Rc::new(move |op: ControlOp| {
            let res = backend.borrow_mut().apply(op);
            *state_ref.borrow_mut() = backend.borrow().state().clone();
            let t = text(*lang_ref.borrow());
            match res {
                Ok(()) => status_lbl.set_text(t.status_applied),
                Err(e) => status_lbl.set_text(&format!("Error: {e}")),
            }
            if let Some(sync_fn) = sync_holder.borrow().as_ref() {
                sync_fn();
            }
        })
    };

    let apply_profile: Rc<dyn Fn(SbxProfile)> = {
        let backend = backend.clone();
        let state_ref = state_ref.clone();
        let status_lbl = status_lbl.clone();
        let lang_ref = lang_ref.clone();
        let sync_holder = sync_holder.clone();
        Rc::new(move |prof: SbxProfile| {
            let name = prof.name.clone();
            let res = backend.borrow_mut().apply_profile(&prof);
            *state_ref.borrow_mut() = backend.borrow().state().clone();
            let t = text(*lang_ref.borrow());
            match res {
                Ok(()) => status_lbl.set_text(&format!("{}: {name}", t.sbx_profile_active)),
                Err(e) => status_lbl.set_text(&format!("Error: {e}")),
            }
            if let Some(sync_fn) = sync_holder.borrow().as_ref() {
                sync_fn();
            }
        })
    };

    let refresh_raw: Rc<dyn Fn() -> Vec<RawControlInfo>> = {
        let backend = backend.clone();
        Rc::new(move || backend.borrow().raw_controls())
    };

    let on_refresh_hw: Rc<dyn Fn()> = {
        let backend = backend.clone();
        let state_ref = state_ref.clone();
        let status_lbl = status_lbl.clone();
        let lang_ref = lang_ref.clone();
        let sync_holder = sync_holder.clone();
        let preferred_card = preferred_card.clone();
        Rc::new(move || {
            *backend.borrow_mut() =
                create_backend_with_demo_model(preferred_card.as_deref(), force_demo, demo_model);
            *state_ref.borrow_mut() = backend.borrow().state().clone();
            let t = text(*lang_ref.borrow());
            status_lbl.set_text(t.status_rescanned);
            if let Some(sync_fn) = sync_holder.borrow().as_ref() {
                sync_fn();
            }
        })
    };

    let (sbx_page, sbx_refs) = build_sbx_tab(
        dispatch.clone(),
        apply_profile,
        state_ref.clone(),
        lang_ref.clone(),
        syncing.clone(),
    );
    let (eq_page, eq_refs) = build_eq_tab(
        dispatch.clone(),
        state_ref.clone(),
        is_dark.clone(),
        syncing.clone(),
    );
    let (pb_page, pb_refs) = build_playback_tab(
        dispatch.clone(),
        state_ref.clone(),
        lang_ref.clone(),
        syncing.clone(),
    );
    let (rec_page, rec_refs) = build_recording_tab(dispatch.clone(), syncing.clone());
    let (mix_page, mix_refs) = build_mixer_tab(
        dispatch.clone(),
        refresh_raw.clone(),
        on_refresh_hw.clone(),
        syncing.clone(),
    );
    let (about_page, about_refs) = build_about_tab(
        &window,
        state_ref.clone(),
        refresh_raw.clone(),
        lang_ref.clone(),
    );

    stack.add_named(&sbx_page, Some("sbx"));
    stack.add_named(&eq_page, Some("eq"));
    stack.add_named(&pb_page, Some("playback"));
    stack.add_named(&rec_page, Some("recording"));
    stack.add_named(&mix_page, Some("mixer"));
    stack.add_named(&about_page, Some("about"));
    nav_sbx.set_active(true);

    body.append(&sidebar);
    body.append(&stack);
    outer.append(&body);

    // Quick bottom bar
    let footer = GtkBox::new(Orientation::Horizontal, 14);
    footer.add_css_class("sbx-footer");

    let spk_btn = ToggleButton::new();
    spk_btn.add_css_class("sbx-chip-btn");
    let hp_btn = ToggleButton::new();
    hp_btn.add_css_class("sbx-chip-btn");
    hp_btn.set_group(Some(&spk_btn));

    let direct_lbl = Label::new(None);
    direct_lbl.add_css_class("sbx-label-strong");
    let footer_direct_sw = Switch::new();
    footer_direct_sw.set_valign(gtk4::Align::Center);

    let master_lbl = Label::new(None);
    master_lbl.add_css_class("sbx-label-strong");
    let footer_master_sw = Switch::new();
    footer_master_sw.set_valign(gtk4::Align::Center);
    let footer_master_scale = Scale::with_range(Orientation::Horizontal, 0.0, 99.0, 1.0);
    footer_master_scale.set_hexpand(true);
    let footer_master_val = Label::new(Some("90%"));
    footer_master_val.set_width_chars(6);
    footer_master_val.add_css_class("sbx-value");

    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        spk_btn.connect_toggled(move |b| {
            if b.is_active() && !*syncing.borrow() {
                dispatch(ControlOp::OutputTarget(0));
            }
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        hp_btn.connect_toggled(move |b| {
            if b.is_active() && !*syncing.borrow() {
                dispatch(ControlOp::OutputTarget(1));
            }
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        footer_direct_sw.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(ControlOp::DirectMode(active));
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        footer_master_sw.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(ControlOp::MasterMute(active));
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        footer_master_scale.connect_value_changed(move |sc| {
            if !*syncing.borrow() {
                dispatch(ControlOp::MasterVol(sc.value().round() as i64));
            }
        });
    }

    let refresh_btn = Button::new();
    refresh_btn.add_css_class("sbx-chip-btn");
    {
        let on_refresh_hw = on_refresh_hw.clone();
        refresh_btn.connect_clicked(move |_| on_refresh_hw());
    }

    footer.append(&spk_btn);
    footer.append(&hp_btn);
    footer.append(&direct_lbl);
    footer.append(&footer_direct_sw);
    footer.append(&master_lbl);
    footer.append(&footer_master_sw);
    footer.append(&footer_master_scale);
    footer.append(&footer_master_val);
    footer.append(&refresh_btn);
    outer.append(&footer);

    let theme_handler: Rc<RefCell<Option<glib::SignalHandlerId>>> = Rc::new(RefCell::new(None));
    let lang_handler: Rc<RefCell<Option<glib::SignalHandlerId>>> = Rc::new(RefCell::new(None));

    let apply_lang_all: Rc<dyn Fn(Lang)> = {
        let window = window.clone();
        let hdr_title = hdr_title.clone();
        let hdr_sub = hdr_sub.clone();
        let status_lbl = status_lbl.clone();
        let theme_lbl = theme_lbl.clone();
        let theme_dd = theme_dd.clone();
        let theme_cache = theme_cache.clone();
        let theme_handler = theme_handler.clone();
        let lang_lbl = lang_lbl.clone();
        let lang_dd = lang_dd.clone();
        let lang_handler = lang_handler.clone();
        let lang_pref_ref = lang_pref_ref.clone();
        let nav_sbx_lbl = nav_sbx_lbl.clone();
        let nav_eq_lbl = nav_eq_lbl.clone();
        let nav_pb_lbl = nav_pb_lbl.clone();
        let nav_rec_lbl = nav_rec_lbl.clone();
        let nav_mix_lbl = nav_mix_lbl.clone();
        let nav_about_lbl = nav_about_lbl.clone();
        let spk_btn = spk_btn.clone();
        let hp_btn = hp_btn.clone();
        let direct_lbl = direct_lbl.clone();
        let master_lbl = master_lbl.clone();
        let refresh_btn = refresh_btn.clone();
        let settings_ref = settings_ref.clone();
        let state_ref = state_ref.clone();
        let sbx_refs = sbx_refs.clone();
        let eq_refs = eq_refs.clone();
        let pb_refs = pb_refs.clone();
        let rec_refs = rec_refs.clone();
        let mix_refs = mix_refs.clone();
        let about_refs = about_refs.clone();
        let window_c = window.clone();
        Rc::new(move |lang: Lang| {
            let t = text(lang);
            let s = state_ref.borrow().clone();
            window_c.set_title(Some(&format!("{} — {}", t.app_title, s.model_title)));
            hdr_title.set_text(t.app_title);
            hdr_sub.set_text(t.app_subtitle);
            status_lbl.set_text(t.status_ready);
            theme_lbl.set_text(t.theme_label);
            lang_lbl.set_text(t.lang_label);

            let theme_idx = settings_ref.borrow().theme.to_index();
            with_blocked_signal(&theme_dd, theme_handler.borrow().as_ref(), || {
                sync_dropdown_options(
                    &theme_dd,
                    &theme_cache,
                    &[t.theme_system, t.theme_dark, t.theme_light],
                    theme_idx,
                );
            });

            // Never replace `lang_dd`'s ListModel inside/around its own `notify::selected` emission:
            // mutating only item 0 (`System`) in place prevents GTK4 `GObjectNotifyQueue` re-entrancy freezes.
            let lang_idx = lang_pref_ref.borrow().to_index() as u32;
            with_blocked_signal(&lang_dd, lang_handler.borrow().as_ref(), || {
                if let Some(model) = lang_dd.model().and_then(|m| m.downcast::<StringList>().ok()) {
                    if model.string(0).as_deref() != Some(t.lang_system) {
                        model.splice(0, 1, &[t.lang_system]);
                    }
                }
                lang_dd.set_selected(lang_idx);
            });

            nav_sbx_lbl.set_text(t.nav_sbx);
            nav_eq_lbl.set_text(t.nav_eq);
            nav_pb_lbl.set_text(t.nav_playback);
            nav_rec_lbl.set_text(t.nav_recording);
            nav_mix_lbl.set_text(t.nav_mixer);
            nav_about_lbl.set_text(t.nav_about);

            spk_btn.set_label(t.footer_speakers);
            hp_btn.set_label(t.footer_headphones);
            direct_lbl.set_text(t.footer_direct_mode);
            master_lbl.set_text(t.footer_master);
            refresh_btn.set_label(t.footer_sync);

            sbx_refs.apply_lang(lang, s.smart_vol_mode);
            eq_refs.apply_lang(lang, &s);
            pb_refs.apply_lang(lang, &s);
            rec_refs.apply_lang(lang, &s);
            mix_refs.apply_lang(lang);
            about_refs.apply_lang(lang);
        })
    };

    let sync_all: SyncFn = Rc::new({
        let syncing = syncing.clone();
        let state_ref = state_ref.clone();
        let lang_ref = lang_ref.clone();
        let refresh_raw = refresh_raw.clone();
        let window_c = window.clone();
        let brand_title = brand_title.clone();
        let badge_lbl = badge_lbl.clone();
        let cap_lbl = cap_lbl.clone();
        let sidebar_hw_lbl = sidebar_hw_lbl.clone();
        let spk_btn = spk_btn.clone();
        let hp_btn = hp_btn.clone();
        let footer_direct_sw = footer_direct_sw.clone();
        let footer_master_sw = footer_master_sw.clone();
        let footer_master_scale = footer_master_scale.clone();
        let footer_master_val = footer_master_val.clone();
        let sbx_refs = sbx_refs.clone();
        let eq_refs = eq_refs.clone();
        let pb_refs = pb_refs.clone();
        let rec_refs = rec_refs.clone();
        let mix_refs = mix_refs.clone();
        move || {
            // Suppress outgoing ControlOp dispatches while programmatically syncing widget values from hardware state.
            *syncing.borrow_mut() = true;
            let s = state_ref.borrow().clone();
            let lang = *lang_ref.borrow();
            let t = text(lang);
            let raw = refresh_raw();

            window_c.set_title(Some(&format!("{} — {}", t.app_title, s.model_title)));
            brand_title.set_text(&s.model_title.to_ascii_uppercase());

            badge_lbl.remove_css_class("sbx-badge-ok");
            badge_lbl.remove_css_class("sbx-badge-info");
            if s.is_demo {
                badge_lbl.add_css_class("sbx-badge-info");
                badge_lbl.set_text(t.badge_demo);
            } else {
                badge_lbl.add_css_class("sbx-badge-ok");
                badge_lbl.set_text(&format!(
                    "{} (hw:{})",
                    t.badge_live_prefix,
                    s.card_index.unwrap_or(0)
                ));
            }
            let ext_ok = s.caps.has_eq_preamp && s.caps.has_direct_mode;
            cap_lbl.set_text(match s.driver_family {
                DriverFamily::RealtekHda => t.cap_realtek,
                DriverFamily::UsbAudio => t.cap_usb,
                DriverFamily::Ca0132 => {
                    if s.card_model == CardModel::Ae9 && !ext_ok {
                        t.cap_ae9
                    } else if ext_ok {
                        t.cap_extended
                    } else {
                        t.cap_stock
                    }
                }
            });
            sidebar_hw_lbl.set_text(&s.backend_label);

            spk_btn.set_sensitive(s.caps.has_output_select);
            hp_btn.set_sensitive(s.caps.has_output_select);
            if s.output_target == 0 {
                spk_btn.set_active(true);
            } else {
                hp_btn.set_active(true);
            }
            footer_direct_sw.set_sensitive(s.caps.has_direct_mode);
            footer_direct_sw.set_active(s.direct_mode);
            footer_master_sw.set_active(s.master_unmuted);
            footer_master_scale.set_range(0.0, s.master_vol_max.max(1) as f64);
            footer_master_scale.set_value(s.master_vol as f64);
            let pct = master_percent(s.master_vol, s.master_vol_max);
            footer_master_val.set_text(&format!("{pct}%"));
            footer_master_val.remove_css_class("sbx-value");
            footer_master_val.remove_css_class("sbx-value-warn");
            // Highlight <= 60% Master on live CA0132 hardware since analog/DSP attenuation makes it near-inaudible.
            if !s.is_demo && (!s.master_unmuted || pct <= 60) {
                footer_master_val.add_css_class("sbx-value-warn");
                footer_master_val.set_tooltip_text(Some(t.footer_low_master_hint));
            } else {
                footer_master_val.add_css_class("sbx-value");
                footer_master_val.set_tooltip_text(None);
            }

            sbx_refs.sync(&s);
            eq_refs.sync(&s, lang);
            pb_refs.sync(&s, lang);
            rec_refs.sync(&s, lang);
            mix_refs.sync(&s, &raw, lang);
            *syncing.borrow_mut() = false;
        }
    });

    // Wire Theme Switcher
    {
        let syncing = syncing.clone();
        let settings_ref = settings_ref.clone();
        let css_provider = css_provider.clone();
        let is_dark = is_dark.clone();
        let eq_refs = eq_refs.clone();
        let tid = theme_dd.connect_selected_notify(move |dd| {
            if *syncing.borrow() {
                return;
            }
            let pref = ThemePreference::from_index(dd.selected() as usize);
            {
                let mut st = settings_ref.borrow_mut();
                st.theme = pref;
                save_settings(&st);
            }
            apply_css_theme(&css_provider, pref, &is_dark);
            eq_refs.redraw_curve();
        });
        *theme_handler.borrow_mut() = Some(tid);
    }

    // Wire Language Switcher (deferred onto main loop idle so popover/GObject notify unwinding completes cleanly)
    {
        let syncing = syncing.clone();
        let lang_pref_ref = lang_pref_ref.clone();
        let lang_ref = lang_ref.clone();
        let settings_ref = settings_ref.clone();
        let apply_lang_all = apply_lang_all.clone();
        let sync_all = sync_all.clone();
        let lid = lang_dd.connect_selected_notify(move |dd| {
            if *syncing.borrow() {
                return;
            }
            let sel = dd.selected() as usize;
            let pref = LangPreference::from_index(sel);
            let resolved = pref.resolve();
            *lang_pref_ref.borrow_mut() = pref;
            *lang_ref.borrow_mut() = resolved;
            {
                let mut st = settings_ref.borrow_mut();
                st.lang = pref;
                save_settings(&st);
            }
            let syncing_c = syncing.clone();
            let apply_c = apply_lang_all.clone();
            let sync_c = sync_all.clone();
            glib::idle_add_local_once(move || {
                *syncing_c.borrow_mut() = true;
                apply_c(resolved);
                *syncing_c.borrow_mut() = false;
                sync_c();
            });
        });
        *lang_handler.borrow_mut() = Some(lid);
    }

    // Initialize UI language + state
    *syncing.borrow_mut() = true;
    apply_lang_all(*lang_ref.borrow());
    *syncing.borrow_mut() = false;

    *sync_holder.borrow_mut() = Some(sync_all.clone());
    sync_all();

    window.set_child(Some(&outer));
    window.present();
}

/// Resolves `pref` via system/desktop hints, syncs `gtk-application-prefer-dark-theme`,
/// and reloads the active GTK CSS stylesheet (`DARK_CSS` or `LIGHT_CSS`).
fn apply_css_theme(
    provider: &CssProvider,
    pref: ThemePreference,
    is_dark_ref: &Rc<RefCell<bool>>,
) {
    let dark = resolve_is_dark(pref);
    *is_dark_ref.borrow_mut() = dark;
    if let Some(gtk_settings) = gtk4::Settings::default() {
        match pref {
            ThemePreference::System => gtk_settings.reset_property("gtk-application-prefer-dark-theme"),
            ThemePreference::Dark => gtk_settings.set_gtk_application_prefer_dark_theme(true),
            ThemePreference::Light => gtk_settings.set_gtk_application_prefer_dark_theme(false),
        }
    }
    provider.load_from_string(if dark { DARK_CSS } else { LIGHT_CSS });
}

/// Builds a grouped sidebar navigation [`ToggleButton`] switched to `page_name` in `stack`.
fn make_nav_btn(
    icon_name: &str,
    stack: &Stack,
    page_name: &str,
    group: Option<&ToggleButton>,
) -> (ToggleButton, Label) {
    let btn = ToggleButton::new();
    btn.add_css_class("sbx-nav-btn");
    if let Some(g) = group {
        btn.set_group(Some(g));
    }

    let row = GtkBox::new(Orientation::Horizontal, 10);
    let icon = Image::from_icon_name(icon_name);
    let lbl = Label::new(None);
    lbl.set_halign(gtk4::Align::Start);
    lbl.set_hexpand(true);
    row.append(&icon);
    row.append(&lbl);
    btn.set_child(Some(&row));

    let stack_c = stack.clone();
    let name = page_name.to_string();
    btn.connect_toggled(move |b| {
        if b.is_active() {
            stack_c.set_visible_child_name(&name);
        }
    });

    (btn, lbl)
}

/// Invokes `f()` while temporarily blocking `handler` on `widget` to break signal loops.
fn with_blocked_signal<W: IsA<glib::Object>>(
    widget: &W,
    handler: Option<&glib::SignalHandlerId>,
    f: impl FnOnce(),
) {
    if let Some(id) = handler {
        widget.block_signal(id);
    }
    f();
    if let Some(id) = handler {
        widget.unblock_signal(id);
    }
}

/// Updates a GTK DropDown's StringList in place only when option labels actually changed,
/// avoiding ListModel replacement and popup flicker during sync or language updates.
pub(crate) fn sync_dropdown_options(
    dd: &DropDown,
    cache: &RefCell<Vec<String>>,
    options: &[&str],
    selected: usize,
) {
    let changed = {
        let prev = cache.borrow();
        prev.len() != options.len() || prev.iter().zip(options.iter()).any(|(a, b)| a != *b)
    };
    if changed {
        if let Some(model) = dd.model().and_then(|m| m.downcast::<StringList>().ok()) {
            model.splice(0, model.n_items(), options);
        } else {
            dd.set_model(Some(&StringList::new(options)));
        }
        *cache.borrow_mut() = options.iter().map(|s| (*s).to_string()).collect();
    }
    if !options.is_empty() {
        dd.set_selected(selected.min(options.len() - 1) as u32);
    }
}

#[allow(dead_code)]
fn _settings_type_anchor(_: AppSettings) {}
