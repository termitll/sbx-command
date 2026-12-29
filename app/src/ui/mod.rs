// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Pure-Rust DE-agnostic desktop frontend powered by `iced` (`tiny-skia` software renderer).
//!
//! Coordinates the header bar (status, theme selector, 13-language selector),
//! branded sidebar navigation, persistent Speaker/Headphone/Direct/Master footer,
//! and six functional tabs without any GTK or Qt runtime dependencies.

pub mod eq_curve;
pub mod icons;
pub mod style;
pub mod tab_about;
pub mod tab_eq;
pub mod tab_mixer;
pub mod tab_playback;
pub mod tab_recording;
pub mod tab_sbx;

use std::process::Command;
use std::time::Duration;

use iced::widget::{
    Space, canvas, column, container, row, rule, scrollable, text, text_editor, tooltip,
};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Size, Subscription, Task, Theme, border,
    clipboard, window,
};

use crate::APP_REPO_URL;
use crate::alsa_backend::{
    AudioBackend, ControlOp, RawControlInfo, create_backend_with_demo_model,
};
use crate::diagnostics::{CheckStatus, DiagnosticItem, collect_diagnostics};
use crate::i18n::text as i18n_text;
use crate::logs::{collect_log_report, save_log_report, suggested_log_filename};
use crate::model::{Ae7State, CardModel, DriverFamily, SbxProfile, master_percent};
use crate::profiles::{load_all_profiles, save_custom_profile};
use crate::settings::{
    AppSettings, Lang, LangPreference, ThemePreference, load_settings, resolve_is_dark,
    save_settings,
};
use crate::ui::style::{
    LogStatus, Message, NavTab, Palette, badge, chip_button, nav_button, styled_slider,
    styled_toggler,
};

/// Startup configuration passed from CLI arguments into the `iced` application.
#[derive(Debug, Clone)]
pub struct LaunchConfig {
    pub preferred_card: Option<String>,
    pub force_demo: bool,
    pub demo_model: CardModel,
    pub forced_lang: Option<LangPreference>,
}

/// Launches the unified pure-Rust `iced` desktop UI.
pub fn run_gui(cfg: LaunchConfig) -> iced::Result {
    let mut initial_settings = load_settings();
    if let Some(l) = cfg.forced_lang {
        initial_settings.lang = l;
    }

    let mut win = window::Settings {
        size: Size::new(1140.0, 760.0),
        min_size: Some(Size::new(940.0, 620.0)),
        ..window::Settings::default()
    };
    #[cfg(target_os = "linux")]
    {
        win.platform_specific.application_id = "sbx-command".to_string();
    }

    iced::application(move || SbxApp::boot(cfg.clone(), initial_settings.clone()), SbxApp::update, SbxApp::view)
        .title(SbxApp::title)
        .theme(SbxApp::theme)
        .style(SbxApp::window_style)
        .subscription(SbxApp::subscription)
        .window(win)
        .centered()
        .run()
}

struct SbxApp {
    preferred_card: Option<String>,
    force_demo: bool,
    demo_model: CardModel,
    backend: Box<dyn AudioBackend>,
    state: Ae7State,
    raw_controls: Vec<RawControlInfo>,
    diag_items: Vec<DiagnosticItem>,
    settings: AppSettings,
    system_dark: Option<bool>,
    lang: Lang,
    theme_picker_open: bool,
    lang_picker_open: bool,
    active_tab: NavTab,
    last_error: Option<String>,
    test_status: String,
    profiles: Vec<SbxProfile>,
    profile_input: String,
    eq_curve_cache: canvas::Cache,
    preamp_seq: u64,
    band_seqs: [u64; 10],
    log_text: String,
    log_content: text_editor::Content,
    log_status: LogStatus,
}

