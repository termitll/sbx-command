// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! GTK4 SBX Acoustic Engine profile manager and DSP effect controls tab.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, DropDown, Entry, FlowBox, Label, Orientation, Scale, ScrolledWindow,
    SelectionMode, StringList, Switch,
};

use crate::alsa_backend::ControlOp;
use crate::i18n::{localize_profile_name, text};
use crate::model::{Ae7State, SbxProfile};
use crate::profiles::{load_all_profiles, save_custom_profile};
use crate::settings::Lang;
use crate::ui::sync_dropdown_options;

/// Widget references returned by [`build_sbx_tab`] for syncing and localization.
#[derive(Clone)]
pub struct SbxTabRefs {
    title: Label,
    sub: Label,
    outfx_lbl: Label,
    outfx_switch: Switch,
    no_hw_banner: Label,
    profile_card: GtkBox,
    prof_hdr: Label,
    profile_entry: Entry,
    save_btn: Button,
    profiles_flow: FlowBox,

    surround_row: GtkBox,
    surround_lbl: Label,
    surround_desc: Label,
    surround_sw: Switch,
    surround_scale: Scale,

    crystalizer_row: GtkBox,
    crystalizer_lbl: Label,
    crystalizer_desc: Label,
    crystalizer_sw: Switch,
    crystalizer_scale: Scale,

    xbass_row: GtkBox,
    xbass_lbl: Label,
    xbass_desc: Label,
    xbass_sw: Switch,
    xbass_scale: Scale,
    xover_lbl: Label,
    xbass_xover_scale: Scale,
    xbass_xover_val: Label,

    smart_row: GtkBox,
    smart_lbl: Label,
    smart_desc: Label,
    smart_vol_sw: Switch,
    smart_vol_scale: Scale,
    mode_lbl: Label,
    smart_vol_mode: DropDown,
    smart_mode_cache: Rc<RefCell<Vec<String>>>,

    dialog_row: GtkBox,
    dialog_lbl: Label,
    dialog_desc: Label,
    dialog_sw: Switch,
    dialog_scale: Scale,

    apply_profile: Rc<dyn Fn(SbxProfile)>,
}

