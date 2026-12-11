// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` About & Diagnostic Log Collector tab implementation.

use iced::widget::{column, row, text, text_editor};
use iced::{Alignment, Element, Length};

use crate::diagnostics::CheckStatus;
use crate::i18n::text as i18n_text;
use crate::settings::Lang;
use crate::ui::style::{
    LogStatus, Message, Palette, accent_button, badge, card, chip_button, styled_text_editor,
};
use crate::{APP_REPO_URL, APP_VERSION};

/// Renders the About card and interactive Log Collector / Export view.
pub fn view<'a>(
    pal: Palette,
    lang: Lang,
    has_log_text: bool,
    log_status: &'a LogStatus,
    log_content: &'a text_editor::Content,
) -> Element<'a, Message> {
    let t = i18n_text(lang);

    let about_card = card(
        pal,
        true,
        column![
            text(t.about_title).size(16.0).color(pal.text_primary),
            text(t.about_desc).size(12.0).color(pal.text_muted),
            row![
                text(t.about_version)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(160.0)),
                badge(pal, CheckStatus::Info, format!("v{APP_VERSION}")),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(t.about_frontend)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(160.0)),
                text("Pure Rust / iced (sbx-command)")
                    .size(12.0)
                    .color(pal.text_muted),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(t.about_license)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(160.0)),
                text("GPL-2.0-or-later")
                    .size(12.0)
                    .color(pal.text_muted),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(t.about_repo)
                    .size(12.5)
                    .color(pal.text_primary)
                    .width(Length::Fixed(160.0)),
                chip_button(pal, APP_REPO_URL, false, true, Message::OpenRepoUrl),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    );

    let status_text = match log_status {
        LogStatus::Empty => t.logs_status_empty.to_string(),
        LogStatus::Collecting => t.logs_status_collecting.to_string(),
        LogStatus::Ready => t.logs_status_ready.to_string(),
        LogStatus::Copied => t.logs_status_copied.to_string(),
        LogStatus::Saved => t.logs_status_saved.to_string(),
        LogStatus::Failed(err) => format!("Error: {err}"),
    };

    let collecting = matches!(log_status, LogStatus::Collecting);
    let logs_card = card(
        pal,
        false,
        column![
            text(t.logs_title).size(13.5).color(pal.text_primary),
            text(t.logs_desc).size(11.5).color(pal.text_muted),
            row![
                accent_button(pal, t.logs_collect_btn, !collecting, Message::CollectLogs),
                chip_button(
                    pal,
                    t.logs_save_btn,
                    false,
                    has_log_text && !collecting,
                    Message::SaveLogsRequested,
                ),
                chip_button(
                    pal,
                    t.logs_copy_btn,
                    false,
                    has_log_text && !collecting,
                    Message::CopyLogs,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(status_text).size(11.5).color(pal.text_muted),
            styled_text_editor(pal, log_content),
        ]
        .spacing(10),
    );

    column![about_card, logs_card]
        .spacing(14)
        .width(Length::Fill)
        .into()
}
