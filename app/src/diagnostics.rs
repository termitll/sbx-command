// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Read-only system health diagnostics for Sound Blaster hardware and Linux audio stack.
//!
//! Inspects `/proc/version`, DSP firmware blobs (`ctefx*.bin`), AE-9 DSP overlay,
//! WirePlumber soft-mixer rules, `iommu=pt` kernel cmdline flag, and extended DKMS
//! CA0132 mixer controls.

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::i18n;
use crate::model::{Ae7State, CardModel, DriverFamily, master_percent};
use crate::settings::Lang;

/// Severity outcome of a single diagnostic check item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CheckStatus {
    /// Check passed with optimal configuration.
    Ok,
    /// Suboptimal or missing optional configuration (sound may be quiet or unstable).
    Warning,
    /// Critical missing requirement (for example, missing `ctefx` DSP firmware).
    Error,
    /// Informational status notice (such as demo mode or stock kernel notification).
    Info,
}

/// Localized single-row diagnostic entry presented in the Mixer/Diagnostics view and logs.
#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticItem {
    /// Severity level badge (`Ok`, `Warning`, `Error`, or `Info`).
    pub status: CheckStatus,
    /// Short localized check title.
    pub title: String,
    /// Detailed finding or actionable remediation hint.
    pub detail: String,
}

