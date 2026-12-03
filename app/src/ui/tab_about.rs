// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! GTK4 "About & Log Collector" tab implementation.
//!
//! Displays version/license/repository links and runs asynchronous diagnostic
//! log collection with save-to-file (`0600`) and clipboard export controls.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{
    ApplicationWindow, Box as GtkBox, Button, FileDialog, Grid, Label, LinkButton, Orientation,
    ScrolledWindow, TextView, WrapMode, gdk, gio, glib,
};

use crate::alsa_backend::RawControlInfo;
use crate::i18n::text;
use crate::logs::{collect_log_report, save_log_report, suggested_log_filename};
use crate::model::Ae7State;
use crate::settings::Lang;
use crate::{APP_REPO_URL, APP_VERSION};

/// Tracks the current status banner shown next to the log action buttons so
/// switching UI language re-renders the status cleanly without losing context.
#[derive(Clone)]
enum LogUiStatus {
    Empty,
    Collecting,
    Ready,
    Copied,
    Saved,
    Failed(String),
}

/// Widget references returned by [`build_about_tab`] for live re-translation.
#[derive(Clone)]
pub struct AboutTabRefs {
    about_title: Label,
    about_desc: Label,
    version_key: Label,
    version_val: Label,
    frontend_key: Label,
    frontend_val: Label,
    license_key: Label,
    license_val: Label,
    repo_key: Label,
    logs_title: Label,
    logs_desc: Label,
    collect_btn: Button,
    save_btn: Button,
    copy_btn: Button,
    status_lbl: Label,
    status_state: Rc<RefCell<LogUiStatus>>,
    current_lang: Rc<RefCell<Lang>>,
}

/// Appends a left-aligned strong key label alongside `widget` on `row` of `grid`.
fn add_info_row(grid: &Grid, row: i32, widget: &impl IsA<gtk4::Widget>) -> Label {
    let key = Label::new(None);
    key.set_halign(gtk4::Align::Start);
    key.add_css_class("sbx-label-strong");
    grid.attach(&key, 0, row, 1, 1);
    grid.attach(widget, 1, row, 1, 1);
    key
}

/// Renders a localized status badge string corresponding to `status`.
fn render_status_text(status: &LogUiStatus, lang: Lang) -> String {
    let t = text(lang);
    match status {
        LogUiStatus::Empty => t.logs_status_empty.to_string(),
        LogUiStatus::Collecting => t.logs_status_collecting.to_string(),
        LogUiStatus::Ready => t.logs_status_ready.to_string(),
        LogUiStatus::Copied => t.logs_status_copied.to_string(),
        LogUiStatus::Saved => t.logs_status_saved.to_string(),
        LogUiStatus::Failed(err) => format!("Error: {err}"),
    }
}

