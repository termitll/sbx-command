// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! GTK4 desktop entrypoint and CLI self-check runner for `sbx-command`.
//!
//! Supports `--card`, `--demo`, `--demo-model`, `--check`, `--lang`, and `--help`
//! before booting the GTK4 application UI.

mod ui;

use gtk4::prelude::*;
use gtk4::Application;

use sbx_core::alsa_backend::{ControlOp, create_backend_with_demo_model};
use sbx_core::diagnostics::{CheckStatus, collect_diagnostics};
use sbx_core::model::CardModel;
use sbx_core::profiles::load_all_profiles;
use sbx_core::settings::{LangPreference, load_settings};
pub use sbx_core::{
    APP_REPO_URL, APP_VERSION, alsa_backend, diagnostics, i18n, logs, model, profiles, settings,
};

/// Parses CLI options, executes `--check` headless diagnostics if requested, or
/// launches the GTK4 application window.
fn main() {
    let mut preferred_card: Option<String> = None;
    let mut force_demo = false;
    let mut demo_model = CardModel::Ae7;
    let mut headless_check = false;
    let mut forced_lang: Option<LangPreference> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => force_demo = true,
            "--demo-model" => {
                if let Some(m) = args.next() {
                    if let Some(parsed) = CardModel::from_cli_str(&m) {
                        demo_model = parsed;
                        force_demo = true;
                    } else {
                        eprintln!(
                            "Unknown --demo-model '{m}' (expected: ae7, ae5, ae9, sbz, fxv2, fxpro)"
                        );
                        std::process::exit(2);
                    }
                } else {
                    eprintln!("Missing value for --demo-model");
                    std::process::exit(2);
                }
            }
            "--check" => headless_check = true,
            "--card" => {
                if let Some(c) = args.next() {
                    preferred_card = Some(c);
                } else {
                    eprintln!("Missing value for --card");
                    std::process::exit(2);
                }
            }
            "--lang" => {
                if let Some(l) = args.next() {
                    if let Some(parsed) = LangPreference::parse(&l) {
                        forced_lang = Some(parsed);
                    } else {
                        eprintln!(
                            "Unknown --lang '{l}' (expected: system, en, de, es, fr, it, zh-cn, zh-tw, ja, ko, pl, ru, nl, pt-br)"
                        );
                        std::process::exit(2);
                    }
                } else {
                    eprintln!("Missing value for --lang");
                    std::process::exit(2);
                }
            }
            "--help" | "-h" => {
                println!(
                    "sbx-command — Unofficial Sound Blaster Control Center (Rust + ALSA + GTK4)\n\
                     Usage: sbx-command [--card <id_or_name>] [--demo] [--demo-model ae7|ae5|ae9|sbz|fxv2|fxpro] [--check] [--lang <code>]\n\
                     \n\
                     Options:\n\
                       --card <id>           Target specific ALSA card index or name (e.g. Creative)\n\
                       --demo                Run with hardware simulator backend\n\
                       --demo-model <model>  Select simulated card: ae7, ae5, ae9, sbz, fxv2, fxpro (implies --demo)\n\
                       --check               Run CLI diagnostics + profile check and exit\n\
                       --lang <code>         Interface language: system, en, de, es, fr, it, zh-cn, zh-tw, ja, ko, pl, ru, nl, pt-br"
                );
                return;
            }
            other => {
                eprintln!("Unknown option: {other}");
                std::process::exit(2);
            }
        }
    }

    let app_settings = load_settings();
    let lang = forced_lang.unwrap_or(app_settings.lang).resolve();

    if headless_check {
        let mut backend =
            create_backend_with_demo_model(preferred_card.as_deref(), force_demo, demo_model);
        let state = backend.state().clone();
        println!(
            "Backend: {} [{}] (demo={})",
            state.backend_label, state.model_title, state.is_demo
        );
        for item in collect_diagnostics(&state, lang) {
            let tag = match item.status {
                CheckStatus::Ok => "OK",
                CheckStatus::Warning => "WARN",
                CheckStatus::Error => "ERR",
                CheckStatus::Info => "INFO",
            };
            println!("[{tag}] {}: {}", item.title, item.detail);
        }
        let profiles = load_all_profiles();
        println!("Loaded {} SBX profiles.", profiles.len());
        if state.is_demo {
            if state.caps.has_output_select {
                if let Err(e) = backend.apply(ControlOp::OutputTarget(1)) {
                    eprintln!("Demo OutputTarget self-check failed: {e}");
                    std::process::exit(1);
                }
            }
            if state.caps.has_direct_mode {
                if let Err(e) = backend.apply(ControlOp::DirectMode(true)) {
                    eprintln!("Demo DirectMode self-check failed: {e}");
                    std::process::exit(1);
                }
                if !backend.state().direct_mode || backend.state().out_fx_enabled {
                    eprintln!("Demo DirectMode state check failed");
                    std::process::exit(1);
                }
            }
            if state.caps.has_side_channel {
                if let Err(e) = backend.apply(ControlOp::SideVol(55)) {
                    eprintln!("Demo SideVol self-check failed: {e}");
                    std::process::exit(1);
                }
                if backend.state().side_vol != 55 {
                    eprintln!("Demo SideVol state check failed");
                    std::process::exit(1);
                }
            }
            if state.caps.has_led_strip {
                if let Err(e) = backend
                    .apply(ControlOp::LedStripColor(0, 229, 255))
                    .and_then(|()| backend.apply(ControlOp::LedStripCount(24)))
                {
                    eprintln!("Demo LED self-check failed: {e}");
                    std::process::exit(1);
                }
                if backend.state().led_strip_rgb != [0, 229, 255]
                    || backend.state().led_strip_count != 24
                {
                    eprintln!("Demo LED state check failed");
                    std::process::exit(1);
                }
            }
        }
        return;
    }

    let app = Application::builder()
        .application_id("io.github.soundblaster_ae7.Command")
        .build();

    let card_clone = preferred_card.clone();
    app.connect_activate(move |app| {
        ui::build_and_present(app, card_clone.clone(), force_demo, demo_model, forced_lang);
    });

    app.run_with_args(&[] as &[&str]);
}
