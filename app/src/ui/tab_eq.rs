use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    Box as GtkBox, Button, DrawingArea, DropDown, Label, Orientation, Scale, ScrolledWindow,
    StringList, Switch,
};

use crate::alsa_backend::ControlOp;
use crate::i18n::text;
use crate::model::{Ae7State, EQ_BAND_LABELS};
use crate::settings::Lang;
use crate::ui::eq_curve::build_eq_curve_widget;

#[derive(Clone)]
pub struct EqTabRefs {
    title: Label,
    sub: Label,
    eq_banner: Label,
    reset_btn: Button,
    eq_sw: Switch,
    preset_dd: DropDown,
    preamp_lbl: Label,
    preamp_scale: Scale,
    preamp_val: Label,
    preamp_hint: Label,
    band_scales: Vec<Scale>,
    band_vals: Vec<Label>,
    curve: DrawingArea,
}

pub fn build_eq_tab(
    dispatch: Rc<dyn Fn(ControlOp)>,
    state_ref: Rc<RefCell<Ae7State>>,
    is_dark: Rc<RefCell<bool>>,
    syncing: Rc<RefCell<bool>>,
) -> (ScrolledWindow, EqTabRefs) {
    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(16);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // Header
    let header = GtkBox::new(Orientation::Horizontal, 12);
    header.add_css_class("sbx-card");
    header.add_css_class("sbx-hero-card");

    let title_box = GtkBox::new(Orientation::Vertical, 2);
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

    let preset_dd = DropDown::new(Some(StringList::new(&["Flat"])), gtk4::Expression::NONE);
    preset_dd.set_valign(gtk4::Align::Center);

    let eq_sw = Switch::new();
    eq_sw.set_valign(gtk4::Align::Center);

    let reset_btn = Button::new();
    reset_btn.add_css_class("sbx-chip-btn");

    header.append(&title_box);
    header.append(&preset_dd);
    header.append(&reset_btn);
    header.append(&eq_sw);
    root.append(&header);

    let eq_banner = Label::new(None);
    eq_banner.set_halign(gtk4::Align::Start);
    eq_banner.set_wrap(true);
    eq_banner.add_css_class("sbx-banner-warn");
    eq_banner.set_visible(false);
    root.append(&eq_banner);

    // Frequency response curve
    let curve_card = GtkBox::new(Orientation::Vertical, 8);
    curve_card.add_css_class("sbx-card");
    let curve = build_eq_curve_widget(state_ref.clone(), is_dark);
    curve_card.append(&curve);
    root.append(&curve_card);

    // Sliders card: Preamp + 10 vertical EQ sliders
    let sliders_card = GtkBox::new(Orientation::Vertical, 10);
    sliders_card.add_css_class("sbx-card");

    let preamp_hint = Label::new(None);
    preamp_hint.set_halign(gtk4::Align::Start);
    preamp_hint.add_css_class("sbx-muted");
    sliders_card.append(&preamp_hint);

    let cols = GtkBox::new(Orientation::Horizontal, 8);
    cols.set_homogeneous(true);

    // Preamp column
    let preamp_col = GtkBox::new(Orientation::Vertical, 6);
    let preamp_val = Label::new(Some("0 dB"));
    preamp_val.add_css_class("sbx-value");
    let preamp_scale = Scale::with_range(Orientation::Vertical, -24.0, 24.0, 1.0);
    preamp_scale.set_inverted(true);
    preamp_scale.set_vexpand(true);
    preamp_scale.set_size_request(-1, 210);
    let preamp_lbl = Label::new(None);
    preamp_lbl.add_css_class("sbx-label-strong");
    preamp_col.append(&preamp_val);
    preamp_col.append(&preamp_scale);
    preamp_col.append(&preamp_lbl);
    cols.append(&preamp_col);

    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let preamp_val = preamp_val.clone();
        let curve = curve.clone();
        preamp_scale.connect_value_changed(move |sc| {
            let db = sc.value().round() as i64;
            preamp_val.set_text(&format!("{db:+} dB"));
            if !*syncing.borrow() {
                dispatch(ControlOp::EqPreampDb(db));
            }
            curve.queue_draw();
        });
    }

    let mut band_scales = Vec::with_capacity(10);
    let mut band_vals = Vec::with_capacity(10);
    for (idx, freq_lbl) in EQ_BAND_LABELS.iter().enumerate() {
        let col = GtkBox::new(Orientation::Vertical, 6);
        let val_lbl = Label::new(Some("0 dB"));
        val_lbl.add_css_class("sbx-value");
        let sc = Scale::with_range(Orientation::Vertical, -24.0, 24.0, 1.0);
        sc.set_inverted(true);
        sc.set_vexpand(true);
        sc.set_size_request(-1, 210);
        let f_lbl = Label::new(Some(freq_lbl));
        f_lbl.add_css_class("sbx-muted");

        {
            let dispatch = dispatch.clone();
            let syncing = syncing.clone();
            let val_lbl = val_lbl.clone();
            let curve = curve.clone();
            sc.connect_value_changed(move |scale| {
                let db = scale.value().round() as i64;
                val_lbl.set_text(&format!("{db:+} dB"));
                if !*syncing.borrow() {
                    dispatch(ControlOp::EqBandDb(idx, db));
                }
                curve.queue_draw();
            });
        }

        col.append(&val_lbl);
        col.append(&sc);
        col.append(&f_lbl);
        cols.append(&col);
        band_scales.push(sc);
        band_vals.push(val_lbl);
    }

    sliders_card.append(&cols);
    root.append(&sliders_card);

    // Wire header actions
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        let curve = curve.clone();
        eq_sw.connect_state_set(move |_, active| {
            if !*syncing.borrow() {
                dispatch(ControlOp::EqOn(active));
            }
            curve.queue_draw();
            gtk4::glib::Propagation::Proceed
        });
    }
    {
        let dispatch = dispatch.clone();
        let syncing = syncing.clone();
        preset_dd.connect_selected_notify(move |dd| {
            if !*syncing.borrow() {
                dispatch(ControlOp::EqPreset(dd.selected() as usize));
            }
        });
    }
    {
        let dispatch = dispatch.clone();
        let state_ref = state_ref.clone();
        reset_btn.connect_clicked(move |_| {
            if state_ref.borrow().caps.has_eq_preamp {
                dispatch(ControlOp::EqPreampDb(0));
            }
            for i in 0..10 {
                dispatch(ControlOp::EqBandDb(i, 0));
            }
        });
    }

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&root)
        .build();

    let refs = EqTabRefs {
        title,
        sub,
        eq_banner,
        reset_btn,
        eq_sw,
        preset_dd,
        preamp_lbl,
        preamp_scale,
        preamp_val,
        preamp_hint,
        band_scales,
        band_vals,
        curve,
    };
    (scroller, refs)
}

