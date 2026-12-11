#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-rpm.sh
# Builds a single universal DE-agnostic `.rpm` package for `sbx-command`
# (Pure Rust + iced + ALSA, zero GTK4 or Qt6 dependencies).
#
# Environment variables:
#   VENDOR_DIR=/path/to/vendor   Reuse pre-vendored Cargo crates for offline builds
#
# Output:
#   Written to `dist/sbx-command-<ver>-1.x86-64.rpm`
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

PKG_NAME="sbx-command"
SPEC_FILE="$REPO_DIR/packaging/rpm/sbx-command.spec"
PKG_VER="0.7.0"
PKG_REL="1"
OUT_DIR="$REPO_DIR/dist"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

RPMTOP="$STAGE/rpmbuild"
SRC_STAGE="$STAGE/${PKG_NAME}-${PKG_VER}"
mkdir -p "$RPMTOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS} "$SRC_STAGE"

echo "[1/3] Staging source tarball ($PKG_NAME)..."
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

tar -C "$STAGE" -czf "$RPMTOP/SOURCES/${PKG_NAME}-${PKG_VER}.tar.gz" "${PKG_NAME}-${PKG_VER}"
cp "$SPEC_FILE" "$RPMTOP/SPECS/${PKG_NAME}.spec"

echo "[2/3] Running rpmbuild..."
rpmbuild --define "_topdir $RPMTOP" -bb "$RPMTOP/SPECS/${PKG_NAME}.spec"

echo "[3/3] Copying RPM into $OUT_DIR..."
mkdir -p "$OUT_DIR"
BUILT_RPMS=()
while IFS= read -r rpm_file; do
  out_rpm="$OUT_DIR/${PKG_NAME}-${PKG_VER}-${PKG_REL}.x86-64.rpm"
  cp -f "$rpm_file" "$out_rpm"
  BUILT_RPMS+=("$out_rpm")
done < <(find "$RPMTOP/RPMS" -type f -name '*.rpm' | sort)

for rpm_file in "${BUILT_RPMS[@]}"; do
  echo "[OK] Built package: $rpm_file"
  rpm -qip "$rpm_file"
done
