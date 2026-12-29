// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Shared `iced` palette, widget styles, reusable cards, and application messages.

use std::fmt;

use iced::overlay::menu;
use iced::widget::{
    button, container, pick_list, slider, text, text_editor, text_input, toggler, vertical_slider,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, border};

use crate::alsa_backend::ControlOp;
use crate::diagnostics::CheckStatus;
use crate::settings::{LangPreference, ThemePreference};

/// Active navigation section in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Sbx,
    Equalizer,
    Playback,
    Recording,
    Mixer,
    About,
}

/// Asynchronous diagnostic log workflow state displayed in the About tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogStatus {
    Empty,
    Collecting,
    Ready,
    Copied,
    Saved,
    Failed(String),
}

/// Generic localized `(index, label)` item for `pick_list` dropdowns.
#[derive(Debug, Clone, Eq)]
pub struct IndexOption {
    pub index: usize,
    pub label: String,
}

impl IndexOption {
    pub fn list(labels: &[&str]) -> Vec<Self> {
        labels
            .iter()
            .enumerate()
            .map(|(index, label)| Self {
                index,
                label: (*label).to_string(),
            })
            .collect()
    }

    pub fn from_strings(labels: &[String]) -> Vec<Self> {
        labels
            .iter()
            .enumerate()
            .map(|(index, label)| Self {
                index,
                label: label.clone(),
            })
            .collect()
    }
}

impl PartialEq for IndexOption {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl fmt::Display for IndexOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// Root application messages shared across sidebar, header, footer, and all 6 tabs.
#[derive(Debug, Clone)]
pub enum Message {
    SelectTab(NavTab),
    ToggleThemePicker,
    SelectTheme(ThemePreference),
    ToggleLangPicker,
    SelectLang(LangPreference),
    SystemThemeChanged(iced::theme::Mode),
    ApplyOp(ControlOp),
    ApplyProfile(usize),
    ProfileInputChanged(String),
    SaveCustomProfile,
    EqPreampChanged(i64),
    EqPreampCommit,
    EqPreampDebounced(i64, u64),
    EqBandChanged(usize, i64),
    EqBandCommit(usize),
    EqBandDebounced(usize, i64, u64),
    RefreshHardware,
    ReloadRawControls,
    RunSpeakerTest,
    CollectLogs,
    LogsCollected(String),
    CopyLogs,
    SaveLogsRequested,
    LogsSaved(Option<Result<String, String>>),
    LogEditorAction(text_editor::Action),
    OpenRepoUrl,
    Noop,
}

/// Semantic color tokens matching Sound Blaster Command in Dark and Light modes.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color,
    pub header_bg: Color,
    pub sidebar_bg: Color,
    pub brand_bg: Color,
    pub card_bg: Color,
    pub footer_bg: Color,
    pub input_bg: Color,
    pub chip_bg: Color,
    pub chip_hover: Color,
    pub border: Color,
    pub track_bg: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub value_fg: Color,
    pub warn_fg: Color,
    pub warn_banner_bg: Color,
    pub warn_banner_border: Color,
    pub badge_ok_bg: Color,
    pub badge_ok_fg: Color,
    pub badge_warn_bg: Color,
    pub badge_warn_fg: Color,
    pub badge_err_bg: Color,
    pub badge_err_fg: Color,
    pub badge_info_bg: Color,
    pub badge_info_fg: Color,
    pub nav_active_bg: Color,
}

