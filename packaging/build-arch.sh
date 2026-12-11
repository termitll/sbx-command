#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-arch.sh
# Builds a unified DE-agnostic `.pkg.tar.zst` package (`sbx-command`, pure Rust + iced)
# from the current repository tree using `makepkg`.
#
# Environment variables:
#   VENDOR_DIR=/path/to/vendor   Reuse pre-vendored Cargo crates for offline builds
#
# Output:
#   Written to `dist/sbx-command-0.7.0-1-x86-64.pkg.tar.zst`
# Note: `makepkg` refuses to execute as UID 0; invoke as an unprivileged user.
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

PKG_NAME="sbx-command"
PKG_VER="0.7.0"
PKG_REL="1"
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

echo "[1/3] Staging package source tarball ($PKG_NAME)..."
cp -a \
  "$REPO_DIR/app" \
  "$REPO_DIR/configs" \
  "$REPO_DIR/kernel" \
  "$REPO_DIR/packaging" \
  "$REPO_DIR/README.md" \
  "$REPO_DIR/LICENSE" \
  "$SRC_STAGE/"
rm -rf "$SRC_STAGE/app/target"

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
cp "$REPO_DIR/packaging/arch/PKGBUILD" "$BUILD_DIR/PKGBUILD"
sed -i "s/^sha256sums=.*/sha256sums=('$TAR_SHA')/" "$BUILD_DIR/PKGBUILD"
cp "$REPO_DIR/packaging/arch/sbx-command.install" "$BUILD_DIR/sbx-command.install"

echo "[2/3] Running makepkg..."
(
  cd "$BUILD_DIR"
  PKGDEST="$BUILD_DIR/out"
  mkdir -p "$PKGDEST"
  export PKGDEST
  makepkg -f --noconfirm
)

echo "[3/3] Copying .pkg.tar.zst into $OUT_DIR..."
mkdir -p "$OUT_DIR"
while IFS= read -r pkg_file; do
  out_pkg="$OUT_DIR/${PKG_NAME}-${PKG_VER}-${PKG_REL}-x86-64.pkg.tar.zst"
  cp -f "$pkg_file" "$out_pkg"
  echo "[OK] Built package: $out_pkg"
done < <(find "$BUILD_DIR/out" -type f -name '*.pkg.tar.*' | sort)