/// Constructs the SBX Acoustic Engine tab (OutFX switch, preset chips, save input, and FX cards).
pub fn build_sbx_tab(
    dispatch: Rc<dyn Fn(ControlOp)>,
    apply_profile: Rc<dyn Fn(SbxProfile)>,
    state_ref: Rc<RefCell<Ae7State>>,
    lang_ref: Rc<RefCell<Lang>>,
    syncing: Rc<RefCell<bool>>,
) -> (ScrolledWindow, SbxTabRefs) {
    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(16);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // Header + Master OutFX toggle
    let header_card = GtkBox::new(Orientation::Horizontal, 12);
    header_card.add_css_class("sbx-card");
    header_card.add_css_class("sbx-hero-card");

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

    let outfx_lbl = Label::new(None);
    outfx_lbl.add_css_class("sbx-label-strong");
    let outfx_switch = Switch::new();
    outfx_switch.set_valign(gtk4::Align::Center);
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        outfx_switch.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(ControlOp::OutFxEnable(active));
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    header_card.append(&title_box);
    header_card.append(&outfx_lbl);
    header_card.append(&outfx_switch);
    root.append(&header_card);

    let no_hw_banner = Label::new(None);
    no_hw_banner.set_halign(gtk4::Align::Start);
    no_hw_banner.set_wrap(true);
    no_hw_banner.add_css_class("sbx-banner-warn");
    no_hw_banner.set_visible(false);
    root.append(&no_hw_banner);

    // Profiles card
    let profile_card = GtkBox::new(Orientation::Vertical, 10);
    profile_card.add_css_class("sbx-card");
    let prof_hdr = Label::new(None);
    prof_hdr.set_halign(gtk4::Align::Start);
    prof_hdr.add_css_class("sbx-card-title");
    profile_card.append(&prof_hdr);

    let profiles_flow = FlowBox::new();
    profiles_flow.set_selection_mode(SelectionMode::None);
    profiles_flow.set_row_spacing(6);
    profiles_flow.set_column_spacing(6);
    profiles_flow.set_homogeneous(false);
    profile_card.append(&profiles_flow);

    let save_row = GtkBox::new(Orientation::Horizontal, 8);
    let profile_entry = Entry::new();
    profile_entry.set_hexpand(true);
    let save_btn = Button::new();
    save_btn.add_css_class("sbx-accent-btn");
    {
        let state_ref = state_ref.clone();
        let profiles_flow = profiles_flow.clone();
        let apply_profile_c = apply_profile.clone();
        let profile_entry = profile_entry.clone();
        let lang_ref = lang_ref.clone();
        save_btn.connect_clicked(move |_| {
            let name = profile_entry.text().trim().to_string();
            if name.is_empty() {
                return;
            }
            let prof = state_ref.borrow().to_profile(&name);
            if save_custom_profile(&prof).is_ok() {
                profile_entry.set_text("");
                let all = load_all_profiles();
                populate_profile_buttons(&profiles_flow, &all, &apply_profile_c, *lang_ref.borrow());
            }
        });
    }
    save_row.append(&profile_entry);
    save_row.append(&save_btn);
    profile_card.append(&save_row);
    root.append(&profile_card);

    // Individual SBX sliders
    let (surround_row, surround_lbl, surround_desc, surround_sw, surround_scale, _) =
        make_fx_slider_row(
            0.0,
            100.0,
            1.0,
            "%",
            {
                let dispatch = dispatch.clone();
                let syncing = syncing.clone();
                move |on| {
                    if !*syncing.borrow() {
                        dispatch(ControlOp::SurroundOn(on));
                    }
                }
            },
            {
                let dispatch = dispatch.clone();
                let syncing = syncing.clone();
                move |v| {
                    if !*syncing.borrow() {
                        dispatch(ControlOp::SurroundLevel(v as i64));
                    }
                }
            },
        );
    root.append(&surround_row);

    let (
        crystalizer_row,
        crystalizer_lbl,
        crystalizer_desc,
        crystalizer_sw,
        crystalizer_scale,
        _,
    ) = make_fx_slider_row(
        0.0,
        100.0,
        1.0,
        "%",
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |on| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::CrystalizerOn(on));
                }
            }
        },
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |v| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::CrystalizerLevel(v as i64));
                }
            }
        },
    );
    root.append(&crystalizer_row);

    // X-Bass (level + crossover)
    let (xbass_row, xbass_lbl, xbass_desc, xbass_sw, xbass_scale, _) = make_fx_slider_row(
        0.0,
        100.0,
        1.0,
        "%",
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |on| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::XBassOn(on));
                }
            }
        },
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |v| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::XBassLevel(v as i64));
                }
            }
        },
    );
    let xover_box = GtkBox::new(Orientation::Horizontal, 10);
    let xover_lbl = Label::new(None);
    xover_lbl.add_css_class("sbx-muted");
    let xbass_xover_scale = Scale::with_range(Orientation::Horizontal, 1.0, 100.0, 1.0);
    xbass_xover_scale.set_hexpand(true);
    let xbass_xover_val = Label::new(Some("80 Hz"));
    xbass_xover_val.set_width_chars(8);
    xbass_xover_val.add_css_class("sbx-value");
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let xover_lbl_val = xbass_xover_val.clone();
        xbass_xover_scale.connect_value_changed(move |sc| {
            let step = sc.value().round() as i64;
            xover_lbl_val.set_text(&format!("{} Hz", step * 10));
            if !*syncing.borrow() {
                dispatch(ControlOp::XBassXover(step));
            }
        });
    }
    xover_box.append(&xover_lbl);
    xover_box.append(&xbass_xover_scale);
    xover_box.append(&xbass_xover_val);
    xbass_row.append(&xover_box);
    root.append(&xbass_row);

    // Smart Volume + Mode dropdown
    let (smart_row, smart_lbl, smart_desc, smart_vol_sw, smart_vol_scale, _) =
        make_fx_slider_row(
            0.0,
            100.0,
            1.0,
            "%",
            {
                let dispatch = dispatch.clone();
                let syncing = syncing.clone();
                move |on| {
                    if !*syncing.borrow() {
                        dispatch(ControlOp::SmartVolOn(on));
                    }
                }
            },
            {
                let dispatch = dispatch.clone();
                let syncing = syncing.clone();
                move |v| {
                    if !*syncing.borrow() {
                        dispatch(ControlOp::SmartVolLevel(v as i64));
                    }
                }
            },
        );
    let mode_row = GtkBox::new(Orientation::Horizontal, 10);
    let mode_lbl = Label::new(None);
    mode_lbl.add_css_class("sbx-muted");
    let smart_vol_mode = DropDown::new(Some(StringList::new(&["Normal"])), gtk4::Expression::NONE);
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        smart_vol_mode.connect_selected_notify(move |dd| {
            if !*syncing.borrow() {
                dispatch(ControlOp::SmartVolMode(dd.selected() as usize));
            }
        });
    }
    mode_row.append(&mode_lbl);
    mode_row.append(&smart_vol_mode);
    smart_row.append(&mode_row);
    root.append(&smart_row);

    // Dialog+
    let (dialog_row, dialog_lbl, dialog_desc, dialog_sw, dialog_scale, _) = make_fx_slider_row(
        0.0,
        100.0,
        1.0,
        "%",
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |on| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::DialogPlusOn(on));
                }
            }
        },
        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            move |v| {
                if !*syncing.borrow() {
                    dispatch(ControlOp::DialogPlusLevel(v as i64));
                }
            }
        },
    );
    root.append(&dialog_row);

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&root)
        .build();

    let refs = SbxTabRefs {
        title,
        sub,
        outfx_lbl,
        outfx_switch,
        no_hw_banner,
        profile_card,
        prof_hdr,
        profile_entry,
        save_btn,
        profiles_flow,
        surround_row,
        surround_lbl,
        surround_desc,
        surround_sw,
        surround_scale,
        crystalizer_row,
        crystalizer_lbl,
        crystalizer_desc,
        crystalizer_sw,
        crystalizer_scale,
        xbass_row,
        xbass_lbl,
        xbass_desc,
        xbass_sw,
        xbass_scale,
        xover_lbl,
        xbass_xover_scale,
        xbass_xover_val,
        smart_row,
        smart_lbl,
        smart_desc,
        smart_vol_sw,
        smart_vol_scale,
        mode_lbl,
        smart_vol_mode,
        smart_mode_cache: Rc::new(RefCell::new(vec!["Normal".to_string()])),
        dialog_row,
        dialog_lbl,
        dialog_desc,
        dialog_sw,
        dialog_scale,
        apply_profile,
    };
    (scroller, refs)
}

