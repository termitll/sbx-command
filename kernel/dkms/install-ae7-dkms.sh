#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# install-ae7-dkms.sh
# Builds and installs the extended `snd-hda-codec-ca0132` DKMS module for Sound
# Blaster AE-7 / AE-5 / Z cards (`EQ Band0..9`, `EQ Preamp`, `Direct Mode`,
# `Speaker Cal`, `Sub Gain`, and `NR Level`). Supports both modern kernels
# (>= 6.17: `sound/hda/codecs/ca0132.c`) and older distro kernels
# (5.10..6.16: `sound/pci/hda/patch_ca0132.c`).
#
# Usage:
#   sudo sbx-install-dkms [kernel_version]   # Defaults to running `uname -r`
#
# Source resolution:
#   1. Prefers local kernel headers/source packages if installed cleanly under
#      `/lib/modules/$KVER/source` or `/usr/src/linux*`.
#   2. Falls back to fetching matching tag files over HTTPS from kernel.org cgit
#      and verifies zero HTML error responses before applying strict `--fuzz=0` patch.
#
# Side effects:
#   - Compiles test build cleanly in temporary stage directory first
#   - Copies patched sources to `/usr/src/ca0132-ae7-sbc-0.1.0`
#   - Runs `dkms remove/add/build/install` and `depmod -a "$KVER"`
# ==============================================================================

SELF_PATH="$(readlink -f "${BASH_SOURCE[0]}")"
SCRIPT_DIR="$(cd "$(dirname "$SELF_PATH")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
PATCH_FILE="$REPO_DIR/kernel/patches/0001-ca0132-ae7-sbc-controls.patch"
if [[ ! -f "$PATCH_FILE" && -f "/usr/share/sbx-command/kernel/patches/0001-ca0132-ae7-sbc-controls.patch" ]]; then
  PATCH_FILE="/usr/share/sbx-command/kernel/patches/0001-ca0132-ae7-sbc-controls.patch"
fi

KVER="${1:-$(uname -r)}"
if [[ ! "$KVER" =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?([-._a-zA-Z0-9]+)?$ ]]; then
  echo "[ERROR] Invalid kernel version string: $KVER" >&2
  exit 1
fi
KMAJOR="$(echo "$KVER" | cut -d. -f1)"
KMINOR="$(echo "$KVER" | cut -d. -f2)"
KTAG="v${KMAJOR}.${KMINOR}"

SRC_DEST="/usr/src/ca0132-ae7-sbc-0.1.0"

echo "=================================================="
echo " Installing ca0132-ae7-sbc DKMS for kernel $KVER"
echo "=================================================="

if [[ ! -d "/lib/modules/$KVER/build" ]]; then
  echo "[ERROR] Kernel headers not found at /lib/modules/$KVER/build"
  echo "        Install headers + DKMS + build tools for your distro:"
  echo "        - Debian/Ubuntu: sudo apt-get install linux-headers-$KVER dkms build-essential curl patch"
  echo "        - Fedora:        sudo dnf install kernel-devel dkms gcc make curl patch"
  echo "        - openSUSE:      sudo zypper install kernel-default-devel dkms gcc make curl patch"
  echo "        - Arch Linux:    sudo pacman -S linux-headers dkms base-devel curl patch"
  exit 1
fi

TMP_STAGE="$(mktemp -d)"
chmod 0700 "$TMP_STAGE"
trap 'rm -rf "$TMP_STAGE"' EXIT

mkdir -p "$TMP_STAGE/common" "$TMP_STAGE/codecs"
cp "$SCRIPT_DIR/Kbuild" "$TMP_STAGE/Kbuild"
cp "$SCRIPT_DIR/Makefile" "$TMP_STAGE/Makefile"
cp "$SCRIPT_DIR/dkms.conf" "$TMP_STAGE/dkms.conf"

# Prefer already-installed distro kernel sources if present to avoid unverified remote fetches.
LOCAL_KSRC=""
for cand in "/lib/modules/$KVER/source" /usr/src/linux-source-"${KMAJOR}.${KMINOR}"* /usr/src/linux-"${KMAJOR}.${KMINOR}"*; do
  if [[ -d "$cand/sound" ]]; then
    LOCAL_KSRC="$cand"
    break
  fi
done

BASE_STABLE="https://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git/plain"
BASE_TORVALDS="https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain"

