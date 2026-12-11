// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` Recording, Input Routing, Mic Boost, and CrystalVoice DSP tab.

use iced::widget::{column, row, text};
use iced::{Alignment, Element, Length};

use crate::alsa_backend::ControlOp;
use crate::i18n::text as i18n_text;
use crate::model::{Ae7State, DriverFamily, MIC_BOOST_STEPS, VOICEFX_PRESETS};
use crate::settings::Lang;
use crate::ui::style::{
    IndexOption, Message, Palette, banner_warn, card, fx_slider_card, styled_pick_list,
    styled_slider, styled_toggler,
};

/// Renders the Recording, Input Routing, Mic Boost, and CrystalVoice tab.
pub fn view<'a>(pal: Palette, s: &'a Ae7State, lang: Lang) -> Element<'a, Message> {
    let t = i18n_text(lang);
    let cap_ok = s.caps.has_capture;
    let cv_ok = s.caps.has_crystalvoice;

    let hero = card(
        pal,
        true,
        row![
            column![
                text(t.rec_title).size(16.0).color(pal.text_primary),
                text(t.rec_desc).size(12.0).color(pal.text_muted),
            ]
            .spacing(3)
            .width(Length::Fill),
            text(t.rec_crystalvoice).size(13.0).color(pal.text_primary),
            styled_toggler(pal, s.in_fx_enabled, cv_ok, |on| {
                Message::ApplyOp(ControlOp::InFxEnable(on))
            }),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    );

    let mut content = column![hero].spacing(14).width(Length::Fill);

    if !cap_ok {
        content = content.push(banner_warn(pal, t.rec_ae9_disabled_banner));
    } else if !cv_ok {
        content = content.push(banner_warn(pal, t.rec_no_cv_banner));
    }

    // Input Source, Mic Boost, Capture Mute & Volume
    let input_opts = if !s.input_source_options.is_empty() {
        IndexOption::from_strings(&s.input_source_options)
    } else {
        let count = if s.caps.has_front_mic { 3 } else { 2 };
        IndexOption::list(&t.input_sources[..count])
    };
    let sel_input = input_opts.get(s.input_source).cloned();
    let boost_opts = IndexOption::list(&MIC_BOOST_STEPS);
    let sel_boost = boost_opts.get(s.mic_boost).cloned();

    let mic_card = card(
        pal,
        false,
        column![
            row![
                text(t.rec_input_src)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fill),
                styled_pick_list(pal, input_opts.clone(), sel_input, cap_ok && !input_opts.is_empty(), |o| {
                    Message::ApplyOp(ControlOp::InputSource(o.index))
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(t.rec_mic_boost)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fill),
                styled_pick_list(
                    pal,
                    boost_opts,
                    sel_boost,
                    cap_ok && s.driver_family != DriverFamily::UsbAudio,
                    |o| Message::ApplyOp(ControlOp::MicBoost(o.index)),
                ),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(t.rec_capture_en)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fill),
                styled_toggler(pal, s.capture_unmuted, cap_ok, |on| {
                    Message::ApplyOp(ControlOp::CaptureMute(on))
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(t.rec_capture_vol)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(185.0)),
                styled_slider(
                    pal,
                    0.0,
                    s.capture_vol_max.max(1) as f64,
                    s.capture_vol as f64,
                    cap_ok,
                    |v| Message::ApplyOp(ControlOp::CaptureVol(v.round() as i64)),
                    None,
                ),
                text(format!("{}", s.capture_vol))
                    .size(12.5)
                    .color(if cap_ok { pal.value_fg } else { pal.text_muted })
                    .width(Length::Fixed(42.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    );
    content = content.push(mic_card);

    // CrystalVoice Noise Reduction, Smart Volume, Voice Focus
    content = content.push(fx_slider_card(
        pal,
        t.rec_nr,
        t.rec_nr_desc,
        "%",
        cv_ok && s.caps.has_nr_level,
        s.nr_on,
        0.0,
        100.0,
        s.nr_level,
        |on| Message::ApplyOp(ControlOp::NrOn(on)),
        |v| Message::ApplyOp(ControlOp::NrLevel(v.round() as i64)),
    ));

    content = content.push(fx_slider_card(
        pal,
        t.rec_svm,
        t.rec_svm_desc,
        "%",
        cv_ok,
        s.mic_svm_on,
        0.0,
        100.0,
        s.mic_svm_level,
        |on| Message::ApplyOp(ControlOp::MicSvmOn(on)),
        |v| Message::ApplyOp(ControlOp::MicSvmLevel(v.round() as i64)),
    ));

    content = content.push(fx_slider_card(
        pal,
        t.rec_vf,
        t.rec_vf_desc,
        "deg",
        cv_ok,
        s.voice_focus_on,
        20.0,
        180.0,
        s.voice_focus_angle,
        |on| Message::ApplyOp(ControlOp::VoiceFocusOn(on)),
        |v| Message::ApplyOp(ControlOp::VoiceFocusAngle(v.round() as i64)),
    ));

    // AEC + VoiceFX Morphing
    let vfx_opts = IndexOption::list(&VOICEFX_PRESETS);
    let sel_vfx = vfx_opts.get(s.voicefx_preset).cloned();
    let aec_hint = if s.caps.has_echo_cancel {
        t.rec_aec_ok
    } else {
        t.rec_aec_disabled
    };

    let vfx_card = card(
        pal,
        false,
        column![
            row![
                column![
                    text(t.rec_aec).size(13.5).color(pal.text_primary),
                    text(aec_hint).size(11.5).color(pal.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                styled_toggler(pal, s.echo_cancel_on, cv_ok && s.caps.has_echo_cancel, |on| {
                    Message::ApplyOp(ControlOp::EchoCancelOn(on))
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(t.rec_voicefx)
                    .size(13.5)
                    .color(pal.text_primary)
                    .width(Length::Fill),
                styled_pick_list(pal, vfx_opts, sel_vfx, cv_ok, |o| {
                    Message::ApplyOp(ControlOp::VoiceFxPreset(o.index))
                }),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    );
    content = content.push(vfx_card);

    content.into()
}
