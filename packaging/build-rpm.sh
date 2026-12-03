#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-rpm.sh
# Builds an RPM package for Fedora or openSUSE from the current repository tree.
#
# Flags:
#   --gtk (default)              Builds `sbx-command` (GTK4 frontend)
#   --kde                        Builds `sbx-command-kde` (Qt 6 / KDE Plasma 6 frontend)
#
# Environment variables:
#   PKG_VARIANT=gtk|kde          Alternate way to select package variant
#   VENDOR_DIR=/path/to/vendor   Reuse pre-vendored Cargo crates for offline builds
#   DISTRO_TAG=.fc45             Override RPM Release distro tag (auto-detected from /etc/os-release if empty)
#
# Output:
#   Written to `dist/*.rpm` (excluding `.src.rpm` debug/source bundles)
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
  SPEC_FILE="$REPO_DIR/packaging/rpm/sbx-command-kde.spec"
else
  PKG_NAME="sbx-command"
  SPEC_FILE="$REPO_DIR/packaging/rpm/sbx-command.spec"
fi

PKG_VER="0.6.1"
OUT_DIR="$REPO_DIR/dist"

DISTRO_TAG="${DISTRO_TAG:-}"
if [[ -z "$DISTRO_TAG" && -r /etc/os-release ]]; then
  # shellcheck disable=SC1091
  source /etc/os-release
  case "${ID:-}" in
    fedora)
      DISTRO_TAG=".fc${VERSION_ID:-}"
      ;;
    opensuse-tumbleweed)
      DISTRO_TAG=".opensuse_tumbleweed"
      ;;
    opensuse-leap|opensuse*)
      DISTRO_TAG=".opensuse_leap${VERSION_ID:-}"
      ;;
  esac
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

RPMTOP="$STAGE/rpmbuild"
SRC_STAGE="$STAGE/${PKG_NAME}-${PKG_VER}"
mkdir -p "$RPMTOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS} "$SRC_STAGE"

echo "[1/3] Staging source tarball ($PKG_NAME)..."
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

tar -C "$STAGE" -czf "$RPMTOP/SOURCES/${PKG_NAME}-${PKG_VER}.tar.gz" "${PKG_NAME}-${PKG_VER}"
cp "$SPEC_FILE" "$RPMTOP/SPECS/${PKG_NAME}.spec"

echo "[2/3] Running rpmbuild..."
RPM_ARGS=(--define "_topdir $RPMTOP")
if [[ -n "$DISTRO_TAG" ]]; then
  RPM_ARGS+=(--define "distro_tag $DISTRO_TAG")
fi
rpmbuild "${RPM_ARGS[@]}" -bb "$RPMTOP/SPECS/${PKG_NAME}.spec"

echo "[3/3] Copying RPM into $OUT_DIR..."
mkdir -p "$OUT_DIR"
BUILT_RPMS=()
while IFS= read -r rpm_file; do
  cp -f "$rpm_file" "$OUT_DIR/"
  BUILT_RPMS+=("$OUT_DIR/$(basename "$rpm_file")")
done < <(find "$RPMTOP/RPMS" -type f -name '*.rpm' | sort)

for rpm_file in "${BUILT_RPMS[@]}"; do
  echo "[OK] Built package: $rpm_file"
  rpm -qip "$rpm_file"
done
