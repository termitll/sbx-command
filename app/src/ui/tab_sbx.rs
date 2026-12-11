// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` SBX Acoustic Engine profile manager and DSP effect controls tab.

use iced::widget::{column, row, text};
use iced::{Alignment, Element, Length};

use crate::alsa_backend::ControlOp;
use crate::i18n::{localize_profile_name, text as i18n_text};
use crate::model::{Ae7State, SbxProfile};
use crate::settings::Lang;
use crate::ui::style::{
    IndexOption, Message, Palette, accent_button, banner_warn, card, chip_button, fx_slider_card,
    styled_pick_list, styled_slider, styled_text_input, styled_toggler,
};

/// Renders the SBX Acoustic Engine tab (OutFX toggle, profiles, and 5 SBX DSP cards).
pub fn view<'a>(
    pal: Palette,
    s: &'a Ae7State,
    lang: Lang,
    profiles: &'a [SbxProfile],
    profile_input: &'a str,
) -> Element<'a, Message> {
    let t = i18n_text(lang);
    let hw_sbx = s.caps.has_sbx_dsp;

    let hero = card(
        pal,
        true,
        row![
            column![
                text(t.sbx_title).size(16.0).color(pal.text_primary),
                text(t.sbx_desc).size(12.0).color(pal.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
            text(t.sbx_engine_toggle).size(13.0).color(pal.text_primary),
            styled_toggler(pal, s.out_fx_enabled, hw_sbx, |on| {
                Message::ApplyOp(ControlOp::OutFxEnable(on))
            }),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    );

    let mut content = column![hero].spacing(14).width(Length::Fill);

    if !hw_sbx {
        content = content.push(banner_warn(pal, t.sbx_no_hw_banner));
    }

    // Profiles card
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
        false,
        column![
            text(t.sbx_profiles).size(13.5).color(pal.text_primary),
            chips.wrap().vertical_spacing(6),
            save_row,
        ]
        .spacing(10),
    );
    content = content.push(profiles_card);

    // Surround & Crystalizer
    content = content.push(fx_slider_card(
        pal,
        t.fx_surround,
        t.fx_surround_desc,
        "%",
        hw_sbx,
        s.surround_on,
        0.0,
        100.0,
        s.surround_level,
        |on| Message::ApplyOp(ControlOp::SurroundOn(on)),
        |v| Message::ApplyOp(ControlOp::SurroundLevel(v.round() as i64)),
    ));

    content = content.push(fx_slider_card(
        pal,
        t.fx_crystalizer,
        t.fx_crystalizer_desc,
        "%",
        hw_sbx,
        s.crystalizer_on,
        0.0,
        100.0,
        s.crystalizer_level,
        |on| Message::ApplyOp(ControlOp::CrystalizerOn(on)),
        |v| Message::ApplyOp(ControlOp::CrystalizerLevel(v.round() as i64)),
    ));

    // X-Bass (level + crossover frequency)
    let xover_row = row![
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
            .size(12.5)
            .color(if hw_sbx { pal.value_fg } else { pal.text_muted })
            .width(Length::Fixed(64.0)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let xbass_card = card(
        pal,
        false,
        column![
            row![
                column![
                    text(t.fx_xbass).size(13.5).color(pal.text_primary),
                    text(t.fx_xbass_desc).size(11.5).color(pal.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                text(format!("{} %", s.xbass_level))
                    .size(13.0)
                    .color(if hw_sbx { pal.value_fg } else { pal.text_muted }),
                styled_toggler(pal, s.xbass_on, hw_sbx, |on| {
                    Message::ApplyOp(ControlOp::XBassOn(on))
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            styled_slider(
                pal,
                0.0,
                100.0,
                s.xbass_level as f64,
                hw_sbx,
                |v| Message::ApplyOp(ControlOp::XBassLevel(v.round() as i64)),
                None,
            ),
            xover_row,
        ]
        .spacing(10),
    );
    content = content.push(xbass_card);

    // Smart Volume + Mode dropdown
    let modes = IndexOption::list(&t.smart_vol_modes);
    let sel_mode = modes.get(s.smart_vol_mode).cloned();
    let mode_row = row![
        text(t.fx_smart_vol_mode).size(12.0).color(pal.text_muted),
        styled_pick_list(pal, modes, sel_mode, hw_sbx, |opt| {
            Message::ApplyOp(ControlOp::SmartVolMode(opt.index))
        }),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let smart_card = card(
        pal,
        false,
        column![
            row![
                column![
                    text(t.fx_smart_vol).size(13.5).color(pal.text_primary),
                    text(t.fx_smart_vol_desc).size(11.5).color(pal.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                text(format!("{} %", s.smart_vol_level))
                    .size(13.0)
                    .color(if hw_sbx { pal.value_fg } else { pal.text_muted }),
                styled_toggler(pal, s.smart_vol_on, hw_sbx, |on| {
                    Message::ApplyOp(ControlOp::SmartVolOn(on))
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            styled_slider(
                pal,
                0.0,
                100.0,
                s.smart_vol_level as f64,
                hw_sbx,
                |v| Message::ApplyOp(ControlOp::SmartVolLevel(v.round() as i64)),
                None,
            ),
            mode_row,
        ]
        .spacing(10),
    );
    content = content.push(smart_card);

    // Dialog Plus
    content = content.push(fx_slider_card(
        pal,
        t.fx_dialog_plus,
        t.fx_dialog_plus_desc,
        "%",
        hw_sbx,
        s.dialog_plus_on,
        0.0,
        100.0,
        s.dialog_plus_level,
        |on| Message::ApplyOp(ControlOp::DialogPlusOn(on)),
        |v| Message::ApplyOp(ControlOp::DialogPlusLevel(v.round() as i64)),
    ));

    content.into()
}
