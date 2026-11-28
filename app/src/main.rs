mod ui;

use gtk4::prelude::*;
use gtk4::Application;

use sbx_core::alsa_backend::{ControlOp, create_backend};
use sbx_core::diagnostics::{CheckStatus, collect_diagnostics};
use sbx_core::profiles::load_all_profiles;
use sbx_core::settings::{Lang, load_settings};
pub use sbx_core::{alsa_backend, diagnostics, i18n, model, profiles, settings};

fn main() {
    let mut preferred_card: Option<String> = None;
    let mut force_demo = false;
    let mut headless_check = false;
    let mut forced_lang: Option<Lang> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => force_demo = true,
            "--check" => headless_check = true,
            "--card" => {
                preferred_card = args.next();
            }
            "--lang" => {
                if let Some(l) = args.next() {
                    forced_lang = match l.to_ascii_lowercase().as_str() {
                        "ru" => Some(Lang::Ru),
                        "en" => Some(Lang::En),
                        _ => None,
                    };
                }
            }
            "--help" | "-h" => {
                println!(
                    "sbx-command — Sound Blaster AE-7 Control Center (Rust + ALSA + GTK4)\n\
                     Usage: sbx-command [--card <id_or_name>] [--demo] [--check] [--lang en|ru]\n\
                     \n\
                     Options:\n\
                       --card <id>    Target specific ALSA card index or name (e.g. Creative)\n\
                       --demo         Run with AE-7 Simulator backend\n\
                       --check        Run CLI diagnostics + profile check and exit\n\
                       --lang en|ru   Override interface language"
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
    let lang = forced_lang.unwrap_or(app_settings.lang);

    if headless_check {
        let mut backend = create_backend(preferred_card.as_deref(), force_demo);
        let state = backend.state().clone();
        println!("Backend: {} (demo={})", state.backend_label, state.is_demo);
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
            let _ = backend.apply(ControlOp::OutputTarget(1));
            let _ = backend.apply(ControlOp::DirectMode(true));
            assert!(backend.state().direct_mode);
            assert!(!backend.state().out_fx_enabled);
        }
        return;
    }

    let app = Application::builder()
        .application_id("io.github.soundblaster_ae7.Command")
        .build();

    let card_clone = preferred_card.clone();
    app.connect_activate(move |app| {
        ui::build_and_present(app, card_clone.clone(), force_demo, forced_lang);
    });

    app.run_with_args(&[] as &[&str]);
}
