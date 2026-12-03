#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
# ==============================================================================
# diagnose-ae7.sh
# Read-only Linux diagnostic report for Creative Sound Blaster cards (CA0132, Realtek HDA, USB):
# checks PCIe/USB topology, ASMedia/Tundra bridges, CA0132/AE-9 firmware, WirePlumber rules, and ALSA controls.
#
# Usage:
#   sbx-diagnose             # Run as normal user (uses non-interactive sudo dmesg if available)
#   sudo sbx-diagnose        # Include full privileged kernel ring buffer lines
#
# Dependencies: lspci, lsusb (optional), lsmod, amixer, systemctl (optional), dmesg
# Side effects: None (purely read-only inspection).
# ==============================================================================
set -euo pipefail

echo "================================================"
echo " Sound Blaster Linux Audio Diagnostics (v0.3)"
echo "================================================"
echo "Kernel: $(uname -r)"
if grep -qi microsoft /proc/version 2>/dev/null; then
  echo "[!] WARNING: Running inside WSL2. PCIe/USB passthrough is usually inactive;"
  echo "    run this script directly on your bare-metal Linux installation."
fi

echo
echo "--- 1. PCIe / USB Topology Check ---"
if command -v lspci >/dev/null 2>&1; then
  PCI_OUT="$(lspci -nn | grep -i -E '1102:|10ec:1220|10ec:0898|1b21:1080|10e3:8111|creative|audio' || true)"
  if [[ -n "$PCI_OUT" ]]; then
    echo "$PCI_OUT"
    if echo "$PCI_OUT" | grep -qiE "1102:0071|1102:0073|1102:0072|1102:0074"; then
      echo "[i] Detected Sound Blaster AE-9 / AE-9 PE (requires verzic/sb-ae9 driver + 432B overlay)."
    fi
    if echo "$PCI_OUT" | grep -qiE "10ec:1220|10ec:0898|1102:0048"; then
      echo "[i] Detected Realtek HDA Sound Blaster Audigy Fx V2 / Fx (uses snd_hda_codec_realtek)."
    fi
    if echo "$PCI_OUT" | grep -q "1b21:1080"; then
      echo "[!] Detected ASMedia ASM1083/1085 bridge (1b21:1080)."
      echo "    If boot hangs or shows CORB reset timeout, use the flush_writes patch + 'iommu=pt'."
    fi
    if echo "$PCI_OUT" | grep -q "10e3:8111"; then
      echo "[i] Detected Tundra/IDT Tsi381 bridge (10e3:8111)."
      echo "    If playback goes silent after 10-30s, try 'bdl_pos_adj=64 position_fix=1' in /etc/modprobe.d/."
    fi
  else
    echo "[!] No Creative / Realtek Sound Blaster PCI device visible here."
  fi
else
  echo "[!] lspci not found (install pciutils)."
fi

if command -v lsusb >/dev/null 2>&1; then
  USB_OUT="$(lsusb | grep -i -E '041e:|creative|audigy' || true)"
  if [[ -n "$USB_OUT" ]]; then
    echo "$USB_OUT"
    if echo "$USB_OUT" | grep -qi "041e:32b7"; then
      echo "[i] Detected Sound Blaster Audigy Fx Pro USB Audio (041e:32b7, Realtek ALC4082)."
    fi
  fi
fi

echo
echo "--- 2. Kernel Boot Cmdline & IOMMU ---"
if [[ -r /proc/cmdline ]]; then
  cat /proc/cmdline
  if ! grep -q "iommu=pt" /proc/cmdline; then
    echo "[i] Note: 'iommu=pt' is not set. Recommended on AMD-Vi / Intel VT-d for CA0132 / AE-9 / AE-7."
  fi
fi

echo
echo "--- 3. DSP Firmware & AE-9 Overlay Check ---"
FW_FOUND=0
for fw in /lib/firmware/ctefx.bin /lib/firmware/ctefx.bin.zst /lib/firmware/ctefx-desktop.bin /lib/firmware/ctefx-desktop.bin.zst /usr/lib/firmware/ctefx.bin /usr/lib/firmware/ctefx.bin.zst /usr/lib/firmware/ctefx-desktop.bin /usr/lib/firmware/ctefx-desktop.bin.zst; do
  if [[ -e "$fw" ]]; then
    echo "[OK] Found CA0132 firmware: $fw"
    FW_FOUND=1
  fi
done
if [[ "$FW_FOUND" -eq 0 ]]; then
  echo "[!] CA0132 DSP firmware (ctefx.bin / ctefx-desktop.bin) NOT found."
  echo "    (Required for AE-7 / AE-9 / AE-5 / Z SE; not needed for Audigy Fx V2 / Fx Pro.)"
