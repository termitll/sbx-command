use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::i18n;
use crate::model::{Ae7State, CardModel, DriverFamily, master_percent};
use crate::settings::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CheckStatus {
    Ok,
    Warning,
    Error,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticItem {
    pub status: CheckStatus,
    pub title: String,
    pub detail: String,
}

pub fn collect_diagnostics(state: &Ae7State, lang: Lang) -> Vec<DiagnosticItem> {
    let t = i18n::text(lang);
    let mut items = Vec::new();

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

        let pct = master_percent(state.master_vol, state.master_vol_max);
        if !state.master_unmuted || pct <= 60 {
            let detail = match lang {
                Lang::Ru => format!(
                    "Master {} на уровне {}%. CA0132 масштабирует ЦАП+DSP: при <=60% звук почти отсутствует. Поднимите >= 80%.",
                    if state.master_unmuted { "включён" } else { "ЗАГЛУШЕН" },
                    pct
                ),
                Lang::En => format!(
                    "Master is {} at {}%. CA0132 scales DAC+DSP simultaneously: <=60% is near silent. Raise Master >= 80%.",
                    if state.master_unmuted { "unmuted" } else { "MUTED" },
                    pct
                ),
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Warning,
                title: t.diag_master_warn_title.to_string(),
                detail,
            });
        } else {
            let detail = match lang {
                Lang::Ru => format!(
                    "Master активен: {}% ({}/{}).",
                    pct, state.master_vol, state.master_vol_max
                ),
                Lang::En => format!(
                    "Master unmuted at {}% ({}/{}).",
                    pct, state.master_vol, state.master_vol_max
                ),
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Ok,
                title: t.diag_master_ok_title.to_string(),
                detail,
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
            let prefix = match lang {
                Lang::Ru => "Найдено:",
                Lang::En => "Found:",
            };
            let fw_note = match (state.card_model, lang) {
                (CardModel::Ae5 | CardModel::Sbz | CardModel::Ae9, Lang::Ru) => {
                    " (используется ctefx-desktop.bin или ctefx.bin)"
                }
                (CardModel::Ae5 | CardModel::Sbz | CardModel::Ae9, Lang::En) => {
                    " (uses ctefx-desktop.bin with ctefx.bin fallback)"
                }
                _ => "",
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Ok,
                title: t.diag_fw_title.to_string(),
                detail: format!("{prefix} {}{fw_note}", found_fw.join(", ")),
            });
        }
    } else {
        items.push(DiagnosticItem {
            status: CheckStatus::Ok,
            title: match lang {
                Lang::Ru => "Архитектура драйвера".into(),
                Lang::En => "Kernel Audio Architecture".into(),
            },
            detail: match (state.driver_family, lang) {
                (DriverFamily::RealtekHda, Lang::Ru) => {
                    "Realtek HDA (snd_hda_codec_realtek) — прошивка ctefx.bin не требуется; эффекты SBX доступны программно через EasyEffects.".into()
                }
                (DriverFamily::RealtekHda, Lang::En) => {
                    "Realtek HDA (snd_hda_codec_realtek) — no CA0132 ctefx.bin required; use EasyEffects if you want software SBX/EQ under PipeWire.".into()
                }
                (_, Lang::Ru) => {
                    "USB Audio Class (snd_usb_audio / Realtek ALC4082) — прошивка CA0132 не требуется; поддерживается 32-bit/384 kHz и 7.1 ALSA.".into()
                }
                (_, Lang::En) => {
                    "USB Audio Class (snd_usb_audio / Realtek ALC4082) — no CA0132 firmware required; supports up to 32-bit/384 kHz and 7.1 ALSA.".into()
                }
            },
        });
    }

    if state.card_model == CardModel::Ae9 {
        let overlay = [
            "/lib/firmware/ae9-dsp-output-overlay.bin",
            "/usr/lib/firmware/ae9-dsp-output-overlay.bin",
        ]
        .iter()
        .copied()
        .find(|p| Path::new(p).exists());
        items.push(DiagnosticItem {
            status: if overlay.is_some() { CheckStatus::Ok } else { CheckStatus::Warning },
            title: match lang {
                Lang::Ru => "AE-9 DSP Output Overlay (sb-ae9)".into(),
                Lang::En => "AE-9 DSP Output Overlay (sb-ae9)".into(),
            },
            detail: match (overlay, lang) {
                (Some(path), Lang::Ru) => format!("Найден патч маршрута DSP: {path}"),
                (Some(path), Lang::En) => format!("DSP output-connect overlay present at {path}"),
                (None, Lang::Ru) => "Отсутствует /lib/firmware/ae9-dsp-output-overlay.bin. Извлеките 432-байтный сегмент из AECMDMasterInstaller_*.exe скриптом scripts/extract-ae9-overlay.sh (требуется для звука в драйвере verzic/sb-ae9).".into(),
                (None, Lang::En) => "Missing /lib/firmware/ae9-dsp-output-overlay.bin. Extract the 432-byte patch from AECMDMasterInstaller_*.exe via scripts/extract-ae9-overlay.sh (required by verzic/sb-ae9 for audio output).".into(),
            },
        });
        items.push(DiagnosticItem {
            status: CheckStatus::Warning,
            title: match lang {
                Lang::Ru => "Безопасность входа AE-9 (Capture)".into(),
                Lang::En => "AE-9 Capture Safety Guard".into(),
            },
            detail: match lang {
                Lang::Ru => "В драйвере verzic/sb-ae9 аналоговая запись отключена (52-ae9-no-capture.conf), т.к. открытие Capture на AE-9 вызывает аппаратное зависание.".into(),
                Lang::En => "Analog capture is disabled on verzic/sb-ae9 (52-ae9-no-capture.conf): opening capture on AE-9 can hard-lock the machine. Use a USB microphone.".into(),
            },
        });
    }

    if state.driver_family == DriverFamily::Ca0132 {
        let wp_user = home_wireplumber_rule();
        let wp_sys = Path::new("/etc/wireplumber/wireplumber.conf.d/51-ae7.conf");
        let wp_kde = Path::new("/etc/wireplumber/wireplumber.conf.d/52-ae7-kde.conf");
        let wp_ae9 = Path::new("/etc/wireplumber/wireplumber.conf.d/51-ae9-soft-mixer.conf");
        if wp_user.exists() || wp_sys.exists() || wp_kde.exists() || wp_ae9.exists() {
            let active_path = if wp_user.exists() {
                wp_user.display().to_string()
            } else if wp_ae9.exists() {
                wp_ae9.display().to_string()
            } else if wp_sys.exists() {
                wp_sys.display().to_string()
            } else {
                wp_kde.display().to_string()
            };
            let prefix = match lang {
                Lang::Ru => "Активно:",
                Lang::En => "Present at",
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Ok,
                title: t.diag_wp_title.to_string(),
                detail: format!("{prefix} {active_path}"),
            });
        } else {
            let detail = match lang {
                Lang::Ru => format!(
                    "Не найдено {} (и {}). Без api.alsa.disable-mixer-path=true PipeWire может сбрасывать Output Select на Speakers при входе.",
                    wp_user.display(),
                    wp_sys.display()
                ),
                Lang::En => format!(
                    "Missing {} (and {}). Without api.alsa.disable-mixer-path=true, PipeWire may reset Output Select back to Speakers at login.",
                    wp_user.display(),
                    wp_sys.display()
                ),
            };
            items.push(DiagnosticItem {
                status: CheckStatus::Warning,
                title: t.diag_wp_title.to_string(),
                detail,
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
            && state.caps.has_direct_mode
            && state.caps.has_nr_level
            && state.caps.has_sub_gain;
        items.push(DiagnosticItem {
            status: if ext_ok { CheckStatus::Ok } else { CheckStatus::Info },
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

fn home_wireplumber_rule() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| std::path::PathBuf::from(".config"));
    base.join("wireplumber/wireplumber.conf.d/51-ae7.conf")
}