impl SbxTabRefs {
    /// Applies localized effect descriptions, Smart Volume mode items, and preset button labels.
    pub fn apply_lang(&self, lang: Lang, selected_mode: usize) {
        let t = text(lang);
        self.title.set_text(t.sbx_title);
        self.sub.set_text(t.sbx_desc);
        self.outfx_lbl.set_text(t.sbx_engine_toggle);
        self.no_hw_banner.set_text(t.sbx_no_hw_banner);
        self.prof_hdr.set_text(t.sbx_profiles);
        self.profile_entry
            .set_placeholder_text(Some(t.sbx_profile_placeholder));
        self.save_btn.set_label(t.sbx_save_profile);

        self.surround_lbl.set_text(t.fx_surround);
        self.surround_desc.set_text(t.fx_surround_desc);
        self.crystalizer_lbl.set_text(t.fx_crystalizer);
        self.crystalizer_desc.set_text(t.fx_crystalizer_desc);
        self.xbass_lbl.set_text(t.fx_xbass);
        self.xbass_desc.set_text(t.fx_xbass_desc);
        self.xover_lbl.set_text(t.fx_xbass_xover);
        self.smart_lbl.set_text(t.fx_smart_vol);
        self.smart_desc.set_text(t.fx_smart_vol_desc);
        self.mode_lbl.set_text(t.fx_smart_vol_mode);
        self.dialog_lbl.set_text(t.fx_dialog_plus);
        self.dialog_desc.set_text(t.fx_dialog_plus_desc);

        sync_dropdown_options(
            &self.smart_vol_mode,
            &self.smart_mode_cache,
            &t.smart_vol_modes,
            selected_mode,
        );

        let all = load_all_profiles();
        populate_profile_buttons(&self.profiles_flow, &all, &self.apply_profile, lang);
    }

