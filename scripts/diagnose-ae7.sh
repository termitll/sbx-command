#!/usr/bin/env bash
set -euo pipefail

echo "=========================================="
echo " Sound Blaster CA0132 Linux Diagnostics"
echo "=========================================="
echo "Kernel: $(uname -r)"
if grep -qi microsoft /proc/version 2>/dev/null; then
  echo "[!] WARNING: Running inside WSL2. PCIe hardware is not exposed to WSL2;"
  echo "    run this script directly on your bare-metal Linux installation."
fi

echo
echo "--- 1. PCIe Topology & Bridge Check ---"
if command -v lspci >/dev/null 2>&1; then
  PCI_OUT="$(lspci -nn | grep -i -E '1102:|1b21:1080|10e3:8111|creative|audio' || true)"
  if [[ -n "$PCI_OUT" ]]; then
    echo "$PCI_OUT"
    if echo "$PCI_OUT" | grep -q "1b21:1080"; then
      echo "[!] Detected ASMedia ASM1083/1085 bridge (1b21:1080)."
      echo "    If Ubuntu hangs on boot or shows CORB reset timeout, use the DKMS flush_writes patch + 'iommu=pt'."
    fi
    if echo "$PCI_OUT" | grep -q "10e3:8111"; then
      echo "[i] Detected Tundra/IDT Tsi381 bridge (10e3:8111)."
      echo "    If playback goes silent after 10-30s, try 'bdl_pos_adj=64 position_fix=1' in /etc/modprobe.d/."
    fi
  else
    echo "[!] No Creative (1102:*) PCI device visible here."
  fi
else
  echo "[!] lspci not found (install pciutils)."
fi

echo
echo "--- 2. Kernel Boot Cmdline & IOMMU ---"
if [[ -r /proc/cmdline ]]; then
  cat /proc/cmdline
  if ! grep -q "iommu=pt" /proc/cmdline; then
    echo "[i] Note: 'iommu=pt' is not set. On AMD-Vi / Intel VT-d systems, adding 'iommu=pt' prevents IO_PAGE_FAULT dropouts."
  fi
fi

echo
echo "--- 3. CA0132 DSP Firmware Check ---"
FW_FOUND=0
for fw in /lib/firmware/ctefx.bin /lib/firmware/ctefx.bin.zst /lib/firmware/ctefx-desktop.bin /lib/firmware/ctefx-desktop.bin.zst /usr/lib/firmware/ctefx.bin /usr/lib/firmware/ctefx.bin.zst /usr/lib/firmware/ctefx-desktop.bin /usr/lib/firmware/ctefx-desktop.bin.zst; do
  if [[ -e "$fw" ]]; then
    echo "[OK] Found firmware: $fw"
    FW_FOUND=1
  fi
done
if [[ "$FW_FOUND" -eq 0 ]]; then
  echo "[!] CA0132 DSP firmware (ctefx.bin / ctefx-desktop.bin) NOT found!"
  echo "    Install 'linux-firmware' or 'alsa-firmware-loaders'."
fi

echo
echo "--- 4. ALSA Cards & Loaded Modules ---"
lsmod | grep -E "snd_hda_intel|snd_hda_codec_ca0132" || echo "[i] HDA modules not currently loaded."
if [[ -r /proc/asound/cards ]]; then
  cat /proc/asound/cards
else
  echo "[!] /proc/asound/cards missing (no ALSA hardware initialized)."
fi

if command -v amixer >/dev/null 2>&1 && [[ -r /proc/asound/cards ]]; then
  CARD_ID="$(awk '/Creative|CA0132|AE-7|AE-5|Blaster Z/{print $1; exit}' /proc/asound/cards || true)"
  if [[ -n "$CARD_ID" ]]; then
    echo
    echo "--- 5. Key CA0132 ALSA Controls (card $CARD_ID) ---"
    for ctl in "Master Playback Volume" "Master Playback Switch" "HP/Speaker Auto Detect Playback Switch" "Output Select" "AE-7: Headphone Gain" "AE-5: Headphone Gain" "Input Source" "Enable OutFX Playback Switch" "Direct Mode Playback Switch" "FX: Equalizer Preamp Playback Volume"; do
      val="$(amixer -c "$CARD_ID" cget "name='$ctl'" 2>/dev/null | grep -E ": values=|Item #" || echo "NOT EXPOSED")"
      printf "  %-42s -> %s\n" "$ctl" "$val"
    done
    led_cnt="$(amixer -c "$CARD_ID" cget "iface=CARD,name='AE-5 LED Strip Count'" 2>/dev/null | grep -E ": values=" || true)"
    if [[ -n "$led_cnt" ]]; then
      printf "  %-42s -> %s\n" "AE-5 LED Strip Count" "$led_cnt"
    fi
  fi
fi

echo
echo "--- 6. PipeWire / WirePlumber AE-7 Rule ---"
WP_RULE="$HOME/.config/wireplumber/wireplumber.conf.d/51-ae7.conf"
WP_SYS="/etc/wireplumber/wireplumber.conf.d/51-ae7.conf"
WP_KDE="/etc/wireplumber/wireplumber.conf.d/52-ae7-kde.conf"
if [[ -f "$WP_RULE" ]]; then
  echo "[OK] WirePlumber rule installed: $WP_RULE"
elif [[ -f "$WP_SYS" ]]; then
  echo "[OK] System WirePlumber rule installed: $WP_SYS"
elif [[ -f "$WP_KDE" ]]; then
  echo "[OK] System WirePlumber rule installed: $WP_KDE"
else
  echo "[!] Missing WirePlumber rule ($WP_RULE or $WP_SYS)."
  echo "    Without it, PipeWire resets 'Output Select' back to Speakers at login."
fi

echo
echo "--- 7. Recent Kernel Messages (dmesg) ---"
if sudo -n dmesg >/dev/null 2>&1; then
  sudo dmesg | grep -i -E "ca0132|cthda|1102|corb|io_page_fault|snd_hda" | tail -n 30 || true
else
  dmesg 2>/dev/null | grep -i -E "ca0132|cthda|1102|corb|io_page_fault|snd_hda" | tail -n 30 || echo "[i] Run with sudo for full dmesg."
fi
