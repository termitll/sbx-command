// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Pure-Rust CLI utilities embedded directly into `sbx-command`.
//!
//! Replaces all legacy shell helper scripts (`diagnose-ae7.sh`, `fix-sound-now.sh`,
//! `extract-ae9-overlay.sh`, and `install-ae7-dkms.sh`) via both explicit subcommands
//! (`diagnose`, `fix-sound`, `extract-ae9`, `install-dkms`, or `--diagnose` etc.)
//! and `argv[0]` multi-call symlinks (`sbx-diagnose`, `sbx-fix-sound`,
//! `sbx-extract-ae9`, `sbx-install-dkms`).

use std::ffi::CString;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use alsa::ctl::{ElemId, ElemIface, ElemType, ElemValue};
use alsa::hctl::HCtl;
use alsa::mixer::{Mixer, SelemChannelId, SelemId};
use sha2::{Digest, Sha256};

use crate::alsa_backend::probe_sound_blaster_card;
use crate::profiles::xdg_config_root;

/// Verified SHA-256 digest of the 432-byte Sound Blaster AE-9 DSP output overlay.
const AE9_OVERLAY_SHA256: &str = "ecc0740bde7ead2be16526edb9d6089ca6413c672679ceeb33b0f13b712dfe1c";
const AE9_OVERLAY_SIZE: usize = 432;
const AE9_MARKER_OFFSET: usize = 336;
const AE9_MARKER_BYTES: [u8; 4] = 0x0080_0082u32.to_le_bytes();

/// Default embedded WirePlumber rule preventing CA0132 output reset on login/restart.
const EMBEDDED_WP_51_AE7: &str = include_str!("../../configs/wireplumber/51-ae7.conf");
/// Embedded DKMS build recipes & CA0132 extension patch so standalone binaries work anywhere.
const EMBEDDED_DKMS_KBUILD: &str = include_str!("../../kernel/dkms/Kbuild");
const EMBEDDED_DKMS_MAKEFILE: &str = include_str!("../../kernel/dkms/Makefile");
const EMBEDDED_DKMS_CONF: &str = include_str!("../../kernel/dkms/dkms.conf");
const EMBEDDED_DKMS_PATCH: &str = include_str!("../../kernel/patches/0001-ca0132-ae7-sbc-controls.patch");

static TMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

/// Subcommand mode dispatched from `argv[0]` basename or explicit CLI flag/verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliMode {
    Diagnose,
    FixSound,
    ExtractAe9,
    InstallDkms,
}

/// Checks `argv[0]` symlink name or `args[1]` verb/flag and runs the matching CLI utility.
///
/// Returns `Some(exit_code)` if a CLI subcommand executed, or `None` when GUI/`--check`
/// handling should continue.
pub fn try_handle_cli(raw_args: &[String]) -> Option<i32> {
    let argv0 = raw_args
        .first()
        .and_then(|p| Path::new(p).file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("sbx-command");

    let by_name = match argv0 {
        s if s.ends_with("-diagnose") => Some(CliMode::Diagnose),
        s if s.ends_with("-fix-sound") => Some(CliMode::FixSound),
        s if s.ends_with("-extract-ae9") => Some(CliMode::ExtractAe9),
        s if s.ends_with("-install-dkms") => Some(CliMode::InstallDkms),
        _ => None,
    };

    if let Some(mode) = by_name {
        return Some(dispatch_mode(mode, &raw_args[1..]));
    }

    let first = raw_args.get(1).map(String::as_str)?;
    let by_arg = match first {
        "--diagnose" | "diagnose" => Some(CliMode::Diagnose),
        "--fix-sound" | "fix-sound" => Some(CliMode::FixSound),
        "--extract-ae9" | "extract-ae9" => Some(CliMode::ExtractAe9),
        "--install-dkms" | "install-dkms" => Some(CliMode::InstallDkms),
        _ => None,
    }?;

    Some(dispatch_mode(by_arg, &raw_args[2..]))
}

fn dispatch_mode(mode: CliMode, args: &[String]) -> i32 {
    match mode {
        CliMode::Diagnose => run_diagnose(args),
        CliMode::FixSound => run_fix_sound(args),
        CliMode::ExtractAe9 => run_extract_ae9(args),
        CliMode::InstallDkms => run_install_dkms(args),
    }
}

/// RAII private (`0700`) temporary directory deleted automatically on drop.
struct PrivateTempDir {
    path: PathBuf,
}

impl PrivateTempDir {
    fn new(prefix: &str) -> Result<Self, String> {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        for _ in 0..64 {
            let seq = TMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let candidate = base.join(format!("{prefix}.{pid}.{seq}"));
            match fs::create_dir(&candidate) {
                Ok(()) => {
                    let _ = fs::set_permissions(&candidate, fs::Permissions::from_mode(0o700));
                    return Ok(Self { path: candidate });
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("Failed to create temp dir: {e}")),
            }
        }
        Err("Failed to allocate unique temp directory".to_string())
    }
}

impl Drop for PrivateTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn current_uid() -> Option<u32> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest.split_whitespace().next()?.parse::<u32>().ok();
        }
    }
    None
}

fn command_exists(bin: &str) -> bool {
    let p = Path::new(bin);
    if p.is_absolute() {
        return is_executable(p);
    }
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| is_executable(&dir.join(bin))))
        .unwrap_or(false)
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

fn run_capture(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.is_empty() && !out.status.success() {
        None
    } else {
        Some(text)
    }
}

fn write_atomic_mode(path: &Path, data: &[u8], mode: u32) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid destination path: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;

    let seq = TMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".tmp.{}.{}.{}", std::process::id(), seq, path.file_name().and_then(|s| s.to_str()).unwrap_or("out")));
    {
        let mut f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(mode)
            .open(&tmp)
            .map_err(|e| format!("open {}: {e}", tmp.display()))?;
        std::io::Write::write_all(&mut f, data)
            .map_err(|e| format!("write {}: {e}", tmp.display()))?;
        let _ = f.sync_all();
    }
    fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("chmod {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename to {}: {e}", path.display())
    })
}

fn resolve_bundled_or_embedded(rel_share_path: &str, embedded: &'static str) -> String {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(repo_guess) = exe
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
        {
            candidates.push(repo_guess.join(rel_share_path));
        }
    }
    if let Some(appdir) = std::env::var_os("APPDIR") {
        candidates.push(PathBuf::from(appdir).join("usr/share/sbx-command").join(rel_share_path));
    }
    candidates.push(PathBuf::from("/usr/share/sbx-command").join(rel_share_path));

    for path in candidates {
        if let Ok(content) = fs::read_to_string(&path) {
            return content;
        }
    }
    embedded.to_string()
}

