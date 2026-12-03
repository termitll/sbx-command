// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Diagnostic log report bundle collector with timeout protection and PII redaction.
//!
//! Produces a self-contained plain-text snapshot containing application metadata,
//! hardware capability flags, OS/kernel version, filtered `lspci`/`lsusb` output,
//! ALSA/DKMS state, firmware presence, kernel ring buffer audio lines, and raw
//! kcontrol dumps, while scrubbing `$HOME` and `$USER` paths via `redact_sensitive`.

use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::alsa_backend::RawControlInfo;
use crate::diagnostics::{CheckStatus, collect_diagnostics};
use crate::model::Ae7State;
use crate::profiles::{config_dir, write_file_atomic_private};
use crate::settings::Lang;
use crate::{APP_REPO_URL, APP_VERSION};

/// Maximum bytes read from `stdout` of any external diagnostic subprocess (`48 KiB`).
const MAX_CMD_OUTPUT_BYTES: usize = 48 * 1024;
/// Hard wall-clock timeout applied to each external diagnostic subprocess.
const CMD_TIMEOUT: Duration = Duration::from_secs(3);

/// Formats a UTC `YYYY-MM-DD HH:MM:SS UTC` and compact `YYYYMMDD-HHMMSS` timestamp without extra crates.
fn utc_timestamps() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;

    // Howard Hinnant's civil-from-days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    (
        format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02} UTC"),
        format!("{y:04}{m:02}{d:02}-{hh:02}{mm:02}{ss:02}"),
    )
}

/// Returns a suggested filename for saving collected diagnostic logs.
pub fn suggested_log_filename() -> String {
    let (_, compact) = utc_timestamps();
    format!("sbx-command-logs-{compact}.txt")
}

/// Saves a collected log report atomically with `0600` private permissions on Unix.
pub fn save_log_report(path: &Path, content: &str) -> Result<(), String> {
    write_file_atomic_private(path, content.as_bytes())
}

/// Replaces the current user's home path and username before displaying or exporting logs.
pub fn redact_sensitive(input: &str) -> String {
    let mut out = input.to_string();
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() && trimmed != "/" {
            out = out.replace(trimmed, "~");
        }
    }
    if let Ok(user) = std::env::var("USER") {
        let u = user.trim();
        if !u.is_empty() && u.len() >= 2 {
            out = out.replace(&format!("/home/{u}"), "/home/<user>");
            out = out.replace(&format!("/run/user/{u}"), "/run/user/<user>");
        }
    }
    out
}

/// Runs a fixed read-only command (`bin` + `args`, never a shell) with a hard timeout and output cap.
fn run_cmd_capped(bin: &str, args: &[&str]) -> String {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return format!("[unavailable: {bin}: {e}]"),
    };

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let read_limited = |pipe_opt: Option<std::process::ChildStdout>| {
        thread::spawn(move || -> Vec<u8> {
            let Some(mut p) = pipe_opt else {
                return Vec::new();
            };
            let mut buf = Vec::new();
            let _ = (&mut p)
                .take(MAX_CMD_OUTPUT_BYTES as u64)
                .read_to_end(&mut buf);
            buf
        })
    };
    let read_err_limited = |pipe_opt: Option<std::process::ChildStderr>| {
        thread::spawn(move || -> Vec<u8> {
            let Some(mut p) = pipe_opt else {
                return Vec::new();
            };
            let mut buf = Vec::new();
            let _ = (&mut p).take(8192).read_to_end(&mut buf);
            buf
        })
    };

    let t_out = read_limited(stdout_pipe);
    let t_err = read_err_limited(stderr_pipe);

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= CMD_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => break None,
        }
    };

    let out_bytes = t_out.join().unwrap_or_default();
    let err_bytes = t_err.join().unwrap_or_default();
    let stdout = String::from_utf8_lossy(&out_bytes).trim_end().to_string();
    let stderr = String::from_utf8_lossy(&err_bytes).trim_end().to_string();

    if status.is_none() {
        return format!("[timeout after {}s: {bin}]\n{stdout}", CMD_TIMEOUT.as_secs());
    }
    if stdout.is_empty() && !stderr.is_empty() {
        return format!("[stderr: {stderr}]");
    }
    stdout
}

/// Filters `text` case-insensitively, keeping lines matching any substring in `patterns`.
fn filter_lines_ci(text: &str, patterns: &[&str]) -> Vec<String> {
    text.lines()
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            patterns.iter().any(|p| lower.contains(p))
        })
        .map(ToString::to_string)
        .collect()
}

/// Reads a plain-text file with trailing whitespace trimmed, or returns an error marker string.
fn read_trimmed_file(path: &str) -> String {
    match fs::read_to_string(path) {
        Ok(s) => s.trim_end().to_string(),
        Err(e) => format!("[unreadable {path}: {e}]"),
    }
}

