#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-deb.sh
# Builds a clean Ubuntu/Debian `.deb` package for either:
#   --gtk (default): `sbx-command` (GTK4 UI)
#   --kde:           `sbx-command-kde` (Qt 6 / KDE Plasma 6 UI, zero GTK4 runtime deps)
#
# Environment variables:
#   PKG_VARIANT=gtk|kde          Alternate way to select package variant
#   CARGO_TARGET_DIR=<dir>       Override Cargo target directory (used by Docker builds)
#   CARGO_NET_OFFLINE=true       Pass `--offline` to Cargo (uses vendored crates)
#   BUILD_DIR_KDE=<dir>          Override CMake build directory for KDE C++ objects
#
# Output:
#   Written to `dist/<pkg>_<ver>-1+<distro><ver>_<arch>.deb`
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
VARIANT="${PKG_VARIANT:-gtk}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --kde)
      VARIANT="kde"
      shift
      ;;
    --gtk)
      VARIANT="gtk"
      shift
      ;;
    *)
      echo "[ERROR] Unknown flag: $1 (use --gtk or --kde)" >&2
      exit 1
      ;;
  esac
done

case "$VARIANT" in
  gtk)
    PKG_NAME="sbx-command"
    CMD_PREFIX="sbx"
    WP_ETC_FILE="/etc/wireplumber/wireplumber.conf.d/51-ae7.conf"
    ;;
  kde)
    PKG_NAME="sbx-command-kde"
    CMD_PREFIX="sbx-kde"
    WP_ETC_FILE="/etc/wireplumber/wireplumber.conf.d/52-ae7-kde.conf"
    ;;
  *)
    echo "[ERROR] Invalid PKG_VARIANT: $VARIANT" >&2
    exit 1
    ;;
esac

PKG_VER="0.6.1"
PKG_REV="1"
DISTRO_TAG=""
if [[ -r /etc/os-release ]]; then
  # shellcheck disable=SC1091
  source /etc/os-release
  if [[ -n "${ID:-}" && -n "${VERSION_ID:-}" ]]; then
    DISTRO_TAG="+${ID}${VERSION_ID}"
  fi
fi
FULL_VER="${PKG_VER}-${PKG_REV}${DISTRO_TAG}"
ARCH="$(dpkg --print-architecture)"
OUT_DIR="$REPO_DIR/dist"
OUT_DEB="$OUT_DIR/${PKG_NAME}_${FULL_VER}_${ARCH}.deb"

TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_DIR/app/target}"
CARGO_ARGS=(--manifest-path "$REPO_DIR/app/Cargo.toml" --release --locked)
if [[ "${CARGO_NET_OFFLINE:-false}" == "true" ]]; then
  CARGO_ARGS+=(--offline)
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
ROOT="$STAGE/pkg"

if [[ "$VARIANT" == "kde" ]]; then
  echo "[1/5] Building Rust ALSA/FFI core + Qt 6 KDE Plasma 6 binary..."
  cargo build "${CARGO_ARGS[@]}" --no-default-features --features kde-ffi
  CORE_LIB="$TARGET_DIR/release/libsbx_core.a"
  cmake -S "$REPO_DIR/kde" -B "$STAGE/kde-build" \
    -DCMAKE_BUILD_TYPE=Release \
    -DSBX_CORE_LIB="$CORE_LIB"
  cmake --build "$STAGE/kde-build" -j"$(nproc)"
  BIN_SRC="$STAGE/kde-build/sbx-command-kde"
else
  echo "[1/5] Building Rust GTK4 release binary..."
  cargo build "${CARGO_ARGS[@]}"
  BIN_SRC="$TARGET_DIR/release/sbx-command"
fi

if [[ ! -x "$BIN_SRC" ]]; then
  echo "[ERROR] Missing compiled binary at $BIN_SRC"
  exit 1
fi

echo "[2/5] Staging package filesystem..."
install -d -m 0755 "$ROOT/DEBIAN"
"$REPO_DIR/packaging/stage-tree.sh" --variant "$VARIANT" --root "$ROOT" --bin "$BIN_SRC"

cat > "$ROOT/usr/share/doc/$PKG_NAME/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: $PKG_NAME
Source: https://github.com/termitll/sbx-command

Files: *
Copyright: 2026 termitll
License: GPL-2.0-or-later
 On Debian systems, the complete text of the GNU General Public License
 version 2 can be found in '/usr/share/common-licenses/GPL-2'.