impl EqTabRefs {
    pub fn apply_lang(&self, lang: Lang, s: &Ae7State) {
        let t = text(lang);
        self.title.set_text(t.eq_title);
        self.sub.set_text(t.eq_desc);
        self.eq_banner.set_text(t.eq_no_hw_banner);
        self.reset_btn.set_label(t.eq_reset_flat);
        self.preamp_lbl.set_text(t.eq_preamp);
        self.preset_dd
            .set_model(Some(&StringList::new(&t.eq_presets)));
        self.preset_dd.set_selected(s.eq_preset as u32);
        self.preamp_hint.set_visible(s.caps.has_hardware_eq);
        self.preamp_hint.set_text(if s.caps.has_eq_preamp {
            t.eq_preamp_ok
        } else {
            t.eq_preamp_missing
        });
    }

    pub fn redraw_curve(&self) {
        self.curve.queue_draw();
    }

    pub fn sync(&self, s: &Ae7State, lang: Lang) {
        let t = text(lang);
        let hw_eq = s.caps.has_hardware_eq;
        self.eq_banner.set_visible(!hw_eq);
        self.eq_sw.set_sensitive(hw_eq);
        self.preset_dd.set_sensitive(hw_eq);
        self.reset_btn.set_sensitive(hw_eq);

        self.eq_sw.set_active(s.eq_on);
        self.preset_dd.set_selected(s.eq_preset as u32);
        self.preamp_scale.set_sensitive(hw_eq && s.caps.has_eq_preamp);
        self.preamp_scale.set_value(s.eq_preamp_db as f64);
        self.preamp_val.set_text(&format!("{:+} dB", s.eq_preamp_db));
        self.preamp_hint.set_visible(hw_eq);
        self.preamp_hint.set_text(if s.caps.has_eq_preamp {
            t.eq_preamp_ok
        } else {
            t.eq_preamp_missing
        });

        for (i, sc) in self.band_scales.iter().enumerate() {
            let db = s.eq_bands_db[i];
            sc.set_sensitive(hw_eq);
            sc.set_value(db as f64);
            self.band_vals[i].set_text(&format!("{db:+} dB"));
        }
        self.curve.queue_draw();
    }
}