impl Palette {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: hex(0x0b0e14),
                header_bg: hex(0x121620),
                sidebar_bg: hex(0x10141e),
                brand_bg: hex(0x171c29),
                card_bg: hex(0x141925),
                footer_bg: hex(0x10141e),
                input_bg: hex(0x0e121c),
                chip_bg: hex(0x1d2332),
                chip_hover: hex(0x262e42),
                border: hex(0x242c3e),
                track_bg: hex(0x242b3b),
                text_primary: hex(0xe8ecf5),
                text_muted: hex(0x8f99b2),
                accent: hex(0xe62832),
                accent_hover: hex(0xf3363f),
                value_fg: hex(0xff545e),
                warn_fg: hex(0xffbd4a),
                warn_banner_bg: rgba(0.945, 0.769, 0.059, 0.14),
                warn_banner_border: rgba(0.945, 0.769, 0.059, 0.35),
                badge_ok_bg: rgba(0.180, 0.800, 0.443, 0.18),
                badge_ok_fg: hex(0x5ee694),
                badge_warn_bg: rgba(0.945, 0.769, 0.059, 0.18),
                badge_warn_fg: hex(0xf8cf4e),
                badge_err_bg: rgba(0.906, 0.298, 0.235, 0.22),
                badge_err_fg: hex(0xff7070),
                badge_info_bg: rgba(0.220, 0.596, 0.925, 0.18),
                badge_info_fg: hex(0x74bef7),
                nav_active_bg: rgba(0.902, 0.157, 0.196, 0.18),
            }
        } else {
            Self {
                dark: false,
                bg: hex(0xf2f5fa),
                header_bg: hex(0xffffff),
                sidebar_bg: hex(0xe9eef6),
                brand_bg: hex(0xffffff),
                card_bg: hex(0xffffff),
                footer_bg: hex(0xffffff),
                input_bg: hex(0xf6f8fc),
                chip_bg: hex(0xeef2f8),
                chip_hover: hex(0xe3e9f3),
                border: hex(0xdce2ee),
                track_bg: hex(0xd8dfec),
                text_primary: hex(0x182030),
                text_muted: hex(0x5c6780),
                accent: hex(0xd41c26),
                accent_hover: hex(0xe62832),
                value_fg: hex(0xc91822),
                warn_fg: hex(0xb56500),
                warn_banner_bg: rgba(0.851, 0.510, 0.0, 0.12),
                warn_banner_border: rgba(0.851, 0.510, 0.0, 0.32),
                badge_ok_bg: rgba(0.094, 0.620, 0.322, 0.14),
                badge_ok_fg: hex(0x11753d),
                badge_warn_bg: rgba(0.851, 0.510, 0.0, 0.16),
                badge_warn_fg: hex(0x965700),
                badge_err_bg: rgba(0.831, 0.110, 0.149, 0.14),
                badge_err_fg: hex(0xb3121c),
                badge_info_bg: rgba(0.098, 0.463, 0.824, 0.14),
                badge_info_fg: hex(0x135ca8),
                nav_active_bg: rgba(0.831, 0.110, 0.149, 0.12),
            }
        }
    }
}

const fn hex(rgb: u32) -> Color {
    Color::from_rgb(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
    )
}

const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color { r, g, b, a }
}

pub fn card<'a>(
    pal: Palette,
    hero: bool,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let content_el: Element<'a, Message> = content.into();
    let inner = if hero {
        let strip = container(iced::widget::Space::new().height(2.0).width(Length::Fill)).style(move |_| {
            container::Style {
                background: Some(Background::Color(Color { a: 0.85, ..pal.accent })),
                ..Default::default()
            }
        });
        Element::from(
            iced::widget::column![strip, container(content_el).padding(15.0)]
                .width(Length::Fill),
        )
    } else {
        Element::from(container(content_el).padding(15.0).width(Length::Fill))
    };

    container(inner)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.card_bg)),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: border::Radius::from(12.0),
            },
            ..Default::default()
        })
        .into()
}

pub fn banner_warn<'a>(pal: Palette, msg: &'a str) -> Element<'a, Message> {
    container(text(msg).size(12.5).color(pal.warn_fg))
        .width(Length::Fill)
        .padding([10, 14])
        .style(move |_| container::Style {
            background: Some(Background::Color(pal.warn_banner_bg)),
            border: Border {
                color: pal.warn_banner_border,
                width: 1.0,
                radius: border::Radius::from(10.0),
            },
            ..Default::default()
        })
        .into()
}

