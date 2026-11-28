#!/usr/bin/env bash
set -euo pipefail

# Builds a clean Ubuntu/Debian .deb package for sbx-command + AE-7 diagnostics/DKMS helpers.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
PKG_NAME="sbx-command"
PKG_VER="0.1.0"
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

echo "[1/5] Building Rust release binary..."
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_DIR/app/target}"
CARGO_ARGS=(--manifest-path "$REPO_DIR/app/Cargo.toml" --release --locked)
if [[ "${CARGO_NET_OFFLINE:-false}" == "true" ]]; then
  CARGO_ARGS+=(--offline)
fi
cargo build "${CARGO_ARGS[@]}"

BIN_SRC="$TARGET_DIR/release/sbx-command"
if [[ ! -x "$BIN_SRC" ]]; then
  echo "[ERROR] Missing compiled binary at $BIN_SRC"
  exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
ROOT="$STAGE/pkg"

echo "[2/5] Staging package filesystem..."
install -d -m 0755 \
  "$ROOT/DEBIAN" \
  "$ROOT/usr/bin" \
  "$ROOT/usr/lib/sbx-command" \
  "$ROOT/usr/share/applications" \
  "$ROOT/usr/share/icons/hicolor/scalable/apps" \
  "$ROOT/usr/share/sbx-command/wireplumber" \
  "$ROOT/usr/share/sbx-command/modprobe.d" \
  "$ROOT/usr/share/sbx-command/kernel/patches" \
  "$ROOT/usr/share/sbx-command/kernel/dkms" \
  "$ROOT/usr/share/doc/$PKG_NAME" \
  "$ROOT/etc/wireplumber/wireplumber.conf.d"

install -m 0755 "$BIN_SRC" "$ROOT/usr/bin/sbx-command"
strip --strip-unneeded "$ROOT/usr/bin/sbx-command" || true

install -m 0755 "$REPO_DIR/scripts/diagnose-ae7.sh" "$ROOT/usr/lib/sbx-command/diagnose-ae7.sh"
install -m 0755 "$REPO_DIR/scripts/fix-sound-now.sh" "$ROOT/usr/lib/sbx-command/fix-sound-now.sh"
ln -s ../lib/sbx-command/diagnose-ae7.sh "$ROOT/usr/bin/sbx-diagnose"
ln -s ../lib/sbx-command/fix-sound-now.sh "$ROOT/usr/bin/sbx-fix-sound"

install -m 0644 "$REPO_DIR/packaging/sbx-command.desktop" "$ROOT/usr/share/applications/sbx-command.desktop"
install -m 0644 "$REPO_DIR/packaging/sbx-command.svg" "$ROOT/usr/share/icons/hicolor/scalable/apps/sbx-command.svg"

install -m 0644 "$REPO_DIR/configs/wireplumber/51-ae7.conf" "$ROOT/usr/share/sbx-command/wireplumber/51-ae7.conf"
install -m 0644 "$REPO_DIR/configs/wireplumber/51-ae7.conf" "$ROOT/etc/wireplumber/wireplumber.conf.d/51-ae7.conf"
install -m 0644 "$REPO_DIR/configs/modprobe.d/ae7-hda.conf" "$ROOT/usr/share/sbx-command/modprobe.d/ae7-hda.conf"

install -m 0644 "$REPO_DIR/kernel/patches/0001-ca0132-ae7-sbc-controls.patch" \
  "$ROOT/usr/share/sbx-command/kernel/patches/0001-ca0132-ae7-sbc-controls.patch"
install -m 0644 "$REPO_DIR/kernel/dkms/Kbuild" "$ROOT/usr/share/sbx-command/kernel/dkms/Kbuild"
install -m 0644 "$REPO_DIR/kernel/dkms/Makefile" "$ROOT/usr/share/sbx-command/kernel/dkms/Makefile"
install -m 0644 "$REPO_DIR/kernel/dkms/dkms.conf" "$ROOT/usr/share/sbx-command/kernel/dkms/dkms.conf"
install -m 0755 "$REPO_DIR/kernel/dkms/install-ae7-dkms.sh" "$ROOT/usr/share/sbx-command/kernel/dkms/install-ae7-dkms.sh"
ln -s ../share/sbx-command/kernel/dkms/install-ae7-dkms.sh "$ROOT/usr/bin/sbx-install-dkms"

install -m 0644 "$REPO_DIR/README.md" "$ROOT/usr/share/doc/$PKG_NAME/README.md"
cat > "$ROOT/usr/share/doc/$PKG_NAME/copyright" <<'EOF'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: sbx-command
Source: local

Files: *
Copyright: 2026 Contributors
License: GPL-2.0-or-later
 On Debian systems, the complete text of the GNU General Public License
 version 2 can be found in '/usr/share/common-licenses/GPL-2'.
EOF

echo "[3/5] Computing shared library dependencies via dpkg-shlibdeps..."
mkdir -p "$STAGE/debian"
cat > "$STAGE/debian/control" <<EOF
Source: $PKG_NAME
Section: sound
Priority: optional
Maintainer: Local User <ter@localhost>

Package: $PKG_NAME
Architecture: $ARCH
EOF
(cd "$STAGE" && dpkg-shlibdeps -O "$ROOT/usr/bin/sbx-command") > "$STAGE/shlibs.txt"
SHLIBS_DEP="$(sed -n 's/^shlibs:Depends=//p' "$STAGE/shlibs.txt")"
INSTALLED_KB="$(du -sk "$ROOT" | awk '{print $1}')"

echo "[4/5] Writing DEBIAN metadata..."
cat > "$ROOT/DEBIAN/control" <<EOF
Package: $PKG_NAME
Version: ${FULL_VER}
Section: sound
Priority: optional
Architecture: $ARCH
Maintainer: Local User <ter@localhost>
Installed-Size: $INSTALLED_KB
Depends: ${SHLIBS_DEP}, alsa-utils, pciutils
Recommends: dkms, build-essential, curl, patch, linux-firmware | firmware-misc-nonfree
Description: Sound Blaster AE-7 Command Control Center and Linux CA0132 Tools
 Native Rust + GTK4 + ALSA control center replicating Sound Blaster Command
 for the Creative Sound Blaster AE-7 (CA0132 HDA codec) on Debian and Ubuntu.
 Includes SBX Acoustic Engine, 10-band EQ + Preamp, Headphone Gain,
 SABRE DAC Filters, Direct Mode, CrystalVoice, PipeWire/WirePlumber fix,
 and optional DKMS kernel driver extension patches.
EOF

install -m 0644 "$REPO_DIR/packaging/debian/conffiles" "$ROOT/DEBIAN/conffiles"
install -m 0755 "$REPO_DIR/packaging/debian/postinst" "$ROOT/DEBIAN/postinst"
install -m 0755 "$REPO_DIR/packaging/debian/postrm" "$ROOT/DEBIAN/postrm"

echo "[5/5] Building .deb archive..."
mkdir -p "$OUT_DIR"
fakeroot dpkg-deb --build --root-owner-group "$ROOT" "$OUT_DEB"

echo
echo "[OK] Built package: $OUT_DEB"
dpkg-deb -I "$OUT_DEB"
