#!/usr/bin/env bash
set -euo pipefail

# Immediate runtime sound fix for Sound Blaster AE-7 on Linux (no driver rewrite needed).
# Usage:
#   ./scripts/fix-sound-now.sh headphone   # Route audio to Headphones (6.3mm / rear HP jack)
#   ./scripts/fix-sound-now.sh speakers    # Route audio to rear Line-Out / Speakers

TARGET="${1:-headphone}"
SELF_PATH="$(readlink -f "${BASH_SOURCE[0]}")"
SCRIPT_DIR="$(cd "$(dirname "$SELF_PATH")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
WP_CONF="$REPO_DIR/configs/wireplumber/51-ae7.conf"
if [[ ! -f "$WP_CONF" && -f "/usr/share/sbx-command/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="/usr/share/sbx-command/wireplumber/51-ae7.conf"
elif [[ ! -f "$WP_CONF" && -f "/usr/share/sbx-command-kde/wireplumber/51-ae7.conf" ]]; then
  WP_CONF="/usr/share/sbx-command-kde/wireplumber/51-ae7.conf"
fi

case "$TARGET" in
  headphone|headphones|hp)
    OUT_VAL="Headphone"
    ;;
  speaker|speakers|line|spk)
    OUT_VAL="Speakers"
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

CARD_ID="$(awk '/Creative|CA0132|AE-7/{print $1; exit}' /proc/asound/cards || true)"
if [[ -z "$CARD_ID" ]]; then
  echo "[ERROR] Creative / CA0132 card not found in /proc/asound/cards:"
  cat /proc/asound/cards
  exit 1
fi

echo "[i] Configuring Creative card #$CARD_ID for output: $OUT_VAL"

# 1. Disable buggy jack auto-detect so manual Output Select takes effect.
amixer -c "$CARD_ID" cset name='HP/Speaker Auto Detect Playback Switch' off >/dev/null
# 2. Switch Output Select (Headphone or Speakers).
amixer -c "$CARD_ID" cset name='Output Select' "$OUT_VAL" >/dev/null
# 3. Unmute all playback paths and lift Master >= 90 (CA0132 scales both DAC + DSP; <=60 is near silent).
amixer -c "$CARD_ID" cset name='Master Playback Switch' on >/dev/null || true
amixer -c "$CARD_ID" cset name='Master Playback Volume' 90 >/dev/null || true
amixer -c "$CARD_ID" cset name='Front Playback Switch' on >/dev/null || true
amixer -c "$CARD_ID" cset name='Front Playback Volume' 90 >/dev/null || true
amixer -c "$CARD_ID" cset name='Surround Playback Switch' on >/dev/null || true
amixer -c "$CARD_ID" cset name='Center Playback Switch' on >/dev/null || true
amixer -c "$CARD_ID" cset name='LFE Playback Switch' on >/dev/null || true

# 4. Enable Mic Boost 20 dB by default if present.
amixer -c "$CARD_ID" cset name='Mic Boost Capture Switch' 2 >/dev/null || true

# 5. Install WirePlumber rule so PipeWire doesn't revert Output Select on login.
mkdir -p "$HOME/.config/wireplumber/wireplumber.conf.d"
cp "$WP_CONF" "$HOME/.config/wireplumber/wireplumber.conf.d/51-ae7.conf"
if systemctl --user is-active wireplumber >/dev/null 2>&1; then
  systemctl --user restart wireplumber || true
fi

# 6. Persist ALSA state across reboots.
if command -v alsactl >/dev/null 2>&1; then
  sudo alsactl store "$CARD_ID" || true
fi

echo "[OK] AE-7 configured for $OUT_VAL. Test with:"
echo "     speaker-test -D plughw:${CARD_ID},0 -c 2 -t wav"