pub fn badge<'a>(pal: Palette, status: CheckStatus, label: impl Into<String>) -> Element<'a, Message> {
    let (bg, fg) = match status {
        CheckStatus::Ok => (pal.badge_ok_bg, pal.badge_ok_fg),
        CheckStatus::Warning => (pal.badge_warn_bg, pal.badge_warn_fg),
        CheckStatus::Error => (pal.badge_err_bg, pal.badge_err_fg),
        CheckStatus::Info => (pal.badge_info_bg, pal.badge_info_fg),
    };
    container(text(label.into()).size(11.5).color(fg))
        .padding([3, 8])
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: border::Radius::from(6.0),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

pub fn nav_button<'a>(
    pal: Palette,
    svg_bytes: &'static [u8],
    label: &'a str,
    active: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let fg = if active {
        pal.text_primary
    } else if pal.dark {
        hex(0xb7c0d4)
    } else {
        hex(0x465269)
    };
    let indicator_color = if active { pal.accent } else { Color::TRANSPARENT };
    let indicator = container(iced::widget::Space::new().width(3.0).height(18.0)).style(move |_| {
        container::Style {
            background: Some(Background::Color(indicator_color)),
            border: Border {
                radius: border::Radius::from(2.0),
                ..Default::default()
            },
            ..Default::default()
        }
    });

    let body = iced::widget::row![
        indicator,
        super::icons::icon(svg_bytes, 16.0, Some(fg)),
        text(label).size(13.5).color(fg),
    ]
    .spacing(9)
    .align_y(Alignment::Center);

    button(body)
        .width(Length::Fill)
        .padding([9, 10])
        .on_press(on_press)
        .style(move |_, status| {
            let bg = if active {
                Some(Background::Color(pal.nav_active_bg))
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                Some(Background::Color(if pal.dark {
                    rgba(1.0, 1.0, 1.0, 0.06)
                } else {
                    rgba(0.08, 0.12, 0.2, 0.06)
                }))
            } else {
                None
            };
            button::Style {
                background: bg,
                text_color: fg,
                border: Border {
                    radius: border::Radius::from(9.0),
                    ..Default::default()
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

pub fn accent_button<'a>(
    pal: Palette,
    label: impl Into<String>,
    enabled: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button(text(label.into()).size(13.0))
        .padding([7, 14])
        .on_press_maybe(enabled.then_some(on_press))
        .style(move |_, status| {
            let bg = match status {
                button::Status::Disabled => Color { a: 0.40, ..pal.accent },
                button::Status::Hovered | button::Status::Pressed => pal.accent_hover,
                button::Status::Active => pal.accent,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: if matches!(status, button::Status::Disabled) {
                    rgba(1.0, 1.0, 1.0, 0.65)
                } else {
                    Color::WHITE
                },
                border: Border {
                    radius: border::Radius::from(8.0),
                    ..Default::default()
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

pub fn chip_button<'a>(
    pal: Palette,
    label: impl Into<String>,
    active: bool,
    enabled: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button(text(label.into()).size(12.5))
        .padding([6, 12])
        .on_press_maybe(enabled.then_some(on_press))
        .style(move |_, status| {
            let (bg, border_c, fg) = if !enabled {
                (
                    Color { a: 0.5, ..pal.chip_bg },
                    pal.border,
                    pal.text_muted,
                )
            } else if active {
                (pal.accent, hex(0xff4d56), Color::WHITE)
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                (pal.chip_hover, pal.border, pal.text_primary)
            } else {
                (pal.chip_bg, pal.border, pal.text_primary)
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    color: border_c,
                    width: 1.0,
                    radius: border::Radius::from(8.0),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

pub fn led_swatch_button<'a>(
    pal: Palette,
    label: &'a str,
    rgb: (u8, u8, u8),
    selected: bool,
    on_press: Message,
) -> Element<'a, Message> {
    let dot_color = Color::from_rgb8(rgb.0, rgb.1, rgb.2);
    let dot = container(iced::widget::Space::new().width(12.0).height(12.0)).style(move |_| {
        container::Style {
            background: Some(Background::Color(dot_color)),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: border::Radius::from(6.0),
            },
            ..Default::default()
        }
    });
    let row = iced::widget::row![dot, text(label).size(12.0)]
        .spacing(7)
        .align_y(Alignment::Center);

    button(row)
        .padding([6, 11])
        .on_press(on_press)
        .style(move |_, status| {
            let bg = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                pal.chip_hover
            } else {
                pal.chip_bg
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: pal.text_primary,
                border: Border {
                    color: if selected { pal.accent } else { pal.border },
                    width: if selected { 1.5 } else { 1.0 },
                    radius: border::Radius::from(8.0),
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

pub fn styled_toggler<'a>(
    pal: Palette,
    value: bool,
    enabled: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    styled_toggler_sized(pal, value, enabled, 20.0, on_toggle)
}

pub fn styled_toggler_sized<'a>(
    pal: Palette,
    value: bool,
    enabled: bool,
    size: f32,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    let cb = enabled.then_some(on_toggle);
    toggler(value)
        .on_toggle_maybe(cb)
        .size(size)
        .style(move |_, status| {
            let (is_on, disabled) = match status {
                toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } => {
                    (is_toggled, false)
                }
                toggler::Status::Disabled { is_toggled } => (is_toggled, true),
            };
            let bg = if disabled {
                pal.track_bg
            } else if is_on {
                pal.accent
            } else {
                pal.track_bg
            };
            let fg = if disabled { pal.text_muted } else { Color::WHITE };
            toggler::Style {
                background: Background::Color(bg),
                background_border_width: 1.0,
                background_border_color: if is_on && !disabled { pal.accent } else { pal.border },
                foreground: Background::Color(fg),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: Some(pal.text_primary),
                border_radius: None,
                padding_ratio: 0.15,
            }
        })
        .into()
}

pub fn styled_slider<'a>(
    pal: Palette,
    min: f64,
    max: f64,
    value: f64,
    enabled: bool,
    on_change: impl Fn(f64) -> Message + 'a,
    on_release: Option<Message>,
) -> Element<'a, Message> {
    let clamped_max = max.max(min + 1.0);
    let mut s = if enabled {
        slider(min..=clamped_max, value.clamp(min, clamped_max), on_change)
    } else {
        slider(min..=clamped_max, value.clamp(min, clamped_max), |_| Message::Noop)
    }
    .step(1.0)
    .width(Length::Fill)
    .style(move |_, status| slider_appearance(pal, enabled, status));

    if enabled {
        if let Some(rel) = on_release {
            s = s.on_release(rel);
        }
    }
    s.into()
}

pub fn styled_vslider<'a>(
    pal: Palette,
    min: f64,
    max: f64,
    value: f64,
    height_px: f32,
    enabled: bool,
    on_change: impl Fn(f64) -> Message + 'a,
    on_release: Option<Message>,
) -> Element<'a, Message> {
    let clamped_max = max.max(min + 1.0);
    let mut s = if enabled {
        vertical_slider(min..=clamped_max, value.clamp(min, clamped_max), on_change)
    } else {
        vertical_slider(min..=clamped_max, value.clamp(min, clamped_max), |_| Message::Noop)
    }
    .step(1.0)
    .width(28.0)
    .height(Length::Fixed(height_px))
    .style(move |_, status| slider_appearance(pal, enabled, status));

    if enabled {
        if let Some(rel) = on_release {
            s = s.on_release(rel);
        }
    }
    s.into()
}

fn slider_appearance(pal: Palette, enabled: bool, status: slider::Status) -> slider::Style {
    let active_fill = if !enabled {
        pal.text_muted
    } else if matches!(status, slider::Status::Hovered | slider::Status::Dragged) {
        pal.accent_hover
    } else {
        pal.accent
    };
    let handle_bg = if !enabled {
        pal.chip_bg
    } else {
        Color::WHITE
    };
    let handle_border = if enabled { active_fill } else { pal.border };

    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(active_fill),
                Background::Color(pal.track_bg),
            ),
            width: 5.0,
            border: Border {
                radius: border::Radius::from(3.0),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.5 },
            background: Background::Color(handle_bg),
            border_width: 2.0,
            border_color: handle_border,
        },
    }
}

pub fn styled_pick_list<'a, T>(
    pal: Palette,
    options: Vec<T>,
    selected: Option<T>,
    enabled: bool,
    on_selected: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message>
where
    T: fmt::Display + PartialEq + Clone + 'a,
{
    if !enabled || options.is_empty() {
        let lbl = selected
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_else(|| "-".to_string());
        return container(text(lbl).size(12.5).color(pal.text_muted))
            .padding([6, 12])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.5, ..pal.chip_bg })),
                border: Border {
                    color: pal.border,
                    width: 1.0,
                    radius: border::Radius::from(8.0),
                },
                ..Default::default()
            })
            .into();
    }

    pick_list(options, selected, on_selected)
        .text_size(12.5)
        .padding([6, 12])
        .style(move |_, status| pick_list::Style {
            text_color: pal.text_primary,
            placeholder_color: pal.text_muted,
            handle_color: pal.text_muted,
            background: Background::Color(if matches!(status, pick_list::Status::Hovered | pick_list::Status::Opened { .. }) {
                pal.chip_hover
            } else {
                pal.chip_bg
            }),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: border::Radius::from(8.0),
            },
        })
        .menu_style(move |_| menu::Style {
            background: Background::Color(pal.card_bg),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: border::Radius::from(8.0),
            },
            text_color: pal.text_primary,
            selected_text_color: Color::WHITE,
            selected_background: Background::Color(pal.accent),
            shadow: Shadow::default(),
        })
        .into()
}