/// Constructs the About & Log Collector tab widget hierarchy and wires async log collection,
/// clipboard copy, and `FileDialog` save actions.
pub fn build_about_tab(
    window: &ApplicationWindow,
    state_ref: Rc<RefCell<Ae7State>>,
    refresh_raw: Rc<dyn Fn() -> Vec<RawControlInfo>>,
    lang_ref: Rc<RefCell<Lang>>,
) -> (ScrolledWindow, AboutTabRefs) {
    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(16);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    // About Card
    let about_card = GtkBox::new(Orientation::Vertical, 10);
    about_card.add_css_class("sbx-card");
    about_card.add_css_class("sbx-hero-card");

    let about_title = Label::new(None);
    about_title.set_halign(gtk4::Align::Start);
    about_title.add_css_class("sbx-section-title");
    let about_desc = Label::new(None);
    about_desc.set_halign(gtk4::Align::Start);
    about_desc.set_wrap(true);
    about_desc.add_css_class("sbx-muted");
    about_card.append(&about_title);
    about_card.append(&about_desc);

    let grid = Grid::builder()
        .row_spacing(8)
        .column_spacing(18)
        .margin_top(4)
        .build();

    let version_val = Label::new(Some(&format!("v{APP_VERSION}")));
    version_val.set_halign(gtk4::Align::Start);
    version_val.add_css_class("sbx-badge-info");
    let version_key = add_info_row(&grid, 0, &version_val);

    let frontend_val = Label::new(Some("GTK4 (sbx-command)"));
    frontend_val.set_halign(gtk4::Align::Start);
    frontend_val.add_css_class("sbx-muted");
    let frontend_key = add_info_row(&grid, 1, &frontend_val);

    let license_val = Label::new(Some("GPL-2.0-or-later"));
    license_val.set_halign(gtk4::Align::Start);
    license_val.add_css_class("sbx-muted");
    let license_key = add_info_row(&grid, 2, &license_val);

    let repo_link = LinkButton::with_label(APP_REPO_URL, APP_REPO_URL);
    repo_link.set_halign(gtk4::Align::Start);
    let repo_key = add_info_row(&grid, 3, &repo_link);

    about_card.append(&grid);
    root.append(&about_card);

    // Log Collector Card
    let logs_card = GtkBox::new(Orientation::Vertical, 10);
    logs_card.add_css_class("sbx-card");

    let logs_title = Label::new(None);
    logs_title.set_halign(gtk4::Align::Start);
    logs_title.add_css_class("sbx-card-title");
    let logs_desc = Label::new(None);
    logs_desc.set_halign(gtk4::Align::Start);
    logs_desc.set_wrap(true);
    logs_desc.add_css_class("sbx-muted");
    logs_card.append(&logs_title);
    logs_card.append(&logs_desc);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    let collect_btn = Button::new();
    collect_btn.add_css_class("sbx-accent-btn");
    let save_btn = Button::new();
    save_btn.add_css_class("sbx-chip-btn");
    save_btn.set_sensitive(false);
    let copy_btn = Button::new();
    copy_btn.add_css_class("sbx-chip-btn");
    copy_btn.set_sensitive(false);
    btn_row.append(&collect_btn);
    btn_row.append(&save_btn);
    btn_row.append(&copy_btn);
    logs_card.append(&btn_row);

    let status_lbl = Label::new(None);
    status_lbl.set_halign(gtk4::Align::Start);
    status_lbl.set_wrap(true);
    status_lbl.add_css_class("sbx-muted");
    logs_card.append(&status_lbl);

    let text_view = TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(WrapMode::WordChar)
        .top_margin(8)
        .bottom_margin(8)
        .left_margin(10)
        .right_margin(10)
        .build();
    text_view.add_css_class("sbx-log-view");

    let log_scroll = ScrolledWindow::builder()
        .min_content_height(280)
        .vexpand(true)
        .child(&text_view)
        .build();
    logs_card.append(&log_scroll);
    root.append(&logs_card);

    let report_buf: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    let status_state = Rc::new(RefCell::new(LogUiStatus::Empty));
    let current_lang = Rc::new(RefCell::new(*lang_ref.borrow()));

    // Collect Logs in a background thread so UI stays responsive.
    {
        let collect_btn_c = collect_btn.clone();
        let save_btn = save_btn.clone();
        let copy_btn = copy_btn.clone();
        let status_lbl = status_lbl.clone();
        let text_view = text_view.clone();
        let report_buf = report_buf.clone();
        let status_state = status_state.clone();
        let state_ref = state_ref.clone();
        let refresh_raw = refresh_raw.clone();
        let lang_ref = lang_ref.clone();
        let current_lang = current_lang.clone();
        collect_btn.connect_clicked(move |_| {
            let lang = *lang_ref.borrow();
            *current_lang.borrow_mut() = lang;
            *status_state.borrow_mut() = LogUiStatus::Collecting;
            status_lbl.set_text(&render_status_text(&LogUiStatus::Collecting, lang));
            collect_btn_c.set_sensitive(false);

            let state_snap = state_ref.borrow().clone();
            let raw_snap = refresh_raw();
            let (tx, rx) = mpsc::channel::<String>();
            std::thread::spawn(move || {
                let report = collect_log_report(&state_snap, &raw_snap, lang, "GTK4 (sbx-command)");
                let _ = tx.send(report);
            });

            let collect_btn_done = collect_btn_c.clone();
            let save_btn_done = save_btn.clone();
            let copy_btn_done = copy_btn.clone();
            let status_lbl_done = status_lbl.clone();
            let text_view_done = text_view.clone();
            let report_buf_done = report_buf.clone();
            let status_state_done = status_state.clone();
            let current_lang_done = current_lang.clone();
            glib::timeout_add_local(Duration::from_millis(40), move || match rx.try_recv() {
                Ok(report) => {
                    text_view_done.buffer().set_text(&report);
                    *report_buf_done.borrow_mut() = report;
                    *status_state_done.borrow_mut() = LogUiStatus::Ready;
                    status_lbl_done.set_text(&render_status_text(
                        &LogUiStatus::Ready,
                        *current_lang_done.borrow(),
                    ));
                    collect_btn_done.set_sensitive(true);
                    save_btn_done.set_sensitive(true);
                    copy_btn_done.set_sensitive(true);
                    glib::ControlFlow::Break
                }
                Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => {
                    let st = LogUiStatus::Failed("Collector worker terminated".to_string());
                    *status_state_done.borrow_mut() = st.clone();
                    status_lbl_done.set_text(&render_status_text(&st, *current_lang_done.borrow()));
                    collect_btn_done.set_sensitive(true);
                    glib::ControlFlow::Break
                }
            });
        });
    }

    // Copy to Clipboard
    {
        let report_buf = report_buf.clone();
        let status_lbl = status_lbl.clone();
        let status_state = status_state.clone();
        let current_lang = current_lang.clone();
        let lang_ref = lang_ref.clone();
        copy_btn.connect_clicked(move |_| {
            let body = report_buf.borrow().clone();
            if body.is_empty() {
                return;
            }
            if let Some(display) = gdk::Display::default() {
                display.clipboard().set_text(&body);
                let lang = *lang_ref.borrow();
                *current_lang.borrow_mut() = lang;
                *status_state.borrow_mut() = LogUiStatus::Copied;
                status_lbl.set_text(&render_status_text(&LogUiStatus::Copied, lang));
            }
        });
    }

    // Save to File via native FileDialog
    {
        let window_c = window.clone();
        let report_buf = report_buf.clone();
        let status_lbl = status_lbl.clone();
        let status_state = status_state.clone();
        let current_lang = current_lang.clone();
        let lang_ref = lang_ref.clone();
        save_btn.connect_clicked(move |_| {
            let body = report_buf.borrow().clone();
            if body.is_empty() {
                return;
            }
            let lang = *lang_ref.borrow();
            *current_lang.borrow_mut() = lang;
            let dialog = FileDialog::builder()
                .title(text(lang).logs_save_btn)
                .initial_name(suggested_log_filename())
                .build();

            let status_lbl_c = status_lbl.clone();
            let status_state_c = status_state.clone();
            let current_lang_c = current_lang.clone();
            dialog.save(Some(&window_c), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        let st = match save_log_report(&path, &body) {
                            Ok(()) => LogUiStatus::Saved,
                            Err(e) => LogUiStatus::Failed(e),
                        };
                        *status_state_c.borrow_mut() = st.clone();
                        status_lbl_c.set_text(&render_status_text(&st, *current_lang_c.borrow()));
                    }
                }
            });
        });
    }

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&root)
        .build();

    let refs = AboutTabRefs {
        about_title,
        about_desc,
        version_key,
        version_val,
        frontend_key,
        frontend_val,
        license_key,
        license_val,
        repo_key,
        logs_title,
        logs_desc,
        collect_btn,
        save_btn,
        copy_btn,
        status_lbl,
        status_state,
        current_lang,
    };
    (scroller, refs)
}

impl AboutTabRefs {
    /// Updates all labels, button captions, and active log status strings to `lang`.
    pub fn apply_lang(&self, lang: Lang) {
        let t = text(lang);
        *self.current_lang.borrow_mut() = lang;
        self.about_title.set_text(t.about_title);
        self.about_desc.set_text(t.about_desc);
        self.version_key.set_text(t.about_version);
        self.version_val.set_text(&format!("v{APP_VERSION}"));
        self.frontend_key.set_text(t.about_frontend);
        self.frontend_val.set_text("GTK4 (sbx-command)");
        self.license_key.set_text(t.about_license);
        self.license_val.set_text("GPL-2.0-or-later");
        self.repo_key.set_text(t.about_repo);
        self.logs_title.set_text(t.logs_title);
        self.logs_desc.set_text(t.logs_desc);
        self.collect_btn.set_label(t.logs_collect_btn);
        self.save_btn.set_label(t.logs_save_btn);
        self.copy_btn.set_label(t.logs_copy_btn);
        self.status_lbl
            .set_text(&render_status_text(&self.status_state.borrow(), lang));
    }
}
