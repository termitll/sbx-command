// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! `iced` About & Diagnostic Log Collector tab implementation.

use iced::widget::{Space, column, row, text, text_editor};
use iced::{Alignment, Element, Length};

use crate::diagnostics::CheckStatus;
use crate::i18n::text as i18n_text;
use crate::settings::Lang;
use crate::ui::style::{
    LogStatus, Message, Palette, accent_button, badge, card, chip_button, link_button,
    styled_text_editor,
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

    let info_row = |label: &'a str, value: Element<'a, Message>| {
        row![
            text(label)
                .size(13.0)
                .color(pal.text_primary)
                .width(Length::Fixed(185.0)),
            value,
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    };

    let about_card = card(
        pal,
        true,
        column![
            text(t.about_title).size(16.0).color(pal.text_primary),
            text(t.about_desc).size(12.5).color(pal.text_muted),
            Space::new().height(2.0),
            info_row(
                t.about_version,
                badge(pal, CheckStatus::Info, format!("v{APP_VERSION}")),
            ),
            info_row(
                t.about_frontend,
                text("Pure Rust / iced (sbx-command)")
                    .size(12.5)
                    .color(pal.text_muted)
                    .into(),
            ),
            info_row(
                t.about_license,
                text("GPL-2.0-or-later")
                    .size(12.5)
                    .color(pal.text_muted)
                    .into(),
            ),
            info_row(
                t.about_repo,
                link_button(pal, APP_REPO_URL, Message::OpenRepoUrl),
            ),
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
            text(t.logs_title).size(14.5).color(pal.text_primary),
            text(t.logs_desc).size(12.0).color(pal.text_muted),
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