// ============================================================================
// 1. `sbx-diagnose` / `--diagnose`
// ============================================================================

/// Runs a read-only Linux diagnostic report for Creative Sound Blaster cards.
pub fn run_diagnose(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "sbx-diagnose — Read-only Sound Blaster Linux audio diagnostics\n\
             Usage: sbx-command diagnose (or sbx-diagnose)\n\
             \n\
             Checks PCIe/USB topology, ASMedia/Tundra bridges, kernel cmdline (iommu=pt),\n\
             CA0132/AE-9 firmware blobs, ALSA cards & controls, WirePlumber rules, and dmesg."
        );
        return 0;
    }

    let kernel_rel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| {
            run_capture("uname", &["-r"])
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| "unknown".to_string())
        });

    println!("================================================");
    println!(" Sound Blaster Linux Audio Diagnostics (v0.3)");
    println!("================================================");
    println!("Kernel: {kernel_rel}");

    if let Ok(ver) = fs::read_to_string("/proc/version") {
        if ver.to_ascii_lowercase().contains("microsoft") {
            println!("[!] WARNING: Running inside WSL2. PCIe/USB passthrough is usually inactive;");
            println!("    run this command directly on your bare-metal Linux installation.");
        }
    }

    println!("\n--- 1. PCIe / USB Topology Check ---");
    if let Some(pci) = run_capture("lspci", &["-nn"]) {
        let hits: Vec<&str> = pci
            .lines()
            .filter(|l| {
                let low = l.to_ascii_lowercase();
                ["1102:", "10ec:1220", "10ec:0898", "1b21:1080", "10e3:8111", "creative", "audio"]
                    .iter()
                    .any(|p| low.contains(p))
            })
            .collect();
        if hits.is_empty() {
            println!("[!] No Creative / Realtek Sound Blaster PCI device visible here.");
        } else {
            for h in &hits {
                println!("{h}");
            }
            let joined = hits.join("\n").to_ascii_lowercase();
            if ["1102:0071", "1102:0073", "1102:0072", "1102:0074"]
                .iter()
                .any(|p| joined.contains(p))
            {
                println!("[i] Detected Sound Blaster AE-9 / AE-9 PE (requires verzic/sb-ae9 driver + 432B overlay).");
            }
            if ["10ec:1220", "10ec:0898", "1102:0048"]
                .iter()
                .any(|p| joined.contains(p))
            {
                println!("[i] Detected Realtek HDA Sound Blaster Audigy Fx V2 / Fx (uses snd_hda_codec_realtek).");
            }
            if joined.contains("1b21:1080") {
                println!("[!] Detected ASMedia ASM1083/1085 bridge (1b21:1080).");
                println!("    If boot hangs or shows CORB reset timeout, use the flush_writes patch + 'iommu=pt'.");
            }
            if joined.contains("10e3:8111") {
                println!("[i] Detected Tundra/IDT Tsi381 bridge (10e3:8111).");
                println!("    If playback goes silent after 10-30s, try 'bdl_pos_adj=64 position_fix=1' in /etc/modprobe.d/.");
            }
        }
    } else {
        println!("[!] lspci not found (install pciutils).");
    }

    if let Some(usb) = run_capture("lsusb", &[]) {
        let hits: Vec<&str> = usb
            .lines()
            .filter(|l| {
                let low = l.to_ascii_lowercase();
                ["041e:", "creative", "audigy"].iter().any(|p| low.contains(p))
            })
            .collect();
        for h in &hits {
            println!("{h}");
        }
        if hits.iter().any(|l| l.to_ascii_lowercase().contains("041e:32b7")) {
            println!("[i] Detected Sound Blaster Audigy Fx Pro USB Audio (041e:32b7, Realtek ALC4082).");
        }
    }

    println!("\n--- 2. Kernel Boot Cmdline & IOMMU ---");
    if let Ok(cmdline) = fs::read_to_string("/proc/cmdline") {
        let trimmed = cmdline.trim();
        println!("{trimmed}");
        if !trimmed.contains("iommu=pt") {
            println!("[i] Note: 'iommu=pt' is not set. Recommended on AMD-Vi / Intel VT-d for CA0132 / AE-9 / AE-7.");
        }
    }

    println!("\n--- 3. DSP Firmware & AE-9 Overlay Check ---");
    let fw_cands = [
        "/lib/firmware/ctefx.bin",
        "/lib/firmware/ctefx.bin.zst",
        "/lib/firmware/ctefx-desktop.bin",
        "/lib/firmware/ctefx-desktop.bin.zst",
        "/usr/lib/firmware/ctefx.bin",
        "/usr/lib/firmware/ctefx.bin.zst",
        "/usr/lib/firmware/ctefx-desktop.bin",
        "/usr/lib/firmware/ctefx-desktop.bin.zst",
    ];
    let mut fw_found = false;
    for fw in fw_cands {
        if Path::new(fw).exists() {
            println!("[OK] Found CA0132 firmware: {fw}");
            fw_found = true;
        }
    }
    if !fw_found {
        println!("[!] CA0132 DSP firmware (ctefx.bin / ctefx-desktop.bin) NOT found.");
        println!("    (Required for AE-7 / AE-9 / AE-5 / Z SE; not needed for Audigy Fx V2 / Fx Pro.)");
    }

    if Path::new("/lib/firmware/ae9-dsp-output-overlay.bin").exists()
        || Path::new("/usr/lib/firmware/ae9-dsp-output-overlay.bin").exists()
    {
        println!("[OK] Found AE-9 DSP overlay: ae9-dsp-output-overlay.bin");
    } else {
        println!("[i] AE-9 DSP overlay (ae9-dsp-output-overlay.bin) not present (needed only for Sound Blaster AE-9).");
    }

    println!("\n--- 4. ALSA Cards & Loaded Modules ---");
    if let Ok(mods) = fs::read_to_string("/proc/modules") {
        let mod_hits: Vec<&str> = mods
            .lines()
            .filter(|l| {
                ["snd_hda_intel", "snd_hda_codec_ca0132", "snd_hda_codec_realtek", "snd_usb_audio"]
                    .iter()
                    .any(|p| l.starts_with(p))
            })
            .collect();
        if mod_hits.is_empty() {
            println!("[i] HDA/USB audio modules not currently loaded.");
        } else {
            for m in mod_hits {
                println!("{m}");
            }
        }
    }
    match fs::read_to_string("/proc/asound/cards") {
        Ok(cards) => print!("{cards}"),
        Err(_) => println!("[!] /proc/asound/cards missing (no ALSA hardware initialized)."),
    }

    if let Ok((card_id, _)) = probe_sound_blaster_card(None) {
        let hw_dev = format!("hw:{card_id}");
        let mixer = Mixer::new(&hw_dev, false).ok();
        if let Ok(cstr) = CString::new(hw_dev.as_str()) {
            if let Ok(hctl) = HCtl::open(&cstr, false) {
                if hctl.load().is_ok() {
                    println!("\n--- 5. Key ALSA Mixer Controls (card {card_id}) ---");
                    let keys = [
                        "Master Playback Volume",
                        "Master Playback Switch",
                        "PCM Playback Volume",
                        "Speaker Playback Volume",
                        "Headphone Playback Volume",
                        "HP/Speaker Auto Detect Playback Switch",
                        "Auto-Mute Mode",
                        "Output Select",
                        "AE-9 Output",
                        "Channel Mode",
                        "AE-7: Headphone Gain",
                        "AE-5: Headphone Gain",
                        "Input Source",
                        "Capture Source",
                        "Enable OutFX Playback Switch",
                        "Direct Mode Playback Switch",
                        "FX: Equalizer Playback Switch",
                        "FX: Equalizer Preset Switch",
                        "EQ Preamp Playback Volume",
                    ];
                    for name in keys {
                        print_hctl_elem(&hctl, mixer.as_ref(), ElemIface::Mixer, name);
                    }
                    print_hctl_elem(&hctl, mixer.as_ref(), ElemIface::Card, "AE-5 LED Strip Count");
                }
            }
        }
    }

    println!("\n--- 6. PipeWire / WirePlumber Rules ---");
    let wp_user = xdg_config_root().map(|r| r.join("wireplumber/wireplumber.conf.d/51-ae7.conf"));
    let wp_sys = Path::new("/etc/wireplumber/wireplumber.conf.d/51-ae7.conf");
    let wp_ae9_cap = Path::new("/etc/wireplumber/wireplumber.conf.d/52-ae9-no-capture.conf");
    let wp_user_ae9 =
        xdg_config_root().map(|r| r.join("wireplumber/wireplumber.conf.d/52-ae9-no-capture.conf"));

    if wp_user.as_ref().is_some_and(|p| p.exists()) {
        println!("[OK] WirePlumber rule installed: {}", wp_user.unwrap().display());
    } else if wp_sys.exists() {
        println!("[OK] System WirePlumber rule installed: {}", wp_sys.display());
    } else {
        let user_disp = wp_user
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "~/.config/wireplumber/wireplumber.conf.d/51-ae7.conf".to_string());
        println!("[!] Missing WirePlumber rule ({user_disp} or {}).", wp_sys.display());
        println!("    Without it, PipeWire resets 'Output Select' back to Speakers at login on CA0132 cards.");
    }
    if wp_ae9_cap.exists() || wp_user_ae9.as_ref().is_some_and(|p| p.exists()) {
        println!("[OK] AE-9 Capture protection rule (52-ae9-no-capture.conf) installed.");
    }

    println!("\n--- 7. Recent Kernel Messages (dmesg) ---");
    let dmesg_out = if Command::new("sudo")
        .args(["-n", "dmesg"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        run_capture("sudo", &["-n", "dmesg"])
    } else {
        run_capture("dmesg", &[])
    };

    if let Some(log) = dmesg_out {
        let matches: Vec<&str> = log
            .lines()
            .filter(|l| {
                let low = l.to_ascii_lowercase();
                ["ca0132", "cthda", "1102", "corb", "io_page_fault", "snd_hda"]
                    .iter()
                    .any(|p| low.contains(p))
            })
            .collect();
        let start = matches.len().saturating_sub(30);
        for line in &matches[start..] {
            println!("{line}");
        }
    } else {
        println!("[i] Run with sudo for full dmesg.");
    }

    0
}