fi

if [[ -f /lib/firmware/ae9-dsp-output-overlay.bin || -f /usr/lib/firmware/ae9-dsp-output-overlay.bin ]]; then
  echo "[OK] Found AE-9 DSP overlay: ae9-dsp-output-overlay.bin"
else
  echo "[i] AE-9 DSP overlay (ae9-dsp-output-overlay.bin) not present (needed only for Sound Blaster AE-9)."
fi

echo
echo "--- 4. ALSA Cards & Loaded Modules ---"
lsmod | grep -E "snd_hda_intel|snd_hda_codec_ca0132|snd_hda_codec_realtek|snd_usb_audio" || echo "[i] HDA/USB audio modules not currently loaded."
if [[ -r /proc/asound/cards ]]; then
  cat /proc/asound/cards
else
  echo "[!] /proc/asound/cards missing (no ALSA hardware initialized)."
fi

if command -v amixer >/dev/null 2>&1 && [[ -r /proc/asound/cards ]]; then
  CARD_ID="$(awk '/Creative|CA0132|AE-9|AE-7|AE-5|Blaster Z|Audigy Fx|SB1970|SB1870/{print $1; exit}' /proc/asound/cards || true)"
  if [[ -n "$CARD_ID" ]]; then
    echo
    echo "--- 5. Key ALSA Mixer Controls (card $CARD_ID) ---"
    for ctl in "Master Playback Volume" "Master Playback Switch" "PCM Playback Volume" "Speaker Playback Volume" "Headphone Playback Volume" "HP/Speaker Auto Detect Playback Switch" "Auto-Mute Mode" "Output Select" "AE-9 Output" "Channel Mode" "AE-7: Headphone Gain" "AE-5: Headphone Gain" "Input Source" "Capture Source" "Enable OutFX Playback Switch" "Direct Mode Playback Switch" "FX: Equalizer Playback Switch" "FX: Equalizer Preset Switch" "EQ Preamp Playback Volume"; do
      val="$(amixer -c "$CARD_ID" cget "name='$ctl'" 2>/dev/null | grep -E ": values=|Item #" || true)"
      if [[ -n "$val" ]]; then
        printf "  %-42s -> %s\n" "$ctl" "$val"
      fi
    done
    led_cnt="$(amixer -c "$CARD_ID" cget "iface=CARD,name='AE-5 LED Strip Count'" 2>/dev/null | grep -E ": values=" || true)"
    if [[ -n "$led_cnt" ]]; then
      printf "  %-42s -> %s\n" "AE-5 LED Strip Count" "$led_cnt"
    fi
  fi
fi

echo
echo "--- 6. PipeWire / WirePlumber Rules ---"
WP_RULE="$HOME/.config/wireplumber/wireplumber.conf.d/51-ae7.conf"
WP_SYS="/etc/wireplumber/wireplumber.conf.d/51-ae7.conf"
WP_KDE="/etc/wireplumber/wireplumber.conf.d/52-ae7-kde.conf"
WP_AE9_CAP="/etc/wireplumber/wireplumber.conf.d/52-ae9-no-capture.conf"
if [[ -f "$WP_RULE" ]]; then
  echo "[OK] WirePlumber rule installed: $WP_RULE"
elif [[ -f "$WP_SYS" ]]; then
  echo "[OK] System WirePlumber rule installed: $WP_SYS"
elif [[ -f "$WP_KDE" ]]; then
  echo "[OK] System WirePlumber rule installed: $WP_KDE"
else
  echo "[!] Missing WirePlumber rule ($WP_RULE or $WP_SYS)."
  echo "    Without it, PipeWire resets 'Output Select' back to Speakers at login on CA0132 cards."
fi
if [[ -f "$WP_AE9_CAP" || -f "$HOME/.config/wireplumber/wireplumber.conf.d/52-ae9-no-capture.conf" ]]; then
  echo "[OK] AE-9 Capture protection rule (52-ae9-no-capture.conf) installed."
fi

echo
echo "--- 7. Recent Kernel Messages (dmesg) ---"
if sudo -n dmesg >/dev/null 2>&1; then
  sudo dmesg | grep -i -E "ca0132|cthda|1102|corb|io_page_fault|snd_hda" | tail -n 30 || true
else
  dmesg 2>/dev/null | grep -i -E "ca0132|cthda|1102|corb|io_page_fault|snd_hda" | tail -n 30 || echo "[i] Run with sudo for full dmesg."
fi