pub fn styled_text_input<'a>(
    pal: Palette,
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Message,
) -> Element<'a, Message> {
    text_input(placeholder, value)
        .on_input(on_input)
        .on_submit(on_submit)
        .size(13.0)
        .padding([7, 11])
        .style(move |_, status| text_input::Style {
            background: Background::Color(pal.input_bg),
            border: Border {
                color: if matches!(status, text_input::Status::Focused { .. }) {
                    pal.accent
                } else {
                    pal.border
                },
                width: 1.0,
                radius: border::Radius::from(8.0),
            },
            icon: pal.text_muted,
            placeholder: pal.text_muted,
            value: pal.text_primary,
            selection: Color { a: 0.35, ..pal.accent },
        })
        .into()
}

pub fn styled_text_editor<'a>(
    pal: Palette,
    content: &'a text_editor::Content,
) -> Element<'a, Message> {
    text_editor(content)
        .on_action(Message::LogEditorAction)
        .font(iced::Font::MONOSPACE)
        .size(11.5)
        .height(Length::Fixed(300.0))
        .padding(10.0)
        .style(move |_, _| text_editor::Style {
            background: Background::Color(pal.input_bg),
            border: Border {
                color: pal.border,
                width: 1.0,
                radius: border::Radius::from(8.0),
            },
            placeholder: pal.text_muted,
            value: pal.text_primary,
            selection: Color { a: 0.35, ..pal.accent },
        })
        .into()
}