fn resolve_enum_item_label(mixer: Option<&Mixer>, name: &str, idx: u32) -> Option<String> {
    let m = mixer?;
    let selem = m.find_selem(&SelemId::new(name, 0)).or_else(|| {
        name.strip_suffix(" Switch")
            .and_then(|s| m.find_selem(&SelemId::new(s, 0)))
    })?;
    selem.get_enum_item_name(idx).ok()
}

fn print_hctl_elem(hctl: &HCtl, mixer: Option<&Mixer>, iface: ElemIface, name: &str) {
    let mut id = ElemId::new(iface);
    let Ok(cname) = CString::new(name) else { return };
    id.set_name(&cname);
    let Some(elem) = hctl.find_elem(&id) else { return };
    let Ok(info) = elem.info() else { return };
    let Ok(val) = elem.read() else { return };
    let count = info.get_count().min(8);
    let mut parts = Vec::new();
    for ch in 0..count {
        let s = match info.get_type() {
            ElemType::Boolean => val
                .get_boolean(ch)
                .map(|b| if b { "on" } else { "off" }.to_string()),
            ElemType::Integer => val.get_integer(ch).map(|v| v.to_string()),
            ElemType::Enumerated => val.get_enumerated(ch).map(|v| {
                resolve_enum_item_label(mixer, name, v)
                    .map(|n| format!("'{n}'"))
                    .unwrap_or_else(|| format!("#{v}"))
            }),
            _ => None,
        };
        if let Some(s) = s {
            parts.push(s);
        }
    }
    if !parts.is_empty() {
        println!("  {:<42} -> {}", name, parts.join(", "));
    }
}

// ============================================================================
// 2. `sbx-fix-sound` / `--fix-sound`
// ============================================================================

