#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# fix-sound-now.sh
# Immediate runtime sound fix for supported Sound Blaster cards on Linux:
#   - Sound Blaster AE-7 / AE-5 / AE-5 Plus / Z / Z SE (CA0132 'Output Select')
#   - Sound Blaster AE-9 / AE-9 PE (verzic/sb-ae9 'AE-9 Output', capture disabled for safety)
#   - Sound Blaster Audigy Fx V2 / Fx (Realtek HDA ALC1220 / ALC898 'Auto-Mute Mode')
#   - Sound Blaster Audigy Fx Pro (USB Audio ALC4082)
#
# Usage:
#   sbx-fix-sound headphone   # Route audio to Headphones (also accepts: headphones, hp)
#   sbx-fix-sound speakers    # Route audio to Speakers / Line-Out (also: speaker, line, spk)
#
# Side effects:
#   - Updates ALSA mixer output routing and playback levels on the detected card
#   - Copies WirePlumber rule `51-ae7.conf` into ~/.config/wireplumber/wireplumber.conf.d/
#   - Restarts user `wireplumber` service if active, and persists state via `sudo alsactl store`
# ==============================================================================

TARGET="${1:-headphone}"
SELF_PATH="$(readlink -f "${BASH_SOURCE[0]}")"
SCRIPT_DIR="$(cd "$(dirname "$SELF_PATH")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
WP_CONF="$REPO_DIR/configs/wireplumber/51-ae7.conf"
if [[ ! -f "$WP_CONF" && -f "/usr/share/sbx-command/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="/usr/share/sbx-command/wireplumber/51-ae7.conf"
elif [[ ! -f "$WP_CONF" && -f "/usr/share/sbx-command-kde/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="/usr/share/sbx-command-kde/wireplumber/51-ae7.conf"
elif [[ ! -f "$WP_CONF" && -n "${SNAP:-}" && -f "$SNAP/usr/share/sbx-command/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="$SNAP/usr/share/sbx-command/wireplumber/51-ae7.conf"
elif [[ ! -f "$WP_CONF" && -n "${SNAP:-}" && -f "$SNAP/usr/share/sbx-command-kde/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="$SNAP/usr/share/sbx-command-kde/wireplumber/51-ae7.conf"
elif [[ ! -f "$WP_CONF" && -n "${APPDIR:-}" && -f "$APPDIR/usr/share/sbx-command/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="$APPDIR/usr/share/sbx-command/wireplumber/51-ae7.conf"
elif [[ ! -f "$WP_CONF" && -n "${APPDIR:-}" && -f "$APPDIR/usr/share/sbx-command-kde/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="$APPDIR/usr/share/sbx-command-kde/wireplumber/51-ae7.conf"
fi

case "$TARGET" in
  headphone|headphones|hp)
    OUT_VAL="Headphone"
    AUTO_MUTE_VAL="Enabled"
    ;;
  speaker|speakers|line|spk)
    OUT_VAL="Speakers"
    AUTO_MUTE_VAL="Disabled"
    ;;
  *)
    echo "Usage: $0 [headphone|speakers]"
    exit 1
    ;;
esac

if [[ ! -r /proc/asound/cards ]]; then
  echo "[ERROR] /proc/asound/cards does not exist. Cannot configure hardware ALSA mixer here."
  exit 1
fi

CARD_ID="$(awk '/Creative|CA0132|AE-9|AE-7|AE-5|Blaster Z|Audigy Fx|SB1970|SB1870/{print $1; exit}' /proc/asound/cards || true)"
if [[ -z "$CARD_ID" ]]; then
  echo "[ERROR] No supported Sound Blaster card found in /proc/asound/cards:"
  cat /proc/asound/cards
  exit 1
fi

echo "[i] Configuring Sound Blaster card #$CARD_ID for output: $OUT_VAL"

if amixer -c "$CARD_ID" cget name='AE-9 Output' >/dev/null 2>&1; then
  amixer -c "$CARD_ID" cset name='AE-9 Output' "$OUT_VAL" >/dev/null || true
elif amixer -c "$CARD_ID" cget name='Output Select' >/dev/null 2>&1; then
  amixer -c "$CARD_ID" cset name='HP/Speaker Auto Detect Playback Switch' off >/dev/null || true
  amixer -c "$CARD_ID" cset name='Output Select' "$OUT_VAL" >/dev/null || true
elif amixer -c "$CARD_ID" cget name='Auto-Mute Mode' >/dev/null 2>&1; then
  amixer -c "$CARD_ID" cset name='Auto-Mute Mode' "$AUTO_MUTE_VAL" >/dev/null || true
fi

# Unmute common playback channels & lift levels safely
for sw in \
  "Master Playback Switch" \
  "Front Playback Switch" \
  "Surround Playback Switch" \
  "Side Playback Switch" \
  "Center Playback Switch" \
  "LFE Playback Switch" \
  "PCM Playback Switch" \
  "Speaker Playback Switch" \
  "Headphone Playback Switch"; do
  amixer -c "$CARD_ID" cset "name='$sw'" on >/dev/null 2>&1 || true
done

for vol_ctl in \
  "Master Playback Volume" \
  "Front Playback Volume" \
  "PCM Playback Volume" \
  "Speaker Playback Volume" \
  "Headphone Playback Volume"; do
  amixer -c "$CARD_ID" -M set "${vol_ctl% Playback Volume}" 90% >/dev/null 2>&1 || true
done

# Do NOT touch Mic Boost / Capture on AE-9 (safety guard matching verzic/sb-ae9)
if ! amixer -c "$CARD_ID" cget name='AE-9 Output' >/dev/null 2>&1; then
  amixer -c "$CARD_ID" cset name='Mic Boost Capture Switch' 2 >/dev/null 2>&1 || true
fi

# Install WirePlumber rule for Creative cards so PipeWire doesn't reset Output Select on login
if [[ -f "$WP_CONF" ]]; then
  mkdir -p "$HOME/.config/wireplumber/wireplumber.conf.d"
  cp "$WP_CONF" "$HOME/.config/wireplumber/wireplumber.conf.d/51-ae7.conf"
  if systemctl --user is-active wireplumber >/dev/null 2>&1; then
    systemctl --user restart wireplumber || true
  fi
fi

if command -v alsactl >/dev/null 2>&1; then
  sudo alsactl store "$CARD_ID" >/dev/null 2>&1 || true
fi

echo "[OK] Sound Blaster card #$CARD_ID configured for $OUT_VAL. Test with:"
echo "     speaker-test -D plughw:${CARD_ID},0 -c 2 -t wav"