/// Reusable hero FX card displaying title, subtitle, value readout, toggle switch, and slider.
pub fn fx_slider_card<'a>(
    pal: Palette,
    title: &'a str,
    desc: &'a str,
    unit: &'a str,
    enabled: bool,
    toggled: bool,
    min: f64,
    max: f64,
    value: i64,
    on_toggle: impl Fn(bool) -> Message + 'a,
    on_slide: impl Fn(f64) -> Message + 'a,
) -> Element<'a, Message> {
    let val_txt = format!("{value} {unit}");
    let header_row = iced::widget::row![
        iced::widget::column![
            text(title).size(13.5).color(pal.text_primary),
            text(desc).size(11.5).color(pal.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        text(val_txt)
            .size(13.0)
            .color(if enabled { pal.value_fg } else { pal.text_muted }),
        styled_toggler(pal, toggled, enabled, on_toggle),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let bar = styled_slider(pal, min, max, value as f64, enabled, on_slide, None);
    card(pal, false, iced::widget::column![header_row, bar].spacing(10))
}

pub fn link_button<'a>(
    pal: Palette,
    label: impl Into<String>,
    on_press: Message,
) -> Element<'a, Message> {
    button(text(label.into()).size(12.5))
        .padding([2, 0])
        .on_press(on_press)
        .style(move |_, status| {
            let fg = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                pal.text_primary
            } else {
                pal.badge_info_fg
            };
            button::Style {
                background: None,
                text_color: fg,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: border::Radius::from(4.0),
                },
                ..Default::default()
            }
        })
        .into()
}