impl SbxApp {
    fn boot(cfg: LaunchConfig, settings: AppSettings) -> (Self, Task<Message>) {
        let backend = create_backend_with_demo_model(
            cfg.preferred_card.as_deref(),
            cfg.force_demo,
            cfg.demo_model,
        );
        let state = backend.state().clone();
        let raw_controls = backend.raw_controls();
        let lang = settings.lang.resolve();
        let diag_items = collect_diagnostics(&state, lang);
        let profiles = load_all_profiles();

        let app = Self {
            preferred_card: cfg.preferred_card,
            force_demo: cfg.force_demo,
            demo_model: cfg.demo_model,
            backend,
            state,
            raw_controls,
            diag_items,
            settings,
            system_dark: None,
            lang,
            theme_picker_open: false,
            lang_picker_open: false,
            active_tab: NavTab::Playback,
            last_error: None,
            test_status: String::new(),
            profiles,
            profile_input: String::new(),
            eq_curve_cache: canvas::Cache::new(),
            preamp_seq: 0,
            band_seqs: [0; 10],
            log_text: String::new(),
            log_content: text_editor::Content::new(),
            log_status: LogStatus::Empty,
        };
        (app, Task::none())
    }

    fn is_dark(&self) -> bool {
        match self.settings.theme {
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
            ThemePreference::System => self
                .system_dark
                .unwrap_or_else(|| resolve_is_dark(ThemePreference::System)),
        }
    }

    fn palette(&self) -> Palette {
        Palette::for_mode(self.is_dark())
    }

    fn title(&self) -> String {
        let t = i18n_text(self.lang);
        format!("{} — {}", t.app_title, self.state.model_title)
    }

