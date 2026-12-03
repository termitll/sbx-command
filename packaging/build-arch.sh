#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-arch.sh
# Builds an Arch Linux .pkg.tar.zst package from the current repository tree using makepkg.
#
# Flags:
#   --gtk (default)              Builds `sbx-command` (GTK4 frontend)
#   --kde                        Builds `sbx-command-kde` (Qt 6 / KDE Plasma 6 frontend)
#
# Environment variables:
#   PKG_VARIANT=gtk|kde          Alternate way to select package variant
#   VENDOR_DIR=/path/to/vendor   Reuse pre-vendored Cargo crates for offline builds
#
# Output:
#   Written to `dist/sbx-command[-kde]-*.pkg.tar.*`
# Note: `makepkg` refuses to execute as UID 0; invoke as an unprivileged user.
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
      echo "[ERROR] Unknown flag: $1" >&2
      exit 1
      ;;
  esac
done

if [[ "$VARIANT" == "kde" ]]; then
  PKG_NAME="sbx-command-kde"
  ARCH_DIR="$REPO_DIR/packaging/arch-kde"
  INSTALL_NAME="sbx-command-kde.install"
else
  PKG_NAME="sbx-command"
  ARCH_DIR="$REPO_DIR/packaging/arch"
  INSTALL_NAME="sbx-command.install"
fi

PKG_VER="0.6.1"
OUT_DIR="$REPO_DIR/dist"

if [[ "$(id -u)" -eq 0 ]]; then
  echo "[ERROR] makepkg cannot run as root. Run as a regular user (or via build-distros-docker.sh)."
  exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

SRC_STAGE="$STAGE/${PKG_NAME}-${PKG_VER}"
BUILD_DIR="$STAGE/pkgbuild"
mkdir -p "$SRC_STAGE" "$BUILD_DIR"

echo "[1/3] Staging Arch source tarball ($PKG_NAME)..."
cp -a \
  "$REPO_DIR/app" \
  "$REPO_DIR/configs" \
  "$REPO_DIR/kde" \
  "$REPO_DIR/kernel" \
  "$REPO_DIR/packaging" \
  "$REPO_DIR/scripts" \
  "$REPO_DIR/README.md" \
  "$REPO_DIR/LICENSE" \
  "$SRC_STAGE/"
rm -rf "$SRC_STAGE/app/target" "$SRC_STAGE/kde/build"

if [[ -n "${VENDOR_DIR:-}" && -d "${VENDOR_DIR}" ]]; then
  echo "      Including pre-vendored Cargo crates from $VENDOR_DIR"
  mkdir -p "$SRC_STAGE/.cargo"
  cp -a "$VENDOR_DIR" "$SRC_STAGE/vendor"
  cat > "$SRC_STAGE/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF
fi

tar -C "$STAGE" -czf "$BUILD_DIR/${PKG_NAME}-${PKG_VER}.tar.gz" "${PKG_NAME}-${PKG_VER}"
TAR_SHA="$(sha256sum "$BUILD_DIR/${PKG_NAME}-${PKG_VER}.tar.gz" | awk '{print $1}')"
cp "$ARCH_DIR/PKGBUILD" "$BUILD_DIR/PKGBUILD"
sed -i "s/^sha256sums=.*/sha256sums=('$TAR_SHA')/" "$BUILD_DIR/PKGBUILD"
cp "$ARCH_DIR/$INSTALL_NAME" "$BUILD_DIR/$INSTALL_NAME"

echo "[2/3] Running makepkg..."
(
  cd "$BUILD_DIR"
  PKGDEST="$BUILD_DIR/out"
  mkdir -p "$PKGDEST"
  export PKGDEST
  makepkg -f --noconfirm
)

echo "[3/3] Copying .pkg.tar.* into $OUT_DIR..."
mkdir -p "$OUT_DIR"
while IFS= read -r pkg_file; do
  cp -f "$pkg_file" "$OUT_DIR/"
  echo "[OK] Built package: $OUT_DIR/$(basename "$pkg_file")"
done < <(find "$BUILD_DIR/out" -type f -name '*.pkg.tar.*' | sort)
