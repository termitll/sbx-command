// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` Hardware 10-Band Graphic Equalizer tab implementation.

use iced::widget::{canvas, column, row, text};
use iced::{Alignment, Element, Length};

use crate::alsa_backend::ControlOp;
use crate::i18n::text as i18n_text;
use crate::model::{Ae7State, EQ_BAND_LABELS};
use crate::settings::Lang;
use crate::ui::eq_curve::EqCurveProgram;
use crate::ui::style::{
    IndexOption, Message, Palette, banner_warn, card, chip_button, styled_pick_list,
    styled_toggler, styled_vslider,
};

/// Renders the Equalizer tab (preset dropdown, Reset Flat button, Bezier response curve,
/// Preamp slider, and 10 vertical `-24..=+24 dB` band sliders).
pub fn view<'a>(
    pal: Palette,
    s: &'a Ae7State,
    lang: Lang,
    curve_cache: &'a canvas::Cache,
) -> Element<'a, Message> {
    let t = i18n_text(lang);
    let hw_eq = s.caps.has_hardware_eq;
    let hw_bands = hw_eq && s.caps.has_eq_bands;
    let hw_presets = hw_eq && (s.caps.has_eq_preset || s.caps.has_eq_bands);

    let presets = IndexOption::list(&t.eq_presets);
    let sel_preset = presets.get(s.eq_preset.min(9)).cloned();

    let hero = card(
        pal,
        true,
        row![
            column![
                text(t.eq_title).size(16.0).color(pal.text_primary),
                text(t.eq_desc).size(12.0).color(pal.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
            styled_pick_list(pal, presets, sel_preset, hw_presets, |opt| {
                Message::ApplyOp(ControlOp::EqPreset(opt.index))
            }),
            chip_button(
                pal,
                t.eq_reset_flat,
                false,
                hw_presets || hw_bands,
                Message::ApplyOp(ControlOp::EqResetFlat),
            ),
            styled_toggler(pal, s.eq_on, hw_eq, |on| {
                Message::ApplyOp(ControlOp::EqOn(on))
            }),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    let mut content = column![hero].spacing(14).width(Length::Fill);

    if !hw_eq {
        content = content.push(banner_warn(pal, t.eq_no_hw_banner));
    } else if !hw_bands {
        content = content.push(banner_warn(pal, t.eq_bands_missing));
    }

    let curve_card = card(
        pal,
        false,
        EqCurveProgram {
            bands_db: s.eq_bands_db,
            preamp_db: s.eq_preamp_db,
            active: s.eq_on && !s.direct_mode,
            dark: pal.dark,
            cache: curve_cache,
        }
        .view(),
    );
    content = content.push(curve_card);

    let mut sliders_row = row![
        column![
            text(format!("{:+} dB", s.eq_preamp_db))
                .size(11.5)
                .color(if hw_bands && s.caps.has_eq_preamp {
                    pal.value_fg
                } else {
                    pal.text_muted
                }),
            styled_vslider(
                pal,
                -24.0,
                24.0,
                s.eq_preamp_db as f64,
                200.0,
                hw_bands && s.caps.has_eq_preamp,
                |v| Message::EqPreampChanged(v.round() as i64),
                Some(Message::EqPreampCommit),
            ),
            text(t.eq_preamp).size(11.5).color(pal.text_primary),
        ]
        .spacing(6)
        .align_x(Alignment::Center)
        .width(Length::FillPortion(1))
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    for (idx, freq_lbl) in EQ_BAND_LABELS.iter().enumerate() {
        let db = s.eq_bands_db[idx];
        sliders_row = sliders_row.push(
            column![
                text(format!("{db:+} dB"))
                    .size(11.5)
                    .color(if hw_bands { pal.value_fg } else { pal.text_muted }),
                styled_vslider(
                    pal,
                    -24.0,
                    24.0,
                    db as f64,
                    200.0,
                    hw_bands,
                    move |v| Message::EqBandChanged(idx, v.round() as i64),
                    Some(Message::EqBandCommit(idx)),
                ),
                text(*freq_lbl).size(11.0).color(pal.text_muted),
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::FillPortion(1)),
        );
    }

    let mut sliders_col = column![].spacing(10);
    if hw_bands {
        let hint = if s.caps.has_eq_preamp {
            t.eq_preamp_ok
        } else {
            t.eq_preamp_missing
        };
        sliders_col = sliders_col.push(text(hint).size(11.5).color(pal.text_muted));
    }
    sliders_col = sliders_col.push(sliders_row);
    content = content.push(card(pal, false, sliders_col));

    content.into()
}
