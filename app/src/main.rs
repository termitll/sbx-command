// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Unified pure-Rust desktop and CLI entrypoint for `sbx-command`.
//!
//! Dispatches standalone diagnostic/setup tools (`diagnose`, `fix-sound`,
//! `extract-ae9`, `install-dkms` and `sbx-*` symlinks), runs headless `--check`,
//! or launches the DE-agnostic `iced` graphical interface.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use sbx_core::alsa_backend::{ControlOp, create_backend_with_demo_model};
use sbx_core::cli::try_handle_cli;
use sbx_core::diagnostics::{CheckStatus, collect_diagnostics};
use sbx_core::model::CardModel;
use sbx_core::profiles::load_all_profiles;
use sbx_core::settings::{LangPreference, load_settings};
use sbx_core::ui;

/// When invoked directly as AppImage's `AppRun` ELF entrypoint, configures `APPDIR`,
/// `PATH`, `XDG_DATA_DIRS`, and fallback `ALSA_CONFIG_DIR` cleanly and `exec()`s into
/// `usr/bin/sbx-command` (or multi-call `sbx-*` symlinks matching `ARGV0`).
fn maybe_exec_appimage_apprun(raw_args: &[String]) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    if exe.file_name().and_then(|n| n.to_str()) != Some("AppRun") {
        return;
    }
    let Some(appdir) = exe.parent() else {
        return;
    };
    let usr_bin = appdir.join("usr/bin");
    let main_bin = usr_bin.join("sbx-command");
    if !main_bin.is_file() {
        return;
    }

    let invoked = std::env::var("ARGV0")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| raw_args.first().cloned())
        .unwrap_or_default();
    let invoked_base = Path::new(&invoked)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let target_bin: PathBuf = if invoked_base.ends_with("-diagnose") {
        usr_bin.join("sbx-diagnose")
    } else if invoked_base.ends_with("-fix-sound") {
        usr_bin.join("sbx-fix-sound")
    } else if invoked_base.ends_with("-extract-ae9") {
        usr_bin.join("sbx-extract-ae9")
    } else if invoked_base.ends_with("-install-dkms") {
        usr_bin.join("sbx-install-dkms")
    } else {
        main_bin
    };

    let mut path_val = std::env::var_os("PATH").unwrap_or_default();
    if !path_val.is_empty() {
        path_val.push(":");
    }
    path_val.push(usr_bin.as_os_str());
    path_val.push(":");
    path_val.push(appdir.join("usr/sbin").as_os_str());

    let mut xdg_data = std::env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| OsString::from("/usr/local/share:/usr/share"));
    xdg_data.push(":");
    xdg_data.push(appdir.join("usr/share").as_os_str());

    let mut cmd = Command::new(&target_bin);
    cmd.args(raw_args.iter().skip(1))
        .env("APPDIR", appdir.as_os_str())
        .env("PATH", path_val)
        .env("XDG_DATA_DIRS", xdg_data);

    let alsa_dir = appdir.join("usr/share/alsa");
    if std::env::var_os("ALSA_CONFIG_DIR").is_none_or(|v| v.is_empty())
        && !Path::new("/usr/share/alsa/alsa.conf").exists()
        && alsa_dir.is_dir()
    {
        cmd.env("ALSA_CONFIG_DIR", alsa_dir);
    }

    let err = cmd.exec();
    eprintln!("Failed to exec {}: {err}", target_bin.display());
    std::process::exit(127);
}

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    maybe_exec_appimage_apprun(&raw_args);
    if let Some(code) = try_handle_cli(&raw_args) {
        std::process::exit(code);
    }

    let mut preferred_card: Option<String> = None;
    let mut force_demo = false;
    let mut demo_model = CardModel::Ae7;
    let mut headless_check = false;
    let mut forced_lang: Option<LangPreference> = None;

    let mut args = raw_args.into_iter().skip(1);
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
                    "sbx-command — Unofficial Sound Blaster Control Center (Pure Rust + ALSA + iced)\n\
                     Usage:\n\
                       sbx-command [--card <id_or_name>] [--demo] [--demo-model ae7|ae5|ae9|sbz|fxv2|fxpro] [--check] [--lang <code>]\n\
                       sbx-command diagnose\n\
                       sbx-command fix-sound [headphone|speakers]\n\
                       sbx-command extract-ae9 [--exe <path> | --sys <path> | --windows <dir>] [--out <path>]\n\
                       sudo sbx-command install-dkms [kernel_version]\n\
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

    // WSLg's Weston rdprail-shell segfaults on sctk-adwaita CSD subsurfaces;
    // when Xwayland DISPLAY is available under /mnt/wslg, use X11 unless SBX_WAYLAND=1.
    if std::path::Path::new("/mnt/wslg").exists()
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var_os("SBX_WAYLAND").is_none()
    {
        // SAFETY: Executed on the main thread prior to starting iced or spawning threads.
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
        }
    }

    if let Err(e) = ui::run_gui(ui::LaunchConfig {
        preferred_card,
        force_demo,
        demo_model,
        forced_lang,
    }) {
        eprintln!("Failed starting GUI: {e}");
        std::process::exit(1);
    }
}
