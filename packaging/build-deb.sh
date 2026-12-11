#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-deb.sh
# Builds a single universal DE-agnostic `.deb` package for `sbx-command`
# (Pure Rust + iced + ALSA, zero GTK4 or Qt6 dependencies).
#
# Environment variables:
#   CARGO_TARGET_DIR=<dir>       Override Cargo target directory (used by Docker builds)
#   CARGO_NET_OFFLINE=true       Pass `--offline` to Cargo (uses vendored crates)
#
# Output:
#   Written to `dist/sbx-command_<ver>-1_x86-64.deb`
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

PKG_NAME="sbx-command"
WP_ETC_FILE="/etc/wireplumber/wireplumber.conf.d/51-ae7.conf"

PKG_VER="0.7.0"
PKG_REV="1"
FULL_VER="${PKG_VER}-${PKG_REV}"
ARCH="$(dpkg --print-architecture)"
FILE_ARCH="$ARCH"
if [[ "$ARCH" == "amd64" ]]; then
  FILE_ARCH="x86-64"
fi
OUT_DIR="$REPO_DIR/dist"
OUT_DEB="$OUT_DIR/${PKG_NAME}_${FULL_VER}_${FILE_ARCH}.deb"

TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_DIR/app/target}"
CARGO_ARGS=(--manifest-path "$REPO_DIR/app/Cargo.toml" --release --locked)
if [[ "${CARGO_NET_OFFLINE:-false}" == "true" ]]; then
  CARGO_ARGS+=(--offline)
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
ROOT="$STAGE/pkg"

echo "[1/5] Building unified pure-Rust release binary (iced + ALSA)..."
cargo build "${CARGO_ARGS[@]}"
BIN_SRC="$TARGET_DIR/release/sbx-command"

if [[ ! -x "$BIN_SRC" ]]; then
  echo "[ERROR] Missing compiled binary at $BIN_SRC"
  exit 1
fi

echo "[2/5] Staging package filesystem..."
install -d -m 0755 "$ROOT/DEBIAN"
"$REPO_DIR/packaging/stage-tree.sh" --root "$ROOT" --bin "$BIN_SRC"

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
cat > "$ROOT/DEBIAN/control" <<EOF
Package: $PKG_NAME
Version: ${FULL_VER}
Section: sound
Priority: optional
Architecture: $ARCH
Maintainer: termitll <termitll@users.noreply.github.com>
Installed-Size: $INSTALLED_KB
Depends: ${SHLIBS_DEP}, alsa-utils, pciutils
Recommends: dkms, build-essential, curl, patch, linux-firmware | firmware-misc-nonfree, libxkbcommon0, libxkbcommon-x11-0, fontconfig, fonts-dejavu-core | fonts-noto-core
Description: Unofficial SBX Command Control Center (Pure Rust + iced)
 Unofficial DE-agnostic pure Rust + iced + ALSA control center for Creative Sound Blaster
 AE-7, AE-9, AE-5 / AE-5 Plus / Pure Edition, Sound Blaster Z / Z SE,
 Audigy Fx V2, and Audigy Fx Pro on Linux.
 Zero GTK4, Qt6, or OpenGL runtime dependencies.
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
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
      gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
    fi
    echo "================================================================"
    echo " $PKG_NAME installed."
    echo " - GUI app:          sbx-command"
    echo " - Diagnose card:    sbx-diagnose"
    echo " - Fix sound now:    sbx-fix-sound headphone   (or speakers)"
    echo " - AE-9 overlay:     sbx-extract-ae9 --exe <AECMDMasterInstaller.exe>"
    echo " - Install DKMS mod: sudo sbx-install-dkms"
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
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
      gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
    fi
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
