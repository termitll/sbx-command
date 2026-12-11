// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` Analog Mixer, System Diagnostics, and Raw ALSA Control Inspector tab.

use iced::widget::{column, row, text};
use iced::{Alignment, Element, Length};

use crate::alsa_backend::{ControlOp, RawControlInfo};
use crate::diagnostics::{CheckStatus, DiagnosticItem};
use crate::i18n::text as i18n_text;
use crate::model::{Ae7State, DriverFamily};
use crate::settings::Lang;
use crate::ui::style::{
    Message, Palette, badge, card, chip_button, styled_slider, styled_toggler,
};

/// Renders the Mixer, Hardware Diagnostics, and Raw ALSA Inspector tab.
pub fn view<'a>(
    pal: Palette,
    s: &'a Ae7State,
    lang: Lang,
    diag_items: &'a [DiagnosticItem],
    raw_controls: &'a [RawControlInfo],
) -> Element<'a, Message> {
    let t = i18n_text(lang);

    let mut mixer_col = column![text(t.mix_title).size(16.0).color(pal.text_primary)].spacing(10);
    mixer_col = mixer_col.push(channel_row(
        pal,
        t.mix_front,
        s.front_vol,
        s.front_vol_max,
        s.front_unmuted,
        ControlOp::FrontVol,
        ControlOp::FrontMute,
    ));
    mixer_col = mixer_col.push(channel_row(
        pal,
        t.mix_surround,
        s.surround_ch_vol,
        s.surround_ch_vol_max,
        s.surround_ch_unmuted,
        ControlOp::SurroundChVol,
        ControlOp::SurroundChMute,
    ));
    if s.caps.has_side_channel {
        mixer_col = mixer_col.push(channel_row(
            pal,
            t.mix_side,
            s.side_vol,
            s.side_vol_max,
            s.side_unmuted,
            ControlOp::SideVol,
            ControlOp::SideMute,
        ));
    }
    mixer_col = mixer_col.push(channel_row(
        pal,
        t.mix_center,
        s.center_vol,
        s.center_vol_max,
        s.center_unmuted,
        ControlOp::CenterVol,
        ControlOp::CenterMute,
    ));
    mixer_col = mixer_col.push(channel_row(
        pal,
        t.mix_lfe,
        s.lfe_vol,
        s.lfe_vol_max,
        s.lfe_unmuted,
        ControlOp::LfeVol,
        ControlOp::LfeMute,
    ));
    if s.driver_family == DriverFamily::Ca0132 && s.caps.has_capture {
        mixer_col = mixer_col.push(channel_row(
            pal,
            t.mix_wuh,
            s.wuh_vol,
            s.wuh_vol_max,
            s.wuh_unmuted,
            ControlOp::WuhVol,
            ControlOp::WuhMute,
        ));
    }

    let mut content = column![card(pal, true, mixer_col)]
        .spacing(14)
        .width(Length::Fill);

    // Diagnostics card
    let mut diag_col = column![
        row![
            text(t.diag_title)
                .size(13.5)
                .color(pal.text_primary)
                .width(Length::Fill),
            chip_button(pal, t.diag_rescan, false, true, Message::RefreshHardware),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
    ]
    .spacing(8);

    for item in diag_items {
        let tag = match item.status {
            CheckStatus::Ok => "OK",
            CheckStatus::Warning => "WARN",
            CheckStatus::Error => "ERR",
            CheckStatus::Info => "INFO",
        };
        diag_col = diag_col.push(
            row![
                badge(pal, item.status, tag),
                column![
                    text(&item.title).size(12.5).color(pal.text_primary),
                    text(&item.detail).size(11.5).color(pal.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
            ]
            .spacing(10)
            .align_y(Alignment::Start),
        );
    }
    content = content.push(card(pal, false, diag_col));

    // Raw ALSA kcontrol inspector card
    let mut raw_col = column![
        row![
            text(t.raw_title)
                .size(13.5)
                .color(pal.text_primary)
                .width(Length::Fill),
            chip_button(pal, t.raw_reload, false, true, Message::ReloadRawControls),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
    ]
    .spacing(6);

    for ctl in raw_controls {
        raw_col = raw_col.push(
            row![
                text(&ctl.name)
                    .size(12.0)
                    .color(pal.text_primary)
                    .width(Length::FillPortion(5)),
                text(&ctl.kind)
                    .size(11.5)
                    .color(pal.text_muted)
                    .width(Length::FillPortion(2)),
                text(&ctl.summary)
                    .size(12.0)
                    .color(pal.value_fg)
                    .width(Length::FillPortion(2)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    content = content.push(card(pal, false, raw_col));

    content.into()
}

fn channel_row<'a, FV, FM>(
    pal: Palette,
    label: &'a str,
    vol: i64,
    vol_max: i64,
    unmuted: bool,
    op_vol: FV,
    op_mute: FM,
) -> Element<'a, Message>
where
    FV: Fn(i64) -> ControlOp + 'a,
    FM: Fn(bool) -> ControlOp + 'a,
{
    row![
        text(label)
            .size(12.5)
            .color(pal.text_primary)
            .width(Length::Fixed(185.0)),
        styled_slider(
            pal,
            0.0,
            vol_max.max(1) as f64,
            vol as f64,
            true,
            move |v| Message::ApplyOp(op_vol(v.round() as i64)),
            None,
        ),
        text(format!("{vol}"))
            .size(12.5)
            .color(pal.value_fg)
            .width(Length::Fixed(36.0)),
        styled_toggler(pal, unmuted, true, move |on| Message::ApplyOp(op_mute(on))),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}
