// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` Playback, Output Routing, DAC Filter, AE-5 RGB LED, and Speaker Calibration tab.

use iced::widget::{column, container, row, text};
use iced::{Alignment, Background, Border, Element, Length, border};

use crate::alsa_backend::ControlOp;
use crate::i18n::text as i18n_text;
use crate::model::{Ae7State, SPEAKER_CONFIGS};
use crate::settings::Lang;
use crate::ui::style::{
    IndexOption, Message, Palette, accent_button, card, led_swatch_button, styled_pick_list,
    styled_slider, styled_toggler,
};

const LED_PRESET_COLORS: [(u8, u8, u8); 6] = [
    (255, 30, 38),
    (0, 229, 255),
    (0, 220, 120),
    (255, 170, 0),
    (255, 255, 255),
    (0, 0, 0),
];

/// Renders the Playback, AE-5 LED strip, Speaker Config, and Calibration tab.
pub fn view<'a>(
    pal: Palette,
    s: &'a Ae7State,
    lang: Lang,
    test_status: &'a str,
) -> Element<'a, Message> {
    let t = i18n_text(lang);

    // Output Routing + Direct Mode + DAC card
    let outputs = IndexOption::list(&t.output_targets);
    let sel_out = outputs.get(s.output_target).cloned();
    let gains = IndexOption::list(&t.hp_gains);
    let sel_gain = gains.get(s.headphone_gain).cloned();
    let filters = IndexOption::list(&t.dac_filters);
    let sel_filter = filters.get(s.sound_filter).cloned();

    let mut routing_col = column![
        text(t.pb_title).size(16.0).color(pal.text_primary),
        kv_row(
            pal,
            t.pb_active_output,
            styled_pick_list(pal, outputs, sel_out, s.caps.has_output_select, |o| {
                Message::ApplyOp(ControlOp::OutputTarget(o.index))
            }),
        ),
        kv_row(
            pal,
            t.pb_auto_detect,
            styled_toggler(pal, s.hp_auto_detect, s.caps.has_hp_auto_detect, |on| {
                Message::ApplyOp(ControlOp::HpAutoDetect(on))
            }),
        ),
        kv_row(
            pal,
            t.pb_direct_mode,
            styled_toggler(pal, s.direct_mode, s.caps.has_direct_mode, |on| {
                Message::ApplyOp(ControlOp::DirectMode(on))
            }),
        ),
        kv_row(
            pal,
            t.pb_hp_gain,
            styled_pick_list(pal, gains, sel_gain, s.caps.has_hp_gain, |o| {
                Message::ApplyOp(ControlOp::HeadphoneGain(o.index))
            }),
        ),
        kv_row(
            pal,
            t.pb_dac_filter,
            styled_pick_list(pal, filters, sel_filter, s.caps.has_sound_filter, |o| {
                Message::ApplyOp(ControlOp::SoundFilter(o.index))
            }),
        ),
    ]
    .spacing(10);

    if s.caps.has_sbx_dsp && !s.caps.has_hp_gain && !s.caps.has_sound_filter {
        routing_col = routing_col.push(text(t.pb_dac_missing).size(11.5).color(pal.text_muted));
    }

    routing_col = routing_col.push(
        row![
            accent_button(pal, t.pb_test_btn, true, Message::RunSpeakerTest),
            text(test_status).size(12.0).color(pal.text_muted),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    let mut content = column![card(pal, true, routing_col)]
        .spacing(14)
        .width(Length::Fill);

    // AE-5 / AE-5 Plus RGB LED Strip
    if s.caps.has_led_strip {
        let [r, g, b] = s.led_strip_rgb;
        let mut preset_row = row![].spacing(6);
        for (idx, &(pr, pg, pb)) in LED_PRESET_COLORS.iter().enumerate() {
            preset_row = preset_row.push(led_swatch_button(
                pal,
                t.pb_led_presets[idx],
                (pr, pg, pb),
                (r, g, b) == (pr, pg, pb),
                Message::ApplyOp(ControlOp::LedStripColor(pr, pg, pb)),
            ));
        }

        let preview_swatch = container(iced::widget::Space::new().width(24.0).height(16.0)).style(move |_| {
            container::Style {
                background: Some(Background::Color(iced::Color::from_rgb8(r, g, b))),
                border: Border {
                    color: pal.border,
                    width: 1.0,
                    radius: border::Radius::from(4.0),
                },
                ..Default::default()
            }
        });

        let led_card = card(
            pal,
            false,
            column![
                text(t.pb_led_title).size(13.5).color(pal.text_primary),
                text(t.pb_led_hint).size(11.5).color(pal.text_muted),
                preset_row.wrap().vertical_spacing(6),
                row![
                    text(t.pb_led_count)
                        .size(12.5)
                        .color(pal.text_primary)
                        .width(Length::Fixed(185.0)),
                    styled_slider(
                        pal,
                        1.0,
                        100.0,
                        s.led_strip_count as f64,
                        true,
                        |v| Message::ApplyOp(ControlOp::LedStripCount(v.round() as i64)),
                        None,
                    ),
                    text(format!("{}/100", s.led_strip_count))
                        .size(12.5)
                        .color(pal.value_fg)
                        .width(Length::Fixed(60.0)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                row![
                    text(t.pb_led_color)
                        .size(12.5)
                        .color(pal.text_primary)
                        .width(Length::Fill),
                    preview_swatch,
                    text(format!("#{r:02X}{g:02X}{b:02X}"))
                        .size(12.5)
                        .color(pal.value_fg),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                rgb_row(pal, "R", r, true, move |nr| {
                    Message::ApplyOp(ControlOp::LedStripColor(nr, g, b))
                }),
                rgb_row(pal, "G", g, true, move |ng| {
                    Message::ApplyOp(ControlOp::LedStripColor(r, ng, b))
                }),
                rgb_row(pal, "B", b, true, move |nb| {
                    Message::ApplyOp(ControlOp::LedStripColor(r, g, nb))
                }),
            ]
            .spacing(10),
        );
        content = content.push(led_card);
    }

    // Speaker Configuration & Bass Redirection
    let spk_opts = if !s.speaker_cfg_options.is_empty() {
        IndexOption::from_strings(&s.speaker_cfg_options)
    } else {
        IndexOption::list(&SPEAKER_CONFIGS)
    };
    let sel_spk = spk_opts.get(s.speaker_cfg).cloned();
    let bass_ok = s.caps.has_bass_redirection;

    let spk_card = card(
        pal,
        false,
        column![
            text(t.pb_spk_title).size(13.5).color(pal.text_primary),
            kv_row(
                pal,
                t.pb_spk_cfg,
                styled_pick_list(
                    pal,
                    spk_opts,
                    sel_spk,
                    s.caps.has_speaker_cfg && !s.speaker_cfg_options.is_empty(),
                    |o| Message::ApplyOp(ControlOp::SpeakerCfg(o.index)),
                ),
            ),
            kv_row(
                pal,
                t.pb_full_front,
                styled_toggler(pal, s.full_range_front, bass_ok, |on| {
                    Message::ApplyOp(ControlOp::FullRangeFront(on))
                }),
            ),
            kv_row(
                pal,
                t.pb_full_rear,
                styled_toggler(pal, s.full_range_rear, bass_ok, |on| {
                    Message::ApplyOp(ControlOp::FullRangeRear(on))
                }),
            ),
            kv_row(
                pal,
                t.pb_bass_redir,
                styled_toggler(pal, s.bass_redirection, bass_ok, |on| {
                    Message::ApplyOp(ControlOp::BassRedirection(on))
                }),
            ),
            row![
                text(t.pb_bass_xover)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(185.0)),
                styled_slider(
                    pal,
                    1.0,
                    100.0,
                    s.bass_redirection_xover_step as f64,
                    bass_ok,
                    |v| Message::ApplyOp(ControlOp::BassRedirectionXover(v.round() as i64)),
                    None,
                ),
                text(format!("{} Hz", s.bass_redirection_xover_step * 10))
                    .size(12.5)
                    .color(if bass_ok { pal.value_fg } else { pal.text_muted })
                    .width(Length::Fixed(64.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                text(t.pb_sub_gain)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(185.0)),
                styled_slider(
                    pal,
                    -24.0,
                    24.0,
                    s.bass_redirection_sub_gain_db as f64,
                    s.caps.has_sub_gain,
                    |v| Message::ApplyOp(ControlOp::BassRedirectionSubGainDb(v.round() as i64)),
                    None,
                ),
                text(format!("{:+} dB", s.bass_redirection_sub_gain_db))
                    .size(12.5)
                    .color(if s.caps.has_sub_gain {
                        pal.value_fg
                    } else {
                        pal.text_muted
                    })
                    .width(Length::Fixed(64.0)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    );
    content = content.push(spk_card);

    // Speaker Calibration matrix
    let cal_ok = s.caps.has_spk_calibration;
    let cal_hint = if cal_ok { t.pb_cal_ok } else { t.pb_cal_missing };
    let mut cal_col = column![
        text(t.pb_cal_title).size(13.5).color(pal.text_primary),
        text(cal_hint).size(11.5).color(pal.text_muted),
        row![
            text(t.pb_cal_ch)
                .size(11.5)
                .color(pal.text_muted)
                .width(Length::Fixed(115.0)),
            text(t.pb_cal_gain)
                .size(11.5)
                .color(pal.text_muted)
                .width(Length::FillPortion(1)),
            text(t.pb_cal_delay)
                .size(11.5)
                .color(pal.text_muted)
                .width(Length::FillPortion(1)),
        ]
        .spacing(12),
    ]
    .spacing(8);

    for idx in 0..6 {
        let db = s.spk_cal_vol_db[idx];
        let ms = s.spk_cal_delay_ms[idx];
        cal_col = cal_col.push(
            row![
                text(t.pb_cal_channels[idx])
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(115.0)),
                row![
                    styled_slider(
                        pal,
                        -24.0,
                        24.0,
                        db as f64,
                        cal_ok,
                        move |v| Message::ApplyOp(ControlOp::SpkCalVolDb(idx, v.round() as i64)),
                        None,
                    ),
                    text(format!("{db:+} dB"))
                        .size(11.5)
                        .color(if cal_ok { pal.value_fg } else { pal.text_muted })
                        .width(Length::Fixed(48.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::FillPortion(1)),
                row![
                    styled_slider(
                        pal,
                        0.0,
                        25.0,
                        ms as f64,
                        cal_ok,
                        move |v| Message::ApplyOp(ControlOp::SpkCalDelayMs(idx, v.round() as i64)),
                        None,
                    ),
                    text(format!("{ms} ms"))
                        .size(11.5)
                        .color(if cal_ok { pal.value_fg } else { pal.text_muted })
                        .width(Length::Fixed(48.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Length::FillPortion(1)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
    }
    content = content.push(card(pal, false, cal_col));

    content.into()
}

fn kv_row<'a>(pal: Palette, label: &'a str, right: Element<'a, Message>) -> Element<'a, Message> {
    row![
        text(label)
            .size(12.5)
            .color(pal.text_primary)
            .width(Length::Fill),
        right,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn rgb_row<'a>(
    pal: Palette,
    ch: &'a str,
    val: u8,
    enabled: bool,
    on_change: impl Fn(u8) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        text(ch)
            .size(12.0)
            .color(pal.text_muted)
            .width(Length::Fixed(24.0)),
        styled_slider(
            pal,
            0.0,
            255.0,
            val as f64,
            enabled,
            move |v| on_change(v.round().clamp(0.0, 255.0) as u8),
            None,
        ),
        text(format!("{val}"))
            .size(12.0)
            .color(pal.value_fg)
            .width(Length::Fixed(34.0)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}
