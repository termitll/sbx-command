#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# extract-ae9-overlay.sh
# Extracts the 432-byte Sound Blaster AE-9 DSP output-connect overlay required by
# the verzic/sb-ae9 Linux kernel patch (QUIRK_AE9 -> /lib/firmware/ae9-dsp-output-overlay.bin)
# from the user's own licensed Creative Windows driver (CtxHda.sys inside
# AECMDMasterInstaller_*.exe). Proprietary Creative binaries are never shipped by
# this repository; this helper extracts only the verified 432-byte overlay locally.
#
# Method credited to verzic/sb-ae9 (tools/ae9-firmware-extract.sh).
#
# Usage:
#   sbx-extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe
#   sbx-extract-ae9 --sys /path/to/CtxHda.sys
#   sbx-extract-ae9 --windows /mnt/c
#   sbx-extract-ae9 --exe AECMDMasterInstaller.exe --out /tmp/ae9-dsp-output-overlay.bin
#
# Exit codes:
#   0  Overlay extracted and SHA-256 verified
#   1  Missing input file / innoextract binary / sudo permission failure
#   2  Unknown CLI option
#   3  Candidate marker found, but SHA-256 digest mismatch
#   4  Overlay marker not present in CtxHda.sys
# ==============================================================================

OUT="/lib/firmware/ae9-dsp-output-overlay.bin"
EXE=""
SYS=""
WIN=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --exe)
      EXE="${2:-}"
      shift 2
      ;;
    --sys)
      SYS="${2:-}"
      shift 2
      ;;
    --windows)
      WIN="${2:-}"
      shift 2
      ;;
    --out)
      OUT="${2:-}"
      shift 2
      ;;
    -h|--help)
      sed -n '4,18p' "$0"
      exit 0
      ;;
    *)
      echo "[ERROR] Unknown option: $1 (try --help)" >&2
      exit 2
      ;;
  esac
done

WORK="$(mktemp -d)"
chmod 0700 "$WORK"
trap 'rm -rf "$WORK"' EXIT

if [[ "$(id -u)" -eq 0 && -n "${SUDO_USER:-}" ]]; then
  echo "[!] Warning: running full extraction as root via sudo is discouraged." >&2
  echo "    Run without sudo next time; sudo will be requested only to install $OUT." >&2
fi

# Prints highlighted progress status lines to stderr (keeps stdout clean if scripted).
say() {
  echo ">>> $*" >&2
}

# Unpacks AECMDMasterInstaller_*.exe (two nested Inno Setup layers) and returns the CtxHda.sys path.
from_exe() {
  local installer="$1"
  if ! command -v innoextract >/dev/null 2>&1; then
    echo "[ERROR] 'innoextract' is required to unpack $(basename "$installer")." >&2
    echo "        Install it with your package manager:" >&2
    echo "          Ubuntu/Debian: sudo apt install innoextract" >&2
    echo "          Fedora:        sudo dnf install innoextract" >&2
    echo "          openSUSE:      sudo zypper install innoextract" >&2
    echo "          Arch Linux:    sudo pacman -S innoextract" >&2
    echo "        Or pass an already-extracted CtxHda.sys via --sys <path>." >&2
    exit 1
  fi

  say "Unpacking $(basename "$installer") (layer 1: Sound Blaster Command)..."
  innoextract -q -I "tmp/AE9Driver" -d "$WORK/l1" "$installer" >/dev/null
  local inner
  inner="$(find "$WORK/l1" -iname 'AESeriesDriverInstaller*.exe' | head -1 || true)"
  if [[ -z "$inner" ]]; then
    inner="$(find "$WORK/l1" -iname '*.exe' | head -1 || true)"
  fi
  if [[ -z "$inner" || ! -f "$inner" ]]; then
    echo "[ERROR] Inner AESeriesDriverInstaller*.exe not found inside $installer" >&2
    exit 1
  fi

  say "Unpacking $(basename "$inner") (layer 2: AE-Series driver)..."
  innoextract -q -I 'pf/Creative/Sound Blaster AE-Series Driver/AESeriesDriver/Driver/AMD64/CtxHda.sys' \
    -d "$WORK/l2" "$inner" >/dev/null || true
  local found
  found="$(find "$WORK/l2" -iname 'CtxHda.sys' | head -1 || true)"
  if [[ -z "$found" ]]; then
    innoextract -q -I 'CtxHda.sys' -d "$WORK/l2" "$inner" >/dev/null || true
    found="$(find "$WORK/l2" -iname 'CtxHda.sys' | head -1 || true)"
  fi
  echo "$found"
}

from_windows() {
  local win_root="$1"
  find \
    "$win_root/Windows/System32/DriverStore/FileRepository" \
    "$win_root/Windows/System32/drivers" \
    -iname 'CtxHda.sys' -size +1000k 2>/dev/null | head -1 || true
}