/// Immediate runtime ALSA routing, playback unmute/level, and WirePlumber rule fix.
pub fn run_fix_sound(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "sbx-fix-sound — Configure output routing, levels, and WirePlumber persistence\n\
             Usage: sbx-command fix-sound [headphone|speakers]  (or sbx-fix-sound)"
        );
        return 0;
    }

    let target = args.first().map(String::as_str).unwrap_or("headphone");
    let (out_val, auto_mute_val) = match target.to_ascii_lowercase().as_str() {
        "headphone" | "headphones" | "hp" => ("Headphone", "Enabled"),
        "speaker" | "speakers" | "line" | "spk" => ("Speakers", "Disabled"),
        _ => {
            eprintln!("Usage: sbx-fix-sound [headphone|speakers]");
            return 1;
        }
    };

    if !Path::new("/proc/asound/cards").exists() {
        eprintln!("[ERROR] /proc/asound/cards does not exist. Cannot configure hardware ALSA mixer here.");
        return 1;
    }

    let card_id = match probe_sound_blaster_card(None) {
        Ok((id, _)) => id,
        Err(_) => {
            eprintln!("[ERROR] No supported Sound Blaster card found in /proc/asound/cards:");
            if let Ok(cards) = fs::read_to_string("/proc/asound/cards") {
                eprint!("{cards}");
            }
            return 1;
        }
    };

    println!("[i] Configuring Sound Blaster card #{card_id} for output: {out_val}");
    let hw_dev = format!("hw:{card_id}");
    let mixer = Mixer::new(&hw_dev, false).ok();
    if let Ok(cstr) = CString::new(hw_dev.as_str()) {
        if let Ok(hctl) = HCtl::open(&cstr, false) {
            if hctl.load().is_ok() {
                let is_ae9 = has_hctl_elem(&hctl, "AE-9 Output");
                if is_ae9 {
                    let _ = set_hctl_enum_name(&hctl, mixer.as_ref(), "AE-9 Output", out_val);
                } else if has_hctl_elem(&hctl, "Output Select") {
                    let _ = set_hctl_bool(&hctl, "HP/Speaker Auto Detect Playback Switch", false);
                    let _ = set_hctl_enum_name(&hctl, mixer.as_ref(), "Output Select", out_val);
                } else if has_hctl_elem(&hctl, "Auto-Mute Mode") {
                    let _ = set_hctl_enum_name(&hctl, mixer.as_ref(), "Auto-Mute Mode", auto_mute_val);
                }

                for sw in [
                    "Master Playback Switch",
                    "Front Playback Switch",
                    "Surround Playback Switch",
                    "Side Playback Switch",
                    "Center Playback Switch",
                    "LFE Playback Switch",
                    "PCM Playback Switch",
                    "Speaker Playback Switch",
                    "Headphone Playback Switch",
                ] {
                    let _ = set_hctl_bool(&hctl, sw, true);
                }

                // Match verzic/sb-ae9 Hazard 4 guard: never touch Mic Boost / Capture on AE-9.
                if !is_ae9 {
                    let _ = set_hctl_enum_idx(&hctl, "Mic Boost Capture Switch", 2);
                }
            }
        }
    }

    if let Some(ref mixer) = mixer {
        for selem_name in ["Master", "Front", "PCM", "Speaker", "Headphone"] {
            if let Some(selem) = mixer.find_selem(&SelemId::new(selem_name, 0)) {
                if selem.has_playback_volume() {
                    let (min, max) = selem.get_playback_volume_range();
                    if max > min {
                        let target_vol = min + ((max - min) * 90) / 100;
                        for ch in SelemChannelId::all() {
                            if selem.has_playback_channel(*ch) {
                                let _ = selem.set_playback_volume(*ch, target_vol);
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(cfg_root) = xdg_config_root() {
        let wp_dest = cfg_root.join("wireplumber/wireplumber.conf.d/51-ae7.conf");
        let wp_src = resolve_wp_rule_content();
        if let Err(e) = write_atomic_mode(&wp_dest, wp_src.as_bytes(), 0o644) {
            eprintln!("[WARN] Failed to write {}: {e}", wp_dest.display());
        } else if Command::new("systemctl")
            .args(["--user", "is-active", "wireplumber"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            let _ = Command::new("systemctl")
                .args(["--user", "restart", "wireplumber"])
                .status();
        }
    }

    if command_exists("alsactl") {
        let _ = Command::new("sudo")
            .args(["alsactl", "store", &card_id.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    println!("[OK] Sound Blaster card #{card_id} configured for {out_val}. Test with:");
    println!("     speaker-test -D plughw:{card_id},0 -c 2 -t wav");
    0
}

fn resolve_wp_rule_content() -> String {
    if let Some(appdir) = std::env::var_os("APPDIR") {
        let p = PathBuf::from(appdir).join("usr/share/sbx-command/wireplumber/51-ae7.conf");
        if let Ok(s) = fs::read_to_string(p) {
            return s;
        }
    }
    resolve_bundled_or_embedded("wireplumber/51-ae7.conf", EMBEDDED_WP_51_AE7)
}

fn has_hctl_elem(hctl: &HCtl, name: &str) -> bool {
    let Ok(cname) = CString::new(name) else { return false };
    let mut id = ElemId::new(ElemIface::Mixer);
    id.set_name(&cname);
    hctl.find_elem(&id).is_some()
}

fn set_hctl_bool(hctl: &HCtl, name: &str, on: bool) -> Result<(), String> {
    let cname = CString::new(name).map_err(|e| e.to_string())?;
    let mut id = ElemId::new(ElemIface::Mixer);
    id.set_name(&cname);
    let elem = hctl.find_elem(&id).ok_or_else(|| "missing".to_string())?;
    let count = elem.info().map_err(|e| e.to_string())?.get_count().max(1);
    let mut val = ElemValue::new(ElemType::Boolean).map_err(|e| e.to_string())?;
    for ch in 0..count {
        val.set_boolean(ch, on);
    }
    elem.write(&val).map_err(|e| e.to_string())?;
    Ok(())
}

fn set_hctl_enum_idx(hctl: &HCtl, name: &str, idx: u32) -> Result<(), String> {
    let cname = CString::new(name).map_err(|e| e.to_string())?;
    let mut id = ElemId::new(ElemIface::Mixer);
    id.set_name(&cname);
    let elem = hctl.find_elem(&id).ok_or_else(|| "missing".to_string())?;
    let mut val = ElemValue::new(ElemType::Enumerated).map_err(|e| e.to_string())?;
    val.set_enumerated(0, idx);
    elem.write(&val).map_err(|e| e.to_string())?;
    Ok(())
}

fn set_hctl_enum_name(
    hctl: &HCtl,
    mixer: Option<&Mixer>,
    name: &str,
    want: &str,
) -> Result<(), String> {
    let m = mixer.ok_or_else(|| "Mixer unavailable for enum lookup".to_string())?;
    let selem = m
        .find_selem(&SelemId::new(name, 0))
        .ok_or_else(|| format!("Simple mixer element '{name}' not found"))?;
    let items = selem.get_enum_items().map_err(|e| e.to_string())?;
    for i in 0..items {
        if let Ok(item_name) = selem.get_enum_item_name(i) {
            if item_name.eq_ignore_ascii_case(want) {
                return set_hctl_enum_idx(hctl, name, i);
            }
        }
    }
    Err(format!("Enum item '{want}' not found in '{name}'"))
}

// ============================================================================
// 3. `sbx-extract-ae9` / `--extract-ae9`
// ============================================================================

/// Extracts the 432-byte Sound Blaster AE-9 DSP overlay from `CtxHda.sys` or Creative's Windows installer.
pub fn run_extract_ae9(args: &[String]) -> i32 {
    let mut out_path = PathBuf::from("/lib/firmware/ae9-dsp-output-overlay.bin");
    let mut exe_path: Option<PathBuf> = None;
    let mut sys_path: Option<PathBuf> = None;
    let mut win_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--exe" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("[ERROR] Missing value for --exe");
                    return 2;
                };
                exe_path = Some(PathBuf::from(v));
                i += 2;
            }
            "--sys" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("[ERROR] Missing value for --sys");
                    return 2;
                };
                sys_path = Some(PathBuf::from(v));
                i += 2;
            }
            "--windows" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("[ERROR] Missing value for --windows");
                    return 2;
                };
                win_path = Some(PathBuf::from(v));
                i += 2;
            }
            "--out" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("[ERROR] Missing value for --out");
                    return 2;
                };
                out_path = PathBuf::from(v);
                i += 2;
            }
            "-h" | "--help" => {
                println!(
                    "sbx-extract-ae9 — Extract verified 432-byte AE-9 DSP overlay from Creative driver\n\
                     Usage:\n\
                       sbx-command extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe\n\
                       sbx-command extract-ae9 --sys /path/to/CtxHda.sys\n\
                       sbx-command extract-ae9 --windows /mnt/c\n\
                       sbx-command extract-ae9 --exe AECMDMasterInstaller.exe --out /tmp/ae9-dsp-output-overlay.bin"
                );
                return 0;
            }
            other => {
                eprintln!("[ERROR] Unknown option: {other} (try --help)");
                return 2;
            }
        }
    }

    if current_uid() == Some(0) && std::env::var_os("SUDO_USER").is_some() {
        eprintln!("[!] Warning: running full extraction as root via sudo is discouraged.");
        eprintln!(
            "    Run without sudo next time; sudo will be requested only to install {}.",
            out_path.display()
        );
    }

    let work = match PrivateTempDir::new("sbx-extract-ae9") {
        Ok(d) => d,
        Err(e) => {
            eprintln!("[ERROR] {e}");
            return 1;
        }
    };

    let resolved_sys = if let Some(s) = sys_path {
        Some(s)
    } else if let Some(exe) = exe_path {
        if !exe.is_file() {
            eprintln!("[ERROR] Installer not found: {}", exe.display());
            return 1;
        }
        match unpack_ctxhda_from_exe(&exe, &work.path) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    } else if let Some(win) = win_path {
        if !win.is_dir() {
            eprintln!("[ERROR] Windows root directory not found: {}", win.display());
            return 1;
        }
        find_ctxhda_on_windows(&win)
    } else if let Some(newest_exe) = find_newest_installer_in_downloads() {
        eprintln!(">>> Found installer: {}", newest_exe.display());
        match unpack_ctxhda_from_exe(&newest_exe, &work.path) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    } else {
        auto_find_ctxhda_in_mounts()
    };

    let Some(sys_file) = resolved_sys.filter(|p| p.is_file()) else {
        eprintln!("[ERROR] No CtxHda.sys found.");
        eprintln!("        Download Sound Blaster Command from support.creative.com and run:");
        eprintln!("          sbx-extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe");
        return 1;
    };

    let Ok(bytes) = fs::read(&sys_file) else {
        eprintln!("[ERROR] Failed reading {}", sys_file.display());
        return 1;
    };
    eprintln!(">>> Source: {} ({} bytes)", sys_file.display(), bytes.len());

    let slice = match extract_verified_ae9_overlay(&bytes) {
        Ok((offset, overlay, digest)) => {
            eprintln!(
                ">>> Extracted {AE9_OVERLAY_SIZE} bytes at 0x{offset:x} (sha256: {}...{})",
                &digest[..16],
                &digest[digest.len() - 8..]
            );
            overlay
        }
        Err((code, msg)) => {
            eprintln!("{msg}");
            return code;
        }
    };

    let Some(out_dir) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        eprintln!("[ERROR] Invalid --out path: {}", out_path.display());
        return 1;
    };

    let is_root = current_uid() == Some(0);
    if is_root || is_dir_writable(out_dir) {
        if let Err(e) = write_atomic_mode(&out_path, &slice, 0o644) {
            eprintln!("[ERROR] {e}");
            return 1;
        }
    } else if command_exists("sudo") {
        let staged = work.path.join("overlay.bin");
        if let Err(e) = write_atomic_mode(&staged, &slice, 0o644) {
            eprintln!("[ERROR] {e}");
            return 1;
        }
        eprintln!(">>> Installing {} with sudo...", out_path.display());
        if !out_dir.is_dir() {
            let ok = Command::new("sudo")
                .args(["install", "-d", "-m", "0755"])
                .arg(out_dir)
                .status()
                .is_ok_and(|s| s.success());
            if !ok {
                eprintln!("[ERROR] sudo failed creating {}", out_dir.display());
                return 1;
            }
        }
        let ok = Command::new("sudo")
            .args(["install", "-m", "0644"])
            .arg(&staged)
            .arg(&out_path)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            eprintln!("[ERROR] sudo failed installing {}", out_path.display());
            return 1;
        }
    } else {
        eprintln!(
            "[ERROR] Cannot write to {} without root/sudo (or use --out <writable_path>).",
            out_path.display()
        );
        return 1;
    }

    println!("[OK] Wrote AE-9 DSP output overlay: {} (432 bytes)", out_path.display());
    if out_path == Path::new("/lib/firmware/ae9-dsp-output-overlay.bin") {
        println!("[i] For verzic/sb-ae9 systems, also disable AE-9 analog capture in WirePlumber:");
        println!("    sudo cp /usr/share/sbx-command/wireplumber/52-ae9-no-capture.conf /etc/wireplumber/wireplumber.conf.d/ 2>/dev/null || true");
    }
    0
}