/// Runs read-only Linux environment, driver, firmware, and mixer health checks for the active card.
pub fn collect_diagnostics(state: &Ae7State, lang: Lang) -> Vec<DiagnosticItem> {
    let t = i18n::text(lang);
    let mut items = Vec::new();

    // Flag WSL2 early since PCIe Sound Blaster hardware cannot be passed through there.
    if let Ok(ver) = fs::read_to_string("/proc/version") {
        if ver.to_ascii_lowercase().contains("microsoft") {
            items.push(DiagnosticItem {
                status: CheckStatus::Warning,
                title: t.diag_wsl_title.to_string(),
                detail: t.diag_wsl_detail.to_string(),
            });
        }
    }

    if state.is_demo {
        items.push(DiagnosticItem {
            status: CheckStatus::Info,
            title: t.diag_hw_title.to_string(),
            detail: format!("{} ({})", t.diag_hw_demo, state.model_title),
        });
    } else {
        items.push(DiagnosticItem {
            status: CheckStatus::Ok,
            title: t.diag_hw_title.to_string(),
            detail: format!(
                "{} {} — {} (hw:{})",
                t.diag_hw_live,
                state.model_title,
                state.backend_label,
                state.card_index.unwrap_or(0)
            ),
        });

        // Creative desktop HDA cards scale Master steeply; <= 60% often sounds near-silent.
        let pct = master_percent(state.master_vol, state.master_vol_max);
        if !state.master_unmuted || pct <= 60 {
            let status_word = if state.master_unmuted {
                t.diag_master_unmuted
            } else {
                t.diag_master_muted
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Warning,
                title: t.diag_master_warn_title.to_string(),
                detail: format!("Master {status_word} ({pct}%). {}", t.diag_master_warn_hint),
            });
        } else {
            items.push(DiagnosticItem {
                status: CheckStatus::Ok,
                title: t.diag_master_ok_title.to_string(),
                detail: format!(
                    "{} {pct}% ({}/{}).",
                    t.diag_master_ok_prefix, state.master_vol, state.master_vol_max
                ),
            });
        }
    }

    if state.driver_family == DriverFamily::Ca0132 {
        let fw_paths = [
            "/lib/firmware/ctefx.bin",
            "/lib/firmware/ctefx.bin.zst",
            "/lib/firmware/ctefx-desktop.bin",
            "/lib/firmware/ctefx-desktop.bin.zst",
            "/usr/lib/firmware/ctefx.bin",
            "/usr/lib/firmware/ctefx.bin.zst",
            "/usr/lib/firmware/ctefx-desktop.bin",
            "/usr/lib/firmware/ctefx-desktop.bin.zst",
        ];
        let found_fw: Vec<&str> = fw_paths
            .iter()
            .copied()
            .filter(|p| Path::new(p).exists())
            .collect();
        if found_fw.is_empty() {
            items.push(DiagnosticItem {
                status: CheckStatus::Error,
                title: t.diag_fw_title.to_string(),
                detail: t.diag_fw_missing.to_string(),
            });
        } else {
            let fw_note = match state.card_model {
                CardModel::Ae5 | CardModel::Sbz | CardModel::Ae9 => t.diag_fw_desktop_note,
                _ => "",
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Ok,
                title: t.diag_fw_title.to_string(),
                detail: format!("{} {}{fw_note}", t.diag_fw_found, found_fw.join(", ")),
            });
        }
    } else {
        items.push(DiagnosticItem {
            status: CheckStatus::Ok,
            title: t.diag_arch_title.to_string(),
            detail: match state.driver_family {
                DriverFamily::RealtekHda => t.diag_arch_realtek.to_string(),
                _ => t.diag_arch_usb.to_string(),
            },
        });
    }

    // AE-9 requires the user-extracted 432-byte DSP overlay and locks analog Capture (Hazard 4).
    if state.card_model == CardModel::Ae9 {
        let overlay = [
            "/lib/firmware/ae9-dsp-output-overlay.bin",
            "/usr/lib/firmware/ae9-dsp-output-overlay.bin",
        ]
        .iter()
        .copied()
        .find(|p| Path::new(p).exists());
        items.push(DiagnosticItem {
            status: if overlay.is_some() {
                CheckStatus::Ok
            } else {
                CheckStatus::Warning
            },
            title: t.diag_ae9_overlay_title.to_string(),
            detail: match overlay {
                Some(path) => format!("{} {path}", t.diag_ae9_overlay_ok),
                None => t.diag_ae9_overlay_missing.to_string(),
            },
        });
        items.push(DiagnosticItem {
            status: CheckStatus::Warning,
            title: t.diag_ae9_cap_title.to_string(),
            detail: t.diag_ae9_cap_detail.to_string(),
        });
    }

    if state.driver_family == DriverFamily::Ca0132 {
        // Without a WirePlumber soft-mixer/profile override, desktop mixers periodically reset Output Select / routing.
        let wp_user = home_wireplumber_rule();
        let wp_sys = Path::new("/etc/wireplumber/wireplumber.conf.d/51-ae7.conf");
        let wp_kde = Path::new("/etc/wireplumber/wireplumber.conf.d/52-ae7-kde.conf");
        let wp_ae9 = Path::new("/etc/wireplumber/wireplumber.conf.d/51-ae9-soft-mixer.conf");
        let wp_user_exists = wp_user.as_ref().is_some_and(|p| p.exists());
        if wp_user_exists || wp_sys.exists() || wp_kde.exists() || wp_ae9.exists() {
            let active_path = if wp_user_exists {
                wp_user
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            } else if wp_ae9.exists() {
                wp_ae9.display().to_string()
            } else if wp_sys.exists() {
                wp_sys.display().to_string()
            } else {
                wp_kde.display().to_string()
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Ok,
                title: t.diag_wp_title.to_string(),
                detail: format!("{} {active_path}", t.diag_wp_present),
            });
        } else {
            let wp_user_disp = wp_user
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "~/.config/wireplumber/wireplumber.conf.d/51-ae7.conf".to_string());
            items.push(DiagnosticItem {
                status: CheckStatus::Warning,
                title: t.diag_wp_title.to_string(),
                detail: format!(
                    "{} / {} — {}",
                    wp_user_disp,
                    wp_sys.display(),
                    t.diag_wp_missing_tpl
                ),
            });
        }

        if let Ok(cmdline) = fs::read_to_string("/proc/cmdline") {
            if cmdline.contains("iommu=pt") {
                items.push(DiagnosticItem {
                    status: CheckStatus::Ok,
                    title: t.diag_iommu_title.to_string(),
                    detail: t.diag_iommu_ok.to_string(),
                });
            } else {
                items.push(DiagnosticItem {
                    status: if state.card_model == CardModel::Ae9 {
                        CheckStatus::Warning
                    } else {
                        CheckStatus::Info
                    },
                    title: t.diag_iommu_title.to_string(),
                    detail: t.diag_iommu_info.to_string(),
                });
            }
        }

        let ext_ok = state.caps.has_eq_preamp
            && state.caps.has_eq_bands
            && state.caps.has_direct_mode
            && state.caps.has_nr_level
            && state.caps.has_sub_gain;
        items.push(DiagnosticItem {
            status: if ext_ok {
                CheckStatus::Ok
            } else {
                CheckStatus::Info
            },
            title: t.diag_ext_title.to_string(),
            detail: if ext_ok {
                t.diag_ext_ok.to_string()
            } else {
                t.diag_ext_stock.to_string()
            },
        });
    }

    items
}

/// Resolves the per-user WirePlumber override config path (`$XDG_CONFIG_HOME/wireplumber/...`).
fn home_wireplumber_rule() -> Option<std::path::PathBuf> {
    crate::profiles::xdg_config_root()
        .map(|base| base.join("wireplumber/wireplumber.conf.d/51-ae7.conf"))
}