Files: usr/share/$PKG_NAME/kernel/*
Copyright: 2026 termitll
License: GPL-2.0
 On Debian systems, the complete text of the GNU General Public License
 version 2 can be found in '/usr/share/common-licenses/GPL-2'.
EOF

echo "[3/5] Computing shared library dependencies via dpkg-shlibdeps..."
mkdir -p "$STAGE/debian"
cat > "$STAGE/debian/control" <<EOF
Source: $PKG_NAME
Section: sound
Priority: optional
Maintainer: termitll <termitll@users.noreply.github.com>

Package: $PKG_NAME
Architecture: $ARCH
EOF
(cd "$STAGE" && dpkg-shlibdeps -O "$ROOT/usr/bin/$PKG_NAME") > "$STAGE/shlibs.txt"
SHLIBS_DEP="$(sed -n 's/^shlibs:Depends=//p' "$STAGE/shlibs.txt")"
INSTALLED_KB="$(du -sk "$ROOT" | awk '{print $1}')"

echo "[4/5] Writing DEBIAN metadata..."
if [[ "$VARIANT" == "kde" ]]; then
  TOOLKIT_DESC="Unofficial native Rust Core + Qt 6 (KDE Plasma 6 Breeze) + ALSA control center"
  EXTRA_REC=", breeze | qt6-qpa-plugins"
else
  TOOLKIT_DESC="Unofficial native Rust + GTK4 + ALSA control center"
  EXTRA_REC=""
fi

cat > "$ROOT/DEBIAN/control" <<EOF
Package: $PKG_NAME
Version: ${FULL_VER}
Section: sound
Priority: optional
Architecture: $ARCH
Maintainer: termitll <termitll@users.noreply.github.com>
Installed-Size: $INSTALLED_KB
Depends: ${SHLIBS_DEP}, alsa-utils, pciutils
Recommends: dkms, build-essential, curl, patch, linux-firmware | firmware-misc-nonfree${EXTRA_REC}
Description: Unofficial SBX Command Control Center ($VARIANT)
 $TOOLKIT_DESC for Creative Sound Blaster
 AE-7, AE-9, AE-5 / AE-5 Plus / Pure Edition, Sound Blaster Z / Z SE,
 Audigy Fx V2, and Audigy Fx Pro on Debian and Ubuntu.
 Includes SBX Acoustic Engine, 10-band EQ + Preamp, Headphone Gain,
 SABRE DAC Filters, AE-5 RGB LED Strip, Direct Mode, CrystalVoice,
 AE-9 DSP overlay extractor, PipeWire/WirePlumber fix, and optional DKMS patches.
EOF

printf '%s\n' "$WP_ETC_FILE" > "$ROOT/DEBIAN/conffiles"
chmod 0644 "$ROOT/DEBIAN/conffiles"

cat > "$ROOT/DEBIAN/postinst" <<EOF
#!/bin/sh
set -e
case "\$1" in
  configure)
    if command -v update-desktop-database >/dev/null 2>&1; then
      update-desktop-database -q /usr/share/applications || true
    fi
    for cache_cmd in gtk4-update-icon-cache gtk-update-icon-cache; do
      if command -v "\$cache_cmd" >/dev/null 2>&1; then
        "\$cache_cmd" -q -t -f /usr/share/icons/hicolor || true
      fi
    done
    echo "================================================================"
    echo " $PKG_NAME installed."
    echo " - GUI app:          $PKG_NAME"
    echo " - Diagnose card:    ${CMD_PREFIX}-diagnose"
    echo " - Fix sound now:    ${CMD_PREFIX}-fix-sound headphone   (or speakers)"
    echo " - AE-9 overlay:     ${CMD_PREFIX}-extract-ae9 --exe <AECMDMasterInstaller.exe>"
    echo " - Install DKMS mod: sudo ${CMD_PREFIX}-install-dkms"
    echo "================================================================"
    ;;
esac
exit 0
EOF

cat > "$ROOT/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
case "$1" in
  remove|purge)
    if command -v update-desktop-database >/dev/null 2>&1; then
      update-desktop-database -q /usr/share/applications || true
    fi
    for cache_cmd in gtk4-update-icon-cache gtk-update-icon-cache; do
      if command -v "$cache_cmd" >/dev/null 2>&1; then
        "$cache_cmd" -q -t -f /usr/share/icons/hicolor || true
      fi
    done
    ;;
esac
exit 0
EOF
chmod 0755 "$ROOT/DEBIAN/postinst" "$ROOT/DEBIAN/postrm"

echo "[5/5] Building .deb archive..."
mkdir -p "$OUT_DIR"
fakeroot dpkg-deb --build --root-owner-group "$ROOT" "$OUT_DEB"

echo
echo "[OK] Built package: $OUT_DEB"
dpkg-deb -I "$OUT_DEB"