# Fetches a relative kernel source path from local tree or upstream TLS cgit mirrors.
fetch_kfile() {
  local rel="$1"
  local out="$2"
  if [[ -n "$LOCAL_KSRC" && -f "$LOCAL_KSRC/$rel" ]]; then
    cp "$LOCAL_KSRC/$rel" "$out"
    return 0
  fi
  if ! curl -sf --proto '=https' --tlsv1.2 --max-redirs 2 "$BASE_STABLE/$rel?h=$KTAG" -o "$out"; then
    curl -sf --proto '=https' --tlsv1.2 --max-redirs 2 "$BASE_TORVALDS/$rel?h=$KTAG" -o "$out"
  fi
  if [[ ! -s "$out" ]] || grep -qiE "<!DOCTYPE html|<html" "$out"; then
    echo "[ERROR] Refusing invalid or HTML response downloaded for $rel" >&2
    exit 1
  fi
}

if [[ -n "$LOCAL_KSRC" ]]; then
  echo "[i] Using local distro kernel source: $LOCAL_KSRC"
else
  echo "[!] Local kernel source not found; fetching $KTAG C/H files over TLS 1.2+ (no PGP/SHA-256 manifest in upstream cgit plain)."
  echo "    For offline/cryptographically verified distro sources, install your distro's kernel-source package first."
fi

if [[ "$KMAJOR" -gt 6 ]] || [[ "$KMAJOR" -eq 6 && "$KMINOR" -ge 17 ]]; then
  echo "[i] Using >=6.17 HDA layout (sound/hda/codecs/ca0132.c)"
  fetch_kfile "sound/hda/codecs/ca0132.c" "$TMP_STAGE/codecs/ca0132.c"
  fetch_kfile "sound/hda/codecs/ca0132_regs.h" "$TMP_STAGE/codecs/ca0132_regs.h"
  fetch_kfile "sound/hda/codecs/generic.h" "$TMP_STAGE/codecs/generic.h"
  for hdr in hda_local.h hda_auto_parser.h hda_jack.h; do
    fetch_kfile "sound/hda/common/$hdr" "$TMP_STAGE/common/$hdr"
  done
else
  echo "[i] Using <=6.16 HDA layout (sound/pci/hda/patch_ca0132.c)"
  fetch_kfile "sound/pci/hda/patch_ca0132.c" "$TMP_STAGE/codecs/ca0132.c"
  fetch_kfile "sound/pci/hda/ca0132_regs.h" "$TMP_STAGE/codecs/ca0132_regs.h"
  for hdr in hda_local.h hda_auto_parser.h hda_jack.h hda_generic.h; do
    fetch_kfile "sound/pci/hda/$hdr" "$TMP_STAGE/common/$hdr"
  done
fi

# Ensure EQ Band0..9 tuning controls are enabled even on <= 6.16 kernels (upstream commented out until 6.17).
sed -i 's|^/\*[[:space:]]*#define ENABLE_TUNING_CONTROLS[[:space:]]*\*/|#define ENABLE_TUNING_CONTROLS|' "$TMP_STAGE/codecs/ca0132.c"

echo "[i] Applying SBX Command ca0132 extension patch (strict --fuzz=0)..."
if ! (cd "$TMP_STAGE/codecs" && patch -p4 --fuzz=0 < "$PATCH_FILE"); then
  echo "[ERROR] Clean patch failed on $KTAG; refusing unsafe fuzzing so kernel structures cannot be corrupted." >&2
  exit 1
fi

echo "[i] Running test build before registering DKMS..."
make -C "$TMP_STAGE" KVER="$KVER" all
make -C "$TMP_STAGE" KVER="$KVER" clean

echo "[i] Installing DKMS source tree to $SRC_DEST..."
sudo rm -rf "$SRC_DEST"
sudo cp -r "$TMP_STAGE" "$SRC_DEST"

sudo dkms remove -m ca0132-ae7-sbc -v 0.1.0 --all >/dev/null 2>&1 || true
sudo dkms add -m ca0132-ae7-sbc -v 0.1.0
sudo dkms build -m ca0132-ae7-sbc -v 0.1.0 -k "$KVER"
sudo dkms install -m ca0132-ae7-sbc -v 0.1.0 -k "$KVER" --force
sudo depmod -a "$KVER"

echo "[OK] Installed ca0132-ae7-sbc/0.1.0 for kernel $KVER."
echo "     Reboot (or reload snd_hda_codec_ca0132) to activate new ALSA controls."