    /// Synchronizes all SBX toggles, sliders, X-Bass crossover readout, and hardware availability.
    pub fn sync(&self, s: &Ae7State) {
        let hw_sbx = s.caps.has_sbx_dsp;
        self.no_hw_banner.set_visible(!hw_sbx);
        self.outfx_switch.set_sensitive(hw_sbx);
        for w in [
            &self.profile_card,
            &self.surround_row,
            &self.crystalizer_row,
            &self.xbass_row,
            &self.smart_row,
            &self.dialog_row,
        ] {
            w.set_sensitive(hw_sbx);
        }

        self.outfx_switch.set_active(s.out_fx_enabled);
        self.surround_sw.set_active(s.surround_on);
        self.surround_scale.set_value(s.surround_level as f64);
        self.crystalizer_sw.set_active(s.crystalizer_on);
        self.crystalizer_scale
            .set_value(s.crystalizer_level as f64);
        self.xbass_sw.set_active(s.xbass_on);
        self.xbass_scale.set_value(s.xbass_level as f64);
        self.xbass_xover_scale.set_value(s.xbass_xover_step as f64);
        self.xbass_xover_val
            .set_text(&format!("{} Hz", s.xbass_xover_step * 10));
        self.smart_vol_sw.set_active(s.smart_vol_on);
        self.smart_vol_scale.set_value(s.smart_vol_level as f64);
        self.smart_vol_mode.set_selected(s.smart_vol_mode as u32);
        self.dialog_sw.set_active(s.dialog_plus_on);
        self.dialog_scale.set_value(s.dialog_plus_level as f64);
    }
}

/// Rebuilds the clickable flow box of built-in and saved custom profile chips for `lang`.
fn populate_profile_buttons(
    container: &FlowBox,
    profiles: &[SbxProfile],
    apply_profile: &Rc<dyn Fn(SbxProfile)>,
    lang: Lang,
) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
    for prof in profiles {
        let label = localize_profile_name(lang, &prof.name);
        let btn = Button::with_label(&label);
        btn.add_css_class("sbx-chip-btn");
        let prof_clone = prof.clone();
        let apply = apply_profile.clone();
        btn.connect_clicked(move |_| apply(prof_clone.clone()));
        container.insert(&btn, -1);
    }
}

/// Reusable card builder displaying a title, muted subtitle, unit readout label,
/// toggle [`Switch`], and value [`Scale`] slider (shared with the Recording tab).
pub fn make_fx_slider_row<FT, FS>(
    min: f64,
    max: f64,
    step: f64,
    unit: &str,
    on_toggle: FT,
    on_slide: FS,
) -> (GtkBox, Label, Label, Switch, Scale, Label)
where
    FT: Fn(bool) + 'static,
    FS: Fn(f64) + 'static,
{
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("sbx-card");

    let top = GtkBox::new(Orientation::Horizontal, 10);
    let text_col = GtkBox::new(Orientation::Vertical, 2);
    text_col.set_hexpand(true);
    let lbl = Label::new(None);
    lbl.set_halign(gtk4::Align::Start);
    lbl.add_css_class("sbx-card-title");
    let sub = Label::new(None);
    sub.set_halign(gtk4::Align::Start);
    sub.set_wrap(true);
    sub.add_css_class("sbx-muted");
    text_col.append(&lbl);
    text_col.append(&sub);

    let val_lbl = Label::new(Some(&format!("{:.0} {}", min, unit)));
    val_lbl.set_width_chars(8);
    val_lbl.add_css_class("sbx-value");

    let sw = Switch::new();
    sw.set_valign(gtk4::Align::Center);
    sw.connect_state_set(move |_, active| {
        on_toggle(active);
        gtk4::glib::Propagation::Proceed
    });

    top.append(&text_col);
    top.append(&val_lbl);
    top.append(&sw);
    card.append(&top);

    let scale = Scale::with_range(Orientation::Horizontal, min, max, step);
    scale.set_hexpand(true);
    {
        let val_lbl = val_lbl.clone();
        let unit = unit.to_string();
        scale.connect_value_changed(move |sc| {
            let v = sc.value().round();
            val_lbl.set_text(&format!("{v:.0} {unit}"));
            on_slide(v);
        });
    }
    card.append(&scale);

    (card, lbl, sub, sw, scale, val_lbl)
}
