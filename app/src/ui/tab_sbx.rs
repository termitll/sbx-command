// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` SBX Acoustic Engine profile manager and DSP effect controls tab.

use iced::widget::{Space, column, row, text};
use iced::{Alignment, Element, Length};

use crate::alsa_backend::ControlOp;
use crate::diagnostics::CheckStatus;
use crate::i18n::{localize_profile_name, text as i18n_text};
use crate::model::{Ae7State, SbxProfile};
use crate::settings::Lang;
use crate::ui::style::{
    Message, Palette, accent_button, badge, banner_warn, card, chip_button, styled_slider,
    styled_text_input, styled_toggler, styled_toggler_sized,
};

/// Renders the SBX Acoustic Engine tab (profiles, OutFX toggle bar, and unified DSP card).
pub fn view<'a>(
    pal: Palette,
    s: &'a Ae7State,
    lang: Lang,
    profiles: &'a [SbxProfile],
    profile_input: &'a str,
) -> Element<'a, Message> {
    let t = i18n_text(lang);
    let hw_sbx = s.caps.has_sbx_dsp;

    let mut content = column![].spacing(14).width(Length::Fill);

    if !hw_sbx {
        content = content.push(banner_warn(pal, t.sbx_no_hw_banner));
    }

    // Profiles hero card (matches sbx-command-win)
    let mut chips = row![].spacing(6);
    for (idx, prof) in profiles.iter().enumerate() {
        let lbl = localize_profile_name(lang, &prof.name);
        chips = chips.push(chip_button(
            pal,
            lbl,
            false,
            hw_sbx,
            Message::ApplyProfile(idx),
        ));
    }

    let save_row = row![
        styled_text_input(
            pal,
            t.sbx_profile_placeholder,
            profile_input,
            Message::ProfileInputChanged,
            Message::SaveCustomProfile,
        ),
        accent_button(
            pal,
            t.sbx_save_profile,
            hw_sbx && !profile_input.trim().is_empty(),
            Message::SaveCustomProfile,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let profiles_card = card(
        pal,
        true,
        column![
            row![
                text(t.sbx_profiles).size(15.0).color(pal.text_primary),
                Space::new().width(Length::Fill),
                badge(pal, CheckStatus::Info, format!("{}", profiles.len())),
            ]
            .align_y(Alignment::Center),
            chips.wrap().vertical_spacing(6),
            save_row,
        ]
        .spacing(10),
    );
    content = content.push(profiles_card);

    // Slim master toggle bar (matches sbx-command-win SBX Master bar)
    content = content.push(card(
        pal,
        false,
        row![
            styled_toggler(pal, s.out_fx_enabled, hw_sbx, |on| {
                Message::ApplyOp(ControlOp::OutFxEnable(on))
            }),
            text(t.sbx_engine_toggle).size(14.0).color(if hw_sbx {
                pal.text_primary
            } else {
                pal.text_muted
            }),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ));

    // Unified SBX Acoustic Engine card (compact rows matching sbx-command-win)
    let mut svm_modes = row![text(t.fx_smart_vol_mode).size(12.0).color(pal.text_muted)]
        .spacing(8)
        .align_y(Alignment::Center);
    for (idx, lbl) in t.smart_vol_modes.iter().enumerate() {
        svm_modes = svm_modes.push(chip_button(
            pal,
            *lbl,
            s.smart_vol_mode == idx,
            hw_sbx,
            Message::ApplyOp(ControlOp::SmartVolMode(idx)),
        ));
    }

    let xover_row = row![
        Space::new().width(Length::Fixed(180.0)),
        text(t.fx_xbass_xover).size(12.0).color(pal.text_muted),
        styled_slider(
            pal,
            1.0,
            100.0,
            s.xbass_xover_step as f64,
            hw_sbx,
            |v| Message::ApplyOp(ControlOp::XBassXover(v.round() as i64)),
            None,
        ),
        text(format!("{} Hz", s.xbass_xover_step * 10))
            .size(12.0)
            .color(if hw_sbx { pal.value_fg } else { pal.text_muted })
            .width(Length::Fixed(64.0)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let engine_card = card(
        pal,
        false,
        column![
            text(t.sbx_title).size(15.0).color(pal.text_primary),
            text(t.sbx_desc).size(12.0).color(pal.text_muted),
            effect_row(
                pal,
                t.fx_surround,
                hw_sbx,
                s.surround_on,
                s.surround_level,
                |on| Message::ApplyOp(ControlOp::SurroundOn(on)),
                |v| Message::ApplyOp(ControlOp::SurroundLevel(v.round() as i64)),
            ),
            effect_row(
                pal,
                t.fx_crystalizer,
                hw_sbx,
                s.crystalizer_on,
                s.crystalizer_level,
                |on| Message::ApplyOp(ControlOp::CrystalizerOn(on)),
                |v| Message::ApplyOp(ControlOp::CrystalizerLevel(v.round() as i64)),
            ),
            effect_row(
                pal,
                t.fx_xbass,
                hw_sbx,
                s.xbass_on,
                s.xbass_level,
                |on| Message::ApplyOp(ControlOp::XBassOn(on)),
                |v| Message::ApplyOp(ControlOp::XBassLevel(v.round() as i64)),
            ),
            xover_row,
            effect_row(
                pal,
                t.fx_smart_vol,
                hw_sbx,
                s.smart_vol_on,
                s.smart_vol_level,
                |on| Message::ApplyOp(ControlOp::SmartVolOn(on)),
                |v| Message::ApplyOp(ControlOp::SmartVolLevel(v.round() as i64)),
            ),
            svm_modes.wrap().vertical_spacing(6),
            effect_row(
                pal,
                t.fx_dialog_plus,
                hw_sbx,
                s.dialog_plus_on,
                s.dialog_plus_level,
                |on| Message::ApplyOp(ControlOp::DialogPlusOn(on)),
                |v| Message::ApplyOp(ControlOp::DialogPlusLevel(v.round() as i64)),
            ),
        ]
        .spacing(10),
    );
    content = content.push(engine_card);

    content.into()
}

fn effect_row<'a>(
    pal: Palette,
    label: &'a str,
    enabled: bool,
    toggled: bool,
    value: i64,
    on_toggle: impl Fn(bool) -> Message + 'a,
    on_slide: impl Fn(f64) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        styled_toggler_sized(pal, toggled, enabled, 18.0, on_toggle),
        text(label)
            .size(13.0)
            .color(if enabled {
                pal.text_primary
            } else {
                pal.text_muted
            })
            .width(Length::Fixed(140.0)),
        styled_slider(pal, 0.0, 100.0, value as f64, enabled, on_slide, None),
        text(format!("{value}%"))
            .size(13.0)
            .color(if enabled {
                pal.value_fg
            } else {
                pal.text_muted
            })
            .width(Length::Fixed(46.0)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}