/// Collects a full, read-only diagnostic log report covering app version, driver/kernel topology,
/// firmware, WirePlumber/PipeWire, kernel logs, and live ALSA kcontrols.
pub fn collect_log_report(
    state: &Ae7State,
    raw_controls: &[RawControlInfo],
    lang: Lang,
    frontend_label: &str,
) -> String {
    let (utc_now, _) = utc_timestamps();
    let mut out = String::with_capacity(8192);

    let _ = writeln!(out, "================================================================");
    let _ = writeln!(out, " SBX Command Diagnostic Log Bundle");
    let _ = writeln!(out, "================================================================");
    let _ = writeln!(out, "App Version   : {APP_VERSION}");
    let _ = writeln!(out, "Repository    : {APP_REPO_URL}");
    let _ = writeln!(out, "Frontend      : {frontend_label}");
    let _ = writeln!(out, "Collected At  : {utc_now}");
    let _ = writeln!(
        out,
        "Card State    : {} | Driver: {:?} | Backend: {} | Demo: {} | Card Index: {:?}",
        state.model_title, state.driver_family, state.backend_label, state.is_demo, state.card_index
    );

    let c = &state.caps;
    let _ = writeln!(
        out,
        "Capabilities  : sbx_dsp={} hw_eq={} eq_bands={} eq_preset={} eq_preamp={} direct_mode={} out_sel={} hp_auto={} spk_cfg={} bass_redir={} sub_gain={} spk_cal={} cv={} nr_lvl={} aec={} capture={} hp_gain={} filter={} led={} front_mic={} side_ch={}",
        c.has_sbx_dsp,
        c.has_hardware_eq,
        c.has_eq_bands,
        c.has_eq_preset,
        c.has_eq_preamp,
        c.has_direct_mode,
        c.has_output_select,
        c.has_hp_auto_detect,
        c.has_speaker_cfg,
        c.has_bass_redirection,
        c.has_sub_gain,
        c.has_spk_calibration,
        c.has_crystalvoice,
        c.has_nr_level,
        c.has_echo_cancel,
        c.has_capture,
        c.has_hp_gain,
        c.has_sound_filter,
        c.has_led_strip,
        c.has_front_mic,
        c.has_side_channel
    );
    let _ = writeln!(
        out,
        "EQ Snapshot   : eq_on={} out_fx={} direct_mode={} preset={} preamp={}dB bands={:?}",
        state.eq_on,
        state.out_fx_enabled,
        state.direct_mode,
        state.eq_preset,
        state.eq_preamp_db,
        state.eq_bands_db
    );

    let _ = writeln!(out, "\n--- 1. Built-in Diagnostics ---");
    for item in collect_diagnostics(state, lang) {
        let tag = match item.status {
            CheckStatus::Ok => "OK",
            CheckStatus::Warning => "WARN",
            CheckStatus::Error => "ERR",
            CheckStatus::Info => "INFO",
        };
        let _ = writeln!(out, "[{tag}] {}: {}", item.title, item.detail);
    }

    let _ = writeln!(out, "\n--- 2. OS & Kernel ---");
    let _ = writeln!(out, "uname         : {}", run_cmd_capped("uname", &["-srmo"]));
    if let Ok(os_rel) = fs::read_to_string("/etc/os-release") {
        let summary: Vec<&str> = os_rel
            .lines()
            .filter(|l| l.starts_with("PRETTY_NAME=") || l.starts_with("VERSION_ID="))
            .collect();
        if !summary.is_empty() {
            let _ = writeln!(out, "os-release    : {}", summary.join(" | "));
        }
    }
    let _ = writeln!(out, "/proc/version : {}", read_trimmed_file("/proc/version"));
    let _ = writeln!(out, "/proc/cmdline : {}", read_trimmed_file("/proc/cmdline"));

    let _ = writeln!(out, "\n--- 3. PCIe / USB Topology ---");
    let pci = run_cmd_capped("lspci", &["-nn"]);
    let pci_hits = filter_lines_ci(
        &pci,
        &[
            "1102:", "10ec:1220", "10ec:0898", "1b21:1080", "10e3:8111", "creative", "audio",
        ],
    );
    if pci_hits.is_empty() {
        let _ = writeln!(out, "lspci (filtered): [no matching audio/Creative PCIe lines]");
    } else {
        for line in pci_hits {
            let _ = writeln!(out, "  {line}");
        }
    }

    let usb = run_cmd_capped("lsusb", &[]);
    let usb_hits = filter_lines_ci(&usb, &["041e:", "creative", "audigy", "audio"]);
    if usb_hits.is_empty() {
        let _ = writeln!(out, "lsusb (filtered): [no matching Creative/audio USB lines]");
    } else {
        for line in usb_hits {
            let _ = writeln!(out, "  {line}");
        }
    }

    let _ = writeln!(out, "\n--- 4. ALSA Cards & Loaded Kernel Modules ---");
    let _ = writeln!(out, "/proc/asound/cards:\n{}", read_trimmed_file("/proc/asound/cards"));
    if let Ok(mods) = fs::read_to_string("/proc/modules") {
        let mod_hits = filter_lines_ci(&mods, &["snd_hda", "ca0132", "snd_usb_audio", "snd_pcm"]);
        let _ = writeln!(out, "Loaded audio modules:");
        if mod_hits.is_empty() {
            let _ = writeln!(out, "  [none loaded]");
        } else {
            for line in mod_hits {
                let _ = writeln!(out, "  {line}");
            }
        }
    }
    let dkms_status = run_cmd_capped("dkms", &["status"]);
    if !dkms_status.is_empty() {
        let _ = writeln!(out, "dkms status:\n{dkms_status}");
    }

    let _ = writeln!(out, "\n--- 5. Firmware, Modprobe & WirePlumber Configs ---");
    let fw_paths = [
        "/lib/firmware/ctefx.bin",
        "/lib/firmware/ctefx.bin.zst",
        "/lib/firmware/ctefx-desktop.bin",
        "/lib/firmware/ctefx-desktop.bin.zst",
        "/usr/lib/firmware/ctefx.bin",
        "/usr/lib/firmware/ctefx.bin.zst",
        "/usr/lib/firmware/ctefx-desktop.bin",
        "/usr/lib/firmware/ctefx-desktop.bin.zst",
        "/lib/firmware/ae9-dsp-output-overlay.bin",
        "/usr/lib/firmware/ae9-dsp-output-overlay.bin",
    ];
    for p in fw_paths {
        if let Ok(meta) = fs::metadata(p) {
            let _ = writeln!(out, "  [present] {p} ({} bytes)", meta.len());
        }
    }
    let wp_sys_paths = [
        "/etc/modprobe.d/ae7-hda.conf",
        "/etc/wireplumber/wireplumber.conf.d/51-ae7.conf",
        "/etc/wireplumber/wireplumber.conf.d/52-ae7-kde.conf",
        "/etc/wireplumber/wireplumber.conf.d/51-ae9-soft-mixer.conf",
        "/etc/wireplumber/wireplumber.conf.d/52-ae9-no-capture.conf",
    ];
    for p in wp_sys_paths {
        if Path::new(p).exists() {
            let _ = writeln!(out, "  [present] {p}");
        }
    }
    if let Some(wp_user_dir) = crate::profiles::xdg_config_root()
        .map(|r| r.join("wireplumber/wireplumber.conf.d"))
    {
        if let Ok(entries) = fs::read_dir(&wp_user_dir) {
            for ent in entries.flatten() {
                let _ = writeln!(out, "  [user wp] {}", ent.path().display());
            }
        }
    }
    if let Some(cfg_dir) = config_dir() {
        let settings_path = cfg_dir.join("settings.json");
        if settings_path.exists() {
            let _ = writeln!(
                out,
                "settings.json : {}",
                read_trimmed_file(&settings_path.to_string_lossy())
            );
        }
    }
    let _ = writeln!(
        out,
        "systemd user  : {}",
        run_cmd_capped(
            "systemctl",
            &["--user", "is-active", "pipewire", "pipewire-pulse", "wireplumber"]
        )
        .replace('\n', ", ")
    );

    let _ = writeln!(out, "\n--- 6. Kernel Ring / Journal Audio Messages ---");
    let klog = run_cmd_capped("journalctl", &["-k", "-n", "120", "--no-pager"]);
    let klog_src = if klog.starts_with("[unavailable") || klog.starts_with("[stderr:") {
        run_cmd_capped("dmesg", &["--kernel", "-T"])
    } else {
        klog
    };
    let khits = filter_lines_ci(
        &klog_src,
        &["ca0132", "hda", "snd", "1102", "creative", "asmedia", "1b21", "iommu"],
    );
    if khits.is_empty() {
        let first_line = klog_src.lines().next().unwrap_or("none");
        let _ = writeln!(out, "  [no matching audio kernel log lines; status: {first_line}]");
    } else {
        for line in khits.into_iter().rev().take(60).collect::<Vec<_>>().into_iter().rev() {
            let _ = writeln!(out, "  {line}");
        }
    }

    let _ = writeln!(
        out,
        "\n--- 7. Active ALSA Raw Controls ({} entries) ---",
        raw_controls.len()
    );
    for ctl in raw_controls {
        let _ = writeln!(out, "  {:<44} | {:<15} | {}", ctl.name, ctl.kind, ctl.summary);
    }

    redact_sensitive(&out)
}