    fn theme(&self) -> Theme {
        if self.is_dark() {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn window_style(&self, _theme: &Theme) -> iced::theme::Style {
        let pal = self.palette();
        iced::theme::Style {
            background_color: pal.bg,
            text_color: pal.text_primary,
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::system::theme_changes().map(Message::SystemThemeChanged)
    }

    fn sync_from_backend(&mut self) {
        self.state = self.backend.state().clone();
        self.raw_controls = self.backend.raw_controls();
        self.diag_items = collect_diagnostics(&self.state, self.lang);
        self.eq_curve_cache.clear();
    }

    fn apply_control(&mut self, op: ControlOp) {
        let res = self.backend.apply(op);
        match res {
            Ok(()) => self.last_error = None,
            Err(e) => self.last_error = Some(format!("Error: {e}")),
        }
        self.sync_from_backend();
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                Task::none()
            }
            Message::ToggleThemePicker => {
                self.theme_picker_open = !self.theme_picker_open;
                if self.theme_picker_open {
                    self.lang_picker_open = false;
                }
                Task::none()
            }
            Message::SelectTheme(pref) => {
                self.settings.theme = pref;
                self.theme_picker_open = false;
                save_settings(&self.settings);
                self.eq_curve_cache.clear();
                Task::none()
            }
            Message::ToggleLangPicker => {
                self.lang_picker_open = !self.lang_picker_open;
                if self.lang_picker_open {
                    self.theme_picker_open = false;
                }
                Task::none()
            }
            Message::SelectLang(pref) => {
                self.settings.lang = pref;
                self.lang = pref.resolve();
                self.lang_picker_open = false;
                save_settings(&self.settings);
                self.diag_items = collect_diagnostics(&self.state, self.lang);
                Task::none()
            }
            Message::SystemThemeChanged(mode) => {
                self.system_dark = match mode {
                    iced::theme::Mode::Dark => Some(true),
                    iced::theme::Mode::Light => Some(false),
                    iced::theme::Mode::None => None,
                };
                self.eq_curve_cache.clear();
                Task::none()
            }
            Message::ApplyOp(op) => {
                self.apply_control(op);
                Task::none()
            }
            Message::ApplyProfile(idx) => {
                if let Some(prof) = self.profiles.get(idx).cloned() {
                    let res = self.backend.apply_profile(&prof);
                    match res {
                        Ok(()) => self.last_error = None,
                        Err(e) => self.last_error = Some(format!("Error: {e}")),
                    }
                    self.sync_from_backend();
                }
                Task::none()
            }
            Message::ProfileInputChanged(val) => {
                self.profile_input = val;
                Task::none()
            }
            Message::SaveCustomProfile => {
                let name = self.profile_input.trim().to_string();
                if name.is_empty() || !self.state.caps.has_sbx_dsp {
                    return Task::none();
                }
                let prof = self.state.to_profile(&name);
                if save_custom_profile(&prof).is_ok() {
                    self.profile_input.clear();
                    self.profiles = load_all_profiles();
                }
                Task::none()
            }
            Message::EqPreampChanged(db) => {
                self.state.eq_preamp_db = db;
                self.preamp_seq = self.preamp_seq.wrapping_add(1);
                let seq = self.preamp_seq;
                self.eq_curve_cache.clear();
                Task::perform(sleep_ms(45), move |()| Message::EqPreampDebounced(db, seq))
            }
            Message::EqPreampDebounced(db, seq) => {
                if seq == self.preamp_seq {
                    self.apply_control(ControlOp::EqPreampDb(db));
                }
                Task::none()
            }
            Message::EqPreampCommit => {
                self.preamp_seq = self.preamp_seq.wrapping_add(1);
                self.apply_control(ControlOp::EqPreampDb(self.state.eq_preamp_db));
                Task::none()
            }
            Message::EqBandChanged(idx, db) => {
                if idx < 10 {
                    self.state.eq_bands_db[idx] = db;
                    self.band_seqs[idx] = self.band_seqs[idx].wrapping_add(1);
                    let seq = self.band_seqs[idx];
                    self.eq_curve_cache.clear();
                    return Task::perform(sleep_ms(45), move |()| {
                        Message::EqBandDebounced(idx, db, seq)
                    });
                }
                Task::none()
            }
            Message::EqBandDebounced(idx, db, seq) => {
                if idx < 10 && seq == self.band_seqs[idx] {
                    self.apply_control(ControlOp::EqBandDb(idx, db));
                }
                Task::none()
            }
            Message::EqBandCommit(idx) => {
                if idx < 10 {
                    self.band_seqs[idx] = self.band_seqs[idx].wrapping_add(1);
                    self.apply_control(ControlOp::EqBandDb(idx, self.state.eq_bands_db[idx]));
                }
                Task::none()
            }
            Message::RefreshHardware => {
                self.backend = create_backend_with_demo_model(
                    self.preferred_card.as_deref(),
                    self.force_demo,
                    self.demo_model,
                );
                self.last_error = None;
                self.sync_from_backend();
                Task::none()
            }
            Message::ReloadRawControls => {
                self.raw_controls = self.backend.raw_controls();
                Task::none()
            }
            Message::RunSpeakerTest => {
                let t = i18n_text(self.lang);
                if self.state.is_demo {
                    self.test_status = t.pb_test_demo.to_string();
                    return Task::none();
                }
                let card_idx = self.state.card_index.unwrap_or(0);
                let dev = format!("plughw:{card_idx},0");
                match Command::new("speaker-test")
                    .args(["-D", &dev, "-c", "2", "-l", "1", "-t", "wav"])
                    .spawn()
                {
                    Ok(_) => self.test_status = format!("{} {dev}...", t.pb_test_playing),
                    Err(e) => self.test_status = format!("speaker-test failed: {e}"),
                }
                Task::none()
            }
            Message::CollectLogs => {
                self.log_status = LogStatus::Collecting;
                let state_snap = self.state.clone();
                let raw_snap = self.raw_controls.clone();
                let lang = self.lang;
                Task::perform(
                    offload_blocking(move || {
                        collect_log_report(&state_snap, &raw_snap, lang, "Pure Rust / iced (sbx-command)")
                    }),
                    Message::LogsCollected,
                )
            }
            Message::LogsCollected(report) => {
                self.log_content = text_editor::Content::with_text(&report);
                self.log_text = report;
                self.log_status = LogStatus::Ready;
                Task::none()
            }
            Message::CopyLogs => {
                if self.log_text.is_empty() {
                    return Task::none();
                }
                self.log_status = LogStatus::Copied;
                clipboard::write(self.log_text.clone())
            }
            Message::SaveLogsRequested => {
                if self.log_text.is_empty() {
                    return Task::none();
                }
                let body = self.log_text.clone();
                let title = i18n_text(self.lang).logs_save_btn.to_string();
                let fname = suggested_log_filename();
                Task::perform(
                    async move {
                        let file = rfd::AsyncFileDialog::new()
                            .set_title(&title)
                            .set_file_name(&fname)
                            .save_file()
                            .await?;
                        let path = file.path().to_path_buf();
                        let res = save_log_report(&path, &body)
                            .map(|()| path.display().to_string());
                        Some(res)
                    },
                    Message::LogsSaved,
                )
            }
            Message::LogsSaved(res) => {
                match res {
                    Some(Ok(_path)) => self.log_status = LogStatus::Saved,
                    Some(Err(err)) => self.log_status = LogStatus::Failed(err),
                    None => {}
                }
                Task::none()
            }
            Message::LogEditorAction(action) => {
                // Keep log viewer strictly read-only while preserving mouse selection and Ctrl+C copy.
                if !action.is_edit() {
                    self.log_content.perform(action);
                }
                Task::none()
            }
            Message::OpenRepoUrl => {
                let _ = Command::new("xdg-open").arg(APP_REPO_URL).spawn();
                clipboard::write(APP_REPO_URL.to_string())
            }
            Message::Noop => Task::none(),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let pal = self.palette();
        let t = i18n_text(self.lang);

        // Top Header Bar (matches sbx-command-win symmetric layout + inline clipped pickers)
        let left_slot: Element<'_, Message> = if let Some(err) = &self.last_error {
            text(err.as_str())
                .size(12.0)
                .color(pal.warn_fg)
                .wrapping(text::Wrapping::None)
                .into()
        } else {
            Space::new().width(Length::Fill).into()
        };

        let cur_theme_lbl = match self.settings.theme {
            ThemePreference::System => t.theme_system,
            ThemePreference::Dark => t.theme_dark,
            ThemePreference::Light => t.theme_light,
        };
        let cur_lang_lbl = match self.settings.lang.to_lang() {
            None => t.lang_system,
            Some(l) => l.display_name(),
        };

        let header_bar = container(
            row![
                container(left_slot).width(Length::FillPortion(1)).clip(true),
                column![
                    text(t.app_title).size(13.5).color(pal.text_primary),
                    text(t.app_subtitle).size(11.0).color(pal.text_muted),
                ]
                .align_x(Alignment::Center)
                .width(Length::Shrink),
                row![
                    Space::new().width(Length::Fill),
                    text(t.theme_label).size(11.5).color(pal.text_muted),
                    chip_button(
                        pal,
                        format!(
                            "{cur_theme_lbl}  {}",
                            if self.theme_picker_open { "▲" } else { "▼" }
                        ),
                        self.theme_picker_open,
                        true,
                        Message::ToggleThemePicker,
                    ),
                    text(t.lang_label).size(11.5).color(pal.text_muted),
                    chip_button(
                        pal,
                        format!(
                            "{cur_lang_lbl}  {}",
                            if self.lang_picker_open { "▲" } else { "▼" }
                        ),
                        self.lang_picker_open,
                        true,
                        Message::ToggleLangPicker,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::FillPortion(1)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([8, 16])
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.header_bg)),
            ..Default::default()
        });

        let picker_drawer: Option<Element<'_, Message>> = if self.theme_picker_open {
            let mut r = row![Space::new().width(Length::Fill)].spacing(8);
            for pref in [
                ThemePreference::System,
                ThemePreference::Dark,
                ThemePreference::Light,
            ] {
                let lbl = match pref {
                    ThemePreference::System => t.theme_system,
                    ThemePreference::Dark => t.theme_dark,
                    ThemePreference::Light => t.theme_light,
                };
                r = r.push(chip_button(
                    pal,
                    lbl,
                    self.settings.theme == pref,
                    true,
                    Message::SelectTheme(pref),
                ));
            }
            Some(
                container(r)
                    .width(Length::Fill)
                    .padding([8, 16])
                    .clip(true)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(pal.card_bg)),
                        ..Default::default()
                    })
                    .into(),
            )
        } else if self.lang_picker_open {
            let mut opts: Vec<(LangPreference, &str)> = Vec::with_capacity(Lang::ALL.len() + 1);
            opts.push((LangPreference::System, t.lang_system));
            for l in Lang::ALL {
                opts.push((LangPreference::from_lang(l), l.display_name()));
            }
            let mut grid = column![].spacing(6);
            for chunk in opts.chunks(5) {
                let mut r = row![].spacing(6);
                for &(pref, lbl) in chunk {
                    r = r.push(
                        container(chip_button(
                            pal,
                            lbl,
                            self.settings.lang == pref,
                            true,
                            Message::SelectLang(pref),
                        ))
                        .width(Length::FillPortion(1)),
                    );
                }
                for _ in chunk.len()..5 {
                    r = r.push(Space::new().width(Length::FillPortion(1)));
                }
                grid = grid.push(r);
            }
            Some(
                container(grid)
                    .width(Length::Fill)
                    .padding([10, 16])
                    .clip(true)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(pal.card_bg)),
                        ..Default::default()
                    })
                    .into(),
            )
        } else {
            None
        };

        // Branded Sidebar
        let (hw_status, hw_badge_txt) = if self.state.is_demo {
            (CheckStatus::Info, t.badge_demo.to_string())
        } else {
            (
                CheckStatus::Ok,
                format!("{} (hw:{})", t.badge_live_prefix, self.state.card_index.unwrap_or(0)),
            )
        };

        let ext_ok = self.state.caps.has_eq_preamp && self.state.caps.has_direct_mode;
        let cap_txt = match self.state.driver_family {
            DriverFamily::RealtekHda => t.cap_realtek,
            DriverFamily::UsbAudio => t.cap_usb,
            DriverFamily::Ca0132 => {
                if self.state.card_model == CardModel::Ae9 && !ext_ok {
                    t.cap_ae9
                } else if ext_ok {
                    t.cap_extended
                } else {
                    t.cap_stock
                }
            }
        };

        let brand_card = container(
            column![
                row![
                    icons::icon(icons::APP_ICON_SVG, 24.0, None),
                    text(self.state.model_title.to_ascii_uppercase())
                        .size(12.0)
                        .color(pal.text_primary),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                badge(pal, hw_status, hw_badge_txt),
                text(cap_txt).size(11.0).color(pal.text_muted),
            ]
            .spacing(6),
        )
        .width(Length::Fill)
        .padding(12)
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.brand_bg)),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: border::Radius::from(12.0),
            },
            ..Default::default()
        });

        let sidebar = container(
            column![
                brand_card,
                nav_button(pal, icons::NAV_PLAYBACK_SVG, t.nav_playback, self.active_tab == NavTab::Playback, Message::SelectTab(NavTab::Playback)),
                nav_button(pal, icons::NAV_SBX_SVG, t.nav_sbx, self.active_tab == NavTab::Sbx, Message::SelectTab(NavTab::Sbx)),
                nav_button(pal, icons::NAV_EQ_SVG, t.nav_eq, self.active_tab == NavTab::Equalizer, Message::SelectTab(NavTab::Equalizer)),
                nav_button(pal, icons::NAV_RECORDING_SVG, t.nav_recording, self.active_tab == NavTab::Recording, Message::SelectTab(NavTab::Recording)),
                nav_button(pal, icons::NAV_MIXER_SVG, t.nav_mixer, self.active_tab == NavTab::Mixer, Message::SelectTab(NavTab::Mixer)),
                nav_button(pal, icons::NAV_ABOUT_SVG, t.nav_about, self.active_tab == NavTab::About, Message::SelectTab(NavTab::About)),
                Space::new().height(Length::Fill),
                text(format!("v{}", crate::APP_VERSION))
                    .size(11.0)
                    .color(pal.text_muted),
            ]
            .spacing(6),
        )
        .width(Length::Fixed(242.0))
        .height(Length::Fill)
        .padding([12, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.sidebar_bg)),
            ..Default::default()
        });

        // Main Scrollable Tab Body
        let tab_page = match self.active_tab {
            NavTab::Sbx => tab_sbx::view(pal, &self.state, self.lang, &self.profiles, &self.profile_input),
            NavTab::Equalizer => tab_eq::view(pal, &self.state, self.lang, &self.eq_curve_cache),
            NavTab::Playback => tab_playback::view(pal, &self.state, self.lang, &self.test_status),
            NavTab::Recording => tab_recording::view(pal, &self.state, self.lang),
            NavTab::Mixer => tab_mixer::view(pal, &self.state, self.lang, &self.diag_items, &self.raw_controls),
            NavTab::About => tab_about::view(
                pal,
                self.lang,
                !self.log_text.is_empty(),
                &self.log_status,
                &self.log_content,
            ),
        };

        let viewport = scrollable(container(tab_page).padding([16, 18]).width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill);

        // Persistent Bottom Footer Bar
        let pct = master_percent(self.state.master_vol, self.state.master_vol_max);
        let low_master_warn = !self.state.is_demo && (!self.state.master_unmuted || pct <= 60);
        let master_val_txt = text(format!("{pct}%"))
            .size(13.0)
            .color(if low_master_warn { pal.warn_fg } else { pal.value_fg })
            .width(Length::Fixed(46.0));

        let master_val_widget: Element<'_, Message> = if low_master_warn {
            tooltip(
                master_val_txt,
                container(text(t.footer_low_master_hint).size(11.5).color(pal.text_primary))
                    .padding([6, 10])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(pal.card_bg)),
                        border: Border {
                            color: pal.border,
                            width: 1.0,
                            radius: border::Radius::from(6.0),
                        },
                        ..Default::default()
                    }),
                tooltip::Position::Top,
            )
            .into()
        } else {
            master_val_txt.into()
        };

        let sound_icon = if !self.state.master_unmuted {
            icons::icon(icons::SOUND_OFF_SVG, 16.0, Some(pal.warn_fg))
        } else {
            icons::icon(icons::SOUND_ON_SVG, 16.0, Some(pal.text_primary))
        };

        let footer_bar = container(
            row![
                chip_button(
                    pal,
                    t.footer_speakers,
                    self.state.output_target == 0,
                    self.state.caps.has_output_select,
                    Message::ApplyOp(ControlOp::OutputTarget(0)),
                ),
                chip_button(
                    pal,
                    t.footer_headphones,
                    self.state.output_target == 1,
                    self.state.caps.has_output_select,
                    Message::ApplyOp(ControlOp::OutputTarget(1)),
                ),
                text(t.footer_direct_mode).size(12.5).color(if self.state.caps.has_direct_mode {
                    pal.text_primary
                } else {
                    pal.text_muted
                }),
                styled_toggler(
                    pal,
                    self.state.direct_mode,
                    self.state.caps.has_direct_mode,
                    |on| Message::ApplyOp(ControlOp::DirectMode(on)),
                ),
                text(t.footer_master).size(12.5).color(if !self.state.master_unmuted {
                    pal.warn_fg
                } else {
                    pal.text_primary
                }),
                styled_toggler(pal, self.state.master_unmuted, true, |on| {
                    Message::ApplyOp(ControlOp::MasterMute(on))
                }),
                sound_icon,
                styled_slider(
                    pal,
                    0.0,
                    self.state.master_vol_max.max(1) as f64,
                    self.state.master_vol as f64,
                    true,
                    |v| Message::ApplyOp(ControlOp::MasterVol(v.round() as i64)),
                    None,
                ),
                master_val_widget,
                chip_button(pal, t.footer_sync, false, true, Message::RefreshHardware),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 16])
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.footer_bg)),
            ..Default::default()
        });

        let body = row![
            sidebar,
            rule::vertical(1.0).style(move |_| rule::Style {
                color: pal.border,
                radius: border::Radius::default(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }),
            viewport,
        ]
        .height(Length::Fill)
        .width(Length::Fill);

        let hdivider = move || {
            rule::horizontal(1.0).style(move |_| rule::Style {
                color: pal.border,
                radius: border::Radius::default(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            })
        };

        let mut root_col = column![header_bar, hdivider()];
        if let Some(drawer) = picker_drawer {
            root_col = root_col.push(drawer).push(hdivider());
        }
        root_col = root_col.push(body).push(hdivider()).push(footer_bar);

        container(root_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(pal.bg)),
                ..Default::default()
            })
            .into()
    }
}

async fn sleep_ms(ms: u64) {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(());
    });
    let _ = rx.await;
}

async fn offload_blocking<T, F>(f: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let res = f();
        let _ = tx.send(res);
    });
    rx.await.expect("background worker dropped")
}

#[allow(dead_code)]
fn _palette_color_anchor() -> Color {
    Color::TRANSPARENT
}