fn is_dir_writable(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let probe = dir.join(format!(".sbx-probe-{}", std::process::id()));
    match OpenOptions::new().create_new(true).write(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(probe);
            true
        }
        Err(_) => false,
    }
}

/// Scans `data` for candidate 432-byte AE-9 overlays anchored by magic DWORD `0x00800082`
/// and verifies the exact SHA-256 checksum.
pub fn extract_verified_ae9_overlay(data: &[u8]) -> Result<(usize, [u8; AE9_OVERLAY_SIZE], String), (i32, String)> {
    let mut candidate_starts = Vec::new();
    for (idx, win) in data.windows(4).enumerate() {
        if win == AE9_MARKER_BYTES {
            if let Some(start) = idx.checked_sub(AE9_MARKER_OFFSET) {
                if start + AE9_OVERLAY_SIZE <= data.len() {
                    candidate_starts.push(start);
                }
            }
        }
    }

    if candidate_starts.is_empty() {
        return Err((
            4,
            "[ERROR] AE-9 DSP overlay segment not found in CtxHda.sys.".to_string(),
        ));
    }

    for &start in &candidate_starts {
        let seg = &data[start..start + AE9_OVERLAY_SIZE];
        let digest = sha256_hex(seg);
        if digest == AE9_OVERLAY_SHA256 {
            let mut out = [0u8; AE9_OVERLAY_SIZE];
            out.copy_from_slice(seg);
            return Ok((start, out, digest));
        }
    }

    let hex_list: Vec<String> = candidate_starts.iter().map(|s| format!("0x{s:x}")).collect();
    Err((
        3,
        format!(
            "[ERROR] Found {} candidate(s) ({}), none matched expected SHA-256.",
            candidate_starts.len(),
            hex_list.join(", ")
        ),
    ))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

fn unpack_ctxhda_from_exe(installer: &Path, work_dir: &Path) -> Result<PathBuf, String> {
    if !command_exists("innoextract") {
        let name = installer.file_name().and_then(|s| s.to_str()).unwrap_or("installer.exe");
        return Err(format!(
            "[ERROR] 'innoextract' is required to unpack {name}.\n\
             Install it with your package manager:\n\
               Ubuntu/Debian: sudo apt install innoextract\n\
               Fedora:        sudo dnf install innoextract\n\
               openSUSE:      sudo zypper install innoextract\n\
             Or pass an already-extracted CtxHda.sys via --sys <path>."
        ));
    }

    let name = installer.file_name().and_then(|s| s.to_str()).unwrap_or("installer.exe");
    eprintln!(">>> Unpacking {name} (layer 1: Sound Blaster Command)...");
    let l1 = work_dir.join("l1");
    let st1 = Command::new("innoextract")
        .args(["-q", "-I", "tmp/AE9Driver", "-d"])
        .arg(&l1)
        .arg(installer)
        .stdout(Stdio::null())
        .status()
        .map_err(|e| format!("[ERROR] Failed launching innoextract: {e}"))?;
    if !st1.success() {
        return Err(format!("[ERROR] innoextract failed on {}", installer.display()));
    }

    let inner = find_matching_file(&l1, 0, |p| {
        let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        n.starts_with("aeseriesdriverinstaller") && n.ends_with(".exe")
    })
    .or_else(|| {
        find_matching_file(&l1, 0, |p| {
            p.extension().and_then(|s| s.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        })
    })
    .ok_or_else(|| format!("[ERROR] Inner AESeriesDriverInstaller*.exe not found inside {}", installer.display()))?;

    let inner_name = inner.file_name().and_then(|s| s.to_str()).unwrap_or("driver.exe");
    eprintln!(">>> Unpacking {inner_name} (layer 2: AE-Series driver)...");
    let l2 = work_dir.join("l2");
    let _ = Command::new("innoextract")
        .args(["-q", "-I", "pf/Creative/Sound Blaster AE-Series Driver/AESeriesDriver/Driver/AMD64/CtxHda.sys", "-d"])
        .arg(&l2)
        .arg(&inner)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let mut found = find_matching_file(&l2, 0, is_ctxhda_sys);
    if found.is_none() {
        let _ = Command::new("innoextract")
            .args(["-q", "-I", "CtxHda.sys", "-d"])
            .arg(&l2)
            .arg(&inner)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        found = find_matching_file(&l2, 0, is_ctxhda_sys);
    }

    found.ok_or_else(|| format!("[ERROR] CtxHda.sys not found inside {inner_name}"))
}

fn is_ctxhda_sys(p: &Path) -> bool {
    p.file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("ctxhda.sys"))
}

fn find_matching_file<F>(dir: &Path, min_bytes: u64, pred: F) -> Option<PathBuf>
where
    F: Fn(&Path) -> bool + Copy,
{
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = fs::read_dir(&cur) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() && pred(&p) {
                if min_bytes == 0 || entry.metadata().map(|m| m.len() >= min_bytes).unwrap_or(false) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn find_newest_installer_in_downloads() -> Option<PathBuf> {
    let dl = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Downloads"))?;
    let Ok(entries) = fs::read_dir(dl) else { return None };
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if name.starts_with("AECMDMasterInstaller") && name.ends_with(".exe") {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            if best.as_ref().is_none_or(|(t, _)| mtime > *t) {
                best = Some((mtime, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn find_ctxhda_on_windows(win_root: &Path) -> Option<PathBuf> {
    for rel in [
        "Windows/System32/DriverStore/FileRepository",
        "Windows/System32/drivers",
    ] {
        let root = win_root.join(rel);
        if root.is_dir() {
            if let Some(hit) = find_matching_file(&root, 1_000 * 1024, is_ctxhda_sys) {
                return Some(hit);
            }
        }
    }
    None
}

fn auto_find_ctxhda_in_mounts() -> Option<PathBuf> {
    let mut candidate_roots = Vec::new();
    for base in ["/media", "/run/media"] {
        if let Ok(users) = fs::read_dir(base) {
            for u in users.flatten() {
                if let Ok(vols) = fs::read_dir(u.path()) {
                    for v in vols.flatten() {
                        candidate_roots.push(v.path());
                    }
                }
            }
        }
    }
    if let Ok(mnts) = fs::read_dir("/mnt") {
        for m in mnts.flatten() {
            candidate_roots.push(m.path());
        }
    }
    for root in candidate_roots {
        if root.join("Windows").is_dir() {
            if let Some(sys) = find_ctxhda_on_windows(&root) {
                eprintln!(">>> Found CtxHda.sys on Windows mount {}", root.display());
                return Some(sys);
            }
        }
    }
    None
}

// ============================================================================
// 4. `sbx-install-dkms` / `--install-dkms`
// ============================================================================

/// Builds and installs the extended `snd-hda-codec-ca0132` DKMS kernel module.
pub fn run_install_dkms(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "sbx-install-dkms — Build and install extended ca0132-ae7-sbc DKMS driver\n\
             Usage: sudo sbx-command install-dkms [kernel_version]  (or sudo sbx-install-dkms [kernel_version])"
        );
        return 0;
    }

    let kver = match args.first() {
        Some(v) => v.clone(),
        None => fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| {
                run_capture("uname", &["-r"])
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            }),
    };

    if !is_valid_kernel_version(&kver) {
        eprintln!("[ERROR] Invalid kernel version string: {kver}");
        return 1;
    }

    let mut parts = kver.split(['.', '-', '_']);
    let kmajor: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let kminor: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let ktag = format!("v{kmajor}.{kminor}");
    let src_dest = Path::new("/usr/src/ca0132-ae7-sbc-0.1.0");

    println!("==================================================");
    println!(" Installing ca0132-ae7-sbc DKMS for kernel {kver}");
    println!("==================================================");

    if !Path::new(&format!("/lib/modules/{kver}/build")).is_dir() {
        eprintln!("[ERROR] Kernel headers not found at /lib/modules/{kver}/build");
        eprintln!("        Install headers + DKMS + build tools for your distro:");
        eprintln!("        - Debian/Ubuntu: sudo apt-get install linux-headers-{kver} dkms build-essential curl patch");
        eprintln!("        - Fedora:        sudo dnf install kernel-devel dkms gcc make curl patch");
        eprintln!("        - openSUSE:      sudo zypper install kernel-default-devel dkms gcc make curl patch");
        return 1;
    }

    let tmp = match PrivateTempDir::new("sbx-dkms") {
        Ok(d) => d,
        Err(e) => {
            eprintln!("[ERROR] {e}");
            return 1;
        }
    };
    let stage = &tmp.path;
    let common_dir = stage.join("common");
    let codecs_dir = stage.join("codecs");
    if let Err(e) = fs::create_dir_all(&common_dir).and_then(|()| fs::create_dir_all(&codecs_dir)) {
        eprintln!("[ERROR] Failed staging DKMS directories: {e}");
        return 1;
    }

    let kbuild = resolve_bundled_or_embedded("kernel/dkms/Kbuild", EMBEDDED_DKMS_KBUILD);
    let makefile = resolve_bundled_or_embedded("kernel/dkms/Makefile", EMBEDDED_DKMS_MAKEFILE);
    let dkms_conf = resolve_bundled_or_embedded("kernel/dkms/dkms.conf", EMBEDDED_DKMS_CONF);
    let patch_txt =
        resolve_bundled_or_embedded("kernel/patches/0001-ca0132-ae7-sbc-controls.patch", EMBEDDED_DKMS_PATCH);

    if let Err(e) = write_atomic_mode(&stage.join("Kbuild"), kbuild.as_bytes(), 0o644)
        .and_then(|()| write_atomic_mode(&stage.join("Makefile"), makefile.as_bytes(), 0o644))
        .and_then(|()| write_atomic_mode(&stage.join("dkms.conf"), dkms_conf.as_bytes(), 0o644))
    {
        eprintln!("[ERROR] {e}");
        return 1;
    }

    let local_ksrc = find_local_kernel_source(&kver, kmajor, kminor);
    if let Some(ref src) = local_ksrc {
        println!("[i] Using local distro kernel source: {}", src.display());
    } else {
        println!("[!] Local kernel source not found; fetching {ktag} C/H files over TLS 1.2+ (no PGP/SHA-256 manifest in upstream cgit plain).");
        println!("    For offline/cryptographically verified distro sources, install your distro's kernel-source package first.");
    }

    let fetch_ok = if kmajor > 6 || (kmajor == 6 && kminor >= 17) {
        println!("[i] Using >=6.17 HDA layout (sound/hda/codecs/ca0132.c)");
        fetch_kernel_file(local_ksrc.as_deref(), &ktag, "sound/hda/codecs/ca0132.c", &codecs_dir.join("ca0132.c"))
            .and_then(|()| fetch_kernel_file(local_ksrc.as_deref(), &ktag, "sound/hda/codecs/ca0132_regs.h", &codecs_dir.join("ca0132_regs.h")))
            .and_then(|()| fetch_kernel_file(local_ksrc.as_deref(), &ktag, "sound/hda/codecs/generic.h", &codecs_dir.join("generic.h")))
            .and_then(|()| {
                for hdr in ["hda_local.h", "hda_auto_parser.h", "hda_jack.h"] {
                    fetch_kernel_file(local_ksrc.as_deref(), &ktag, &format!("sound/hda/common/{hdr}"), &common_dir.join(hdr))?;
                }
                Ok(())
            })
    } else {
        println!("[i] Using <=6.16 HDA layout (sound/pci/hda/patch_ca0132.c)");
        fetch_kernel_file(local_ksrc.as_deref(), &ktag, "sound/pci/hda/patch_ca0132.c", &codecs_dir.join("ca0132.c"))
            .and_then(|()| fetch_kernel_file(local_ksrc.as_deref(), &ktag, "sound/pci/hda/ca0132_regs.h", &codecs_dir.join("ca0132_regs.h")))
            .and_then(|()| {
                for hdr in ["hda_local.h", "hda_auto_parser.h", "hda_jack.h", "hda_generic.h"] {
                    fetch_kernel_file(local_ksrc.as_deref(), &ktag, &format!("sound/pci/hda/{hdr}"), &common_dir.join(hdr))?;
                }
                Ok(())
            })
    };

    if let Err(e) = fetch_ok {
        eprintln!("[ERROR] {e}");
        return 1;
    }

    let ca_path = codecs_dir.join("ca0132.c");
    if let Ok(src_c) = fs::read_to_string(&ca_path) {
        let updated = uncomment_enable_tuning_controls(&src_c);
        if let Err(e) = write_atomic_mode(&ca_path, updated.as_bytes(), 0o644) {
            eprintln!("[ERROR] {e}");
            return 1;
        }
    }

    println!("[i] Applying SBX Command ca0132 extension patch (strict --fuzz=0)...");
    let mut patch_cmd = match Command::new("patch")
        .args(["-p4", "--fuzz=0"])
        .current_dir(&codecs_dir)
        .stdin(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[ERROR] Failed launching 'patch': {e}");
            return 1;
        }
    };
    if let Some(mut stdin) = patch_cmd.stdin.take() {
        let _ = std::io::Write::write_all(&mut stdin, patch_txt.as_bytes());
    }
    if !patch_cmd.wait().is_ok_and(|s| s.success()) {
        eprintln!("[ERROR] Clean patch failed on {ktag}; refusing unsafe fuzzing so kernel structures cannot be corrupted.");
        return 1;
    }

    println!("[i] Running test build before registering DKMS...");
    let kver_arg = format!("KVER={kver}");
    if !Command::new("make")
        .arg("-C")
        .arg(stage)
        .arg(&kver_arg)
        .arg("all")
        .status()
        .is_ok_and(|s| s.success())
    {
        eprintln!("[ERROR] DKMS test build failed.");
        return 1;
    }
    let _ = Command::new("make")
        .arg("-C")
        .arg(stage)
        .arg(&kver_arg)
        .arg("clean")
        .status();

    println!("[i] Installing DKMS source tree to {}...", src_dest.display());
    for args in [
        vec!["rm", "-rf", src_dest.to_str().unwrap()],
        vec!["cp", "-r", stage.to_str().unwrap(), src_dest.to_str().unwrap()],
    ] {
        if !run_elevated(&args) {
            eprintln!("[ERROR] Failed staging DKMS tree to {}", src_dest.display());
            return 1;
        }
    }

    let _ = run_elevated_quiet(&["dkms", "remove", "-m", "ca0132-ae7-sbc", "-v", "0.1.0", "--all"]);
    for step in [
        vec!["dkms", "add", "-m", "ca0132-ae7-sbc", "-v", "0.1.0"],
        vec!["dkms", "build", "-m", "ca0132-ae7-sbc", "-v", "0.1.0", "-k", &kver],
        vec!["dkms", "install", "-m", "ca0132-ae7-sbc", "-v", "0.1.0", "-k", &kver, "--force"],
        vec!["depmod", "-a", &kver],
    ] {
        if !run_elevated(&step) {
            eprintln!("[ERROR] Failed executing DKMS step: {:?}", step);
            return 1;
        }
    }

    println!("[OK] Installed ca0132-ae7-sbc/0.1.0 for kernel {kver}.");
    println!("     Reboot (or reload snd_hda_codec_ca0132) to activate new ALSA controls.");
    0
}

fn run_elevated(cmd_and_args: &[&str]) -> bool {
    if current_uid() == Some(0) {
        Command::new(cmd_and_args[0])
            .args(&cmd_and_args[1..])
            .status()
            .is_ok_and(|s| s.success())
    } else {
        Command::new("sudo")
            .args(cmd_and_args)
            .status()
            .is_ok_and(|s| s.success())
    }
}

fn run_elevated_quiet(cmd_and_args: &[&str]) -> bool {
    if current_uid() == Some(0) {
        Command::new(cmd_and_args[0])
            .args(&cmd_and_args[1..])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    } else {
        Command::new("sudo")
            .args(cmd_and_args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
}

/// Validates a Linux kernel release string (`^[0-9]+\.[0-9]+(\.[0-9]+)?([-._a-zA-Z0-9]+)?$`).
pub fn is_valid_kernel_version(kver: &str) -> bool {
    if kver.is_empty() || kver.len() > 128 {
        return false;
    }
    let bytes = kver.as_bytes();
    let mut i = 0;
    let start1 = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start1 || i >= bytes.len() || bytes[i] != b'.' {
        return false;
    }
    i += 1;
    let start2 = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start2 {
        return false;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let start3 = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start3 {
            return false;
        }
    }
    bytes[i..]
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
}

/// Ensures `ENABLE_TUNING_CONTROLS` is active even on <=6.16 upstream HDA codec sources.
pub fn uncomment_enable_tuning_controls(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("/*") {
            let inner = rest.trim_start();
            if inner.starts_with("#define ENABLE_TUNING_CONTROLS") && trimmed.trim_end().ends_with("*/") {
                out.push_str("#define ENABLE_TUNING_CONTROLS\n");
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

fn find_local_kernel_source(kver: &str, kmajor: u32, kminor: u32) -> Option<PathBuf> {
    let mod_src = PathBuf::from(format!("/lib/modules/{kver}/source"));
    if mod_src.join("sound").is_dir() {
        return Some(mod_src);
    }
    let pfx1 = format!("linux-source-{kmajor}.{kminor}");
    let pfx2 = format!("linux-{kmajor}.{kminor}");
    if let Ok(entries) = fs::read_dir("/usr/src") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if (name.starts_with(&pfx1) || name.starts_with(&pfx2)) && entry.path().join("sound").is_dir() {
                return Some(entry.path());
            }
        }
    }
    None
}

fn fetch_kernel_file(local_ksrc: Option<&Path>, ktag: &str, rel: &str, out: &Path) -> Result<(), String> {
    if let Some(root) = local_ksrc {
        let cand = root.join(rel);
        if cand.is_file() {
            fs::copy(&cand, out).map_err(|e| format!("Failed copying {}: {e}", cand.display()))?;
            return Ok(());
        }
    }

    let stable_url = format!(
        "https://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git/plain/{rel}?h={ktag}"
    );
    let torvalds_url = format!(
        "https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/{rel}?h={ktag}"
    );

    let out_str = out.to_string_lossy().into_owned();
    let ok = curl_tls(&stable_url, &out_str) || curl_tls(&torvalds_url, &out_str);
    if !ok {
        return Err(format!("Failed downloading {rel} ({ktag}) from kernel.org"));
    }

    let mut head_buf = Vec::new();
    if let Ok(mut f) = fs::File::open(out) {
        let _ = (&mut f).take(1024).read_to_end(&mut head_buf);
    }
    let head = String::from_utf8_lossy(&head_buf).to_ascii_lowercase();
    if head_buf.is_empty() || head.contains("<!doctype html") || head.contains("<html") {
        return Err(format!("Refusing invalid or HTML response downloaded for {rel}"));
    }
    Ok(())
}

fn curl_tls(url: &str, out: &str) -> bool {
    Command::new("curl")
        .args(["-sf", "--proto", "=https", "--tlsv1.2", "--max-redirs", "2", url, "-o", out])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_version_validation() {
        assert!(is_valid_kernel_version("6.18.0-generic"));
        assert!(is_valid_kernel_version("6.12"));
        assert!(!is_valid_kernel_version("invalid_ver"));
        assert!(!is_valid_kernel_version("6.18;rm -rf /"));
    }

    #[test]
    fn tuning_controls_uncomment() {
        let src = "/* #define ENABLE_TUNING_CONTROLS */\nint x = 0;\n";
        let out = uncomment_enable_tuning_controls(src);
        assert_eq!(out, "#define ENABLE_TUNING_CONTROLS\nint x = 0;\n");
    }

    #[test]
    fn ae9_overlay_rejects_missing_marker_and_bad_sha() {
        assert_eq!(extract_verified_ae9_overlay(&[0u8; 512]).unwrap_err().0, 4);

        let mut buf = vec![0u8; 512];
        buf[336..340].copy_from_slice(&AE9_MARKER_BYTES);
        assert_eq!(extract_verified_ae9_overlay(&buf).unwrap_err().0, 3);
    }
}