if [[ -z "$SYS" ]]; then
  if [[ -n "$EXE" ]]; then
    [[ -f "$EXE" ]] || { echo "[ERROR] Installer not found: $EXE" >&2; exit 1; }
    SYS="$(from_exe "$EXE")"
  elif [[ -n "$WIN" ]]; then
    [[ -d "$WIN" ]] || { echo "[ERROR] Windows root directory not found: $WIN" >&2; exit 1; }
    SYS="$(from_windows "$WIN")"
  else
    # Only search current user's Downloads (never wildcard other users' /mnt/c/Users/* profiles)
    cand="$(find "$HOME/Downloads" -maxdepth 1 -type f -name 'AECMDMasterInstaller*.exe' -printf '%T@ %p\n' 2>/dev/null \
      | sort -nr | head -n 1 | cut -d' ' -f2- || true)"
    if [[ -n "$cand" ]]; then
      say "Found installer: $cand"
      SYS="$(from_exe "$cand")"
    else
      for m in /media/*/* /mnt/* /run/media/*/*; do
        if [[ -d "$m/Windows" ]]; then
          SYS="$(from_windows "$m")"
          if [[ -n "$SYS" ]]; then
            say "Found CtxHda.sys on Windows mount $m"
            break
          fi
        fi
      done
    fi
  fi
fi

if [[ -z "${SYS:-}" || ! -f "$SYS" ]]; then
  echo "[ERROR] No CtxHda.sys found." >&2
  echo "        Download Sound Blaster Command from support.creative.com and run:" >&2
  echo "          $0 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe" >&2
  exit 1
fi

say "Source: $SYS ($(stat -c %s "$SYS") bytes)"

# Scan candidate 432-byte slices anchored by magic DWORD 0x00800082 and verify exact SHA-256.
python3 - "$SYS" "$WORK/overlay.bin" <<'PY'
import hashlib
import struct
import sys

EXPECTED_SHA256 = "ecc0740bde7ead2be16526edb9d6089ca6413c672679ceeb33b0f13b712dfe1c"
OVERLAY_SIZE = 432
MARKER_OFFSET = 336
MARKER = struct.pack("<I", 0x00800082)

with open(sys.argv[1], "rb") as f:
    data = f.read()

cands = []
pos = data.find(MARKER)
while pos != -1:
    start = pos - MARKER_OFFSET
    if start >= 0 and start + OVERLAY_SIZE <= len(data):
        cands.append((start, data[start : start + OVERLAY_SIZE]))
    pos = data.find(MARKER, pos + 1)

best = None
for start, seg in cands:
    digest = hashlib.sha256(seg).hexdigest()
    if digest == EXPECTED_SHA256:
        best = (start, seg, digest)
        break

if best is None and cands:
    print(
        f"[ERROR] Found {len(cands)} candidate(s) ({', '.join(hex(s) for s, _ in cands)}), "
        "none matched expected SHA-256.",
        file=sys.stderr,
    )
    sys.exit(3)

if best is None:
    print("[ERROR] AE-9 DSP overlay segment not found in CtxHda.sys.", file=sys.stderr)
    sys.exit(4)

start, seg, digest = best
with open(sys.argv[2], "wb") as f:
    f.write(seg)

print(
    f">>> Extracted {OVERLAY_SIZE} bytes at 0x{start:x} "
    f"(sha256: {digest[:16]}...{digest[-8:]})",
    file=sys.stderr,
)
PY

out_dir="$(dirname "$OUT")"
if [[ -w "$out_dir" ]] || [[ "$(id -u)" -eq 0 ]]; then
  if [[ ! -d "$out_dir" ]]; then
    install -d -m 0755 "$out_dir"
  fi
  install -m 0644 "$WORK/overlay.bin" "$OUT"
elif command -v sudo >/dev/null 2>&1; then
  say "Installing $OUT with sudo..."
  if [[ ! -d "$out_dir" ]]; then
    sudo install -d -m 0755 "$out_dir"
  fi
  sudo install -m 0644 "$WORK/overlay.bin" "$OUT"
else
  echo "[ERROR] Cannot write to $OUT without root/sudo (or use --out <writable_path>)." >&2
  exit 1
fi

echo "[OK] Wrote AE-9 DSP output overlay: $OUT (432 bytes)"
if [[ "$OUT" == "/lib/firmware/ae9-dsp-output-overlay.bin" ]]; then
  echo "[i] For verzic/sb-ae9 systems, also disable AE-9 analog capture in WirePlumber:"
  echo "    sudo cp /usr/share/sbx-command/wireplumber/52-ae9-no-capture.conf /etc/wireplumber/wireplumber.conf.d/ 2>/dev/null || true"
fi
