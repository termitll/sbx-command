#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# stage-tree.sh
# Stages the unified DE-agnostic FHS filesystem layout for `sbx-command`
# (`Pure Rust + iced + ALSA`), shared by Debian/Ubuntu, RPM, and AppImage builds.
#
# Usage:
#   stage-tree.sh --root <DESTDIR> --bin <BINARY_PATH> [--no-doc]
#
# Staged locations under `<DESTDIR>`:
#   - `/usr/bin/sbx-command` & multi-call symlinks (`sbx-diagnose`, `-fix-sound`, `-extract-ae9`, `-install-dkms`)
#   - `/usr/share/applications/` & `/usr/share/icons/hicolor/scalable/apps/`
#   - `/etc/wireplumber/wireplumber.conf.d/51-ae7.conf`
#   - `/usr/share/sbx-command/{wireplumber,modprobe.d,kernel/{patches,dkms}}`
#   - `/usr/share/doc/sbx-command/README.md` & `/usr/share/licenses/sbx-command/LICENSE` (omitted when `--no-doc` is passed)
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

ROOT=""
BIN_SRC=""
INCLUDE_DOC=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --root)
      ROOT="$2"
      shift 2
      ;;
    --bin)
      BIN_SRC="$2"
      shift 2
      ;;
    --no-doc)
      INCLUDE_DOC=0
      shift
      ;;
    *)
      echo "[ERROR] Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

if [[ -z "$ROOT" || -z "$BIN_SRC" || ! -x "$BIN_SRC" ]]; then
  echo "[ERROR] Missing --root or executable --bin ($BIN_SRC)" >&2
  exit 1
fi

PKG_NAME="sbx-command"

install -d -m 0755 \
  "$ROOT/usr/bin" \
  "$ROOT/usr/share/applications" \
  "$ROOT/usr/share/icons/hicolor/scalable/apps" \
  "$ROOT/usr/share/$PKG_NAME/wireplumber" \
  "$ROOT/usr/share/$PKG_NAME/modprobe.d" \
  "$ROOT/usr/share/$PKG_NAME/kernel/patches" \
  "$ROOT/usr/share/$PKG_NAME/kernel/dkms" \
  "$ROOT/etc/wireplumber/wireplumber.conf.d"

install -m 0755 "$BIN_SRC" "$ROOT/usr/bin/$PKG_NAME"
strip --strip-unneeded "$ROOT/usr/bin/$PKG_NAME" 2>/dev/null || true

ln -sf "$PKG_NAME" "$ROOT/usr/bin/sbx-diagnose"
ln -sf "$PKG_NAME" "$ROOT/usr/bin/sbx-fix-sound"
ln -sf "$PKG_NAME" "$ROOT/usr/bin/sbx-extract-ae9"
ln -sf "$PKG_NAME" "$ROOT/usr/bin/sbx-install-dkms"

install -m 0644 "$REPO_DIR/packaging/sbx-command.desktop" \
  "$ROOT/usr/share/applications/${PKG_NAME}.desktop"
install -m 0644 "$REPO_DIR/packaging/sbx-command.svg" \
  "$ROOT/usr/share/icons/hicolor/scalable/apps/${PKG_NAME}.svg"

install -m 0644 "$REPO_DIR/configs/wireplumber/51-ae7.conf" \
  "$ROOT/usr/share/$PKG_NAME/wireplumber/51-ae7.conf"
install -m 0644 "$REPO_DIR/configs/wireplumber/52-ae9-no-capture.conf" \
  "$ROOT/usr/share/$PKG_NAME/wireplumber/52-ae9-no-capture.conf"
install -m 0644 "$REPO_DIR/configs/wireplumber/51-ae7.conf" \
  "$ROOT/etc/wireplumber/wireplumber.conf.d/51-ae7.conf"
install -m 0644 "$REPO_DIR/configs/modprobe.d/ae7-hda.conf" \
  "$ROOT/usr/share/$PKG_NAME/modprobe.d/ae7-hda.conf"

install -m 0644 "$REPO_DIR/kernel/patches/0001-ca0132-ae7-sbc-controls.patch" \
  "$ROOT/usr/share/$PKG_NAME/kernel/patches/0001-ca0132-ae7-sbc-controls.patch"
install -m 0644 "$REPO_DIR/kernel/dkms/Kbuild" "$ROOT/usr/share/$PKG_NAME/kernel/dkms/Kbuild"
install -m 0644 "$REPO_DIR/kernel/dkms/Makefile" "$ROOT/usr/share/$PKG_NAME/kernel/dkms/Makefile"
install -m 0644 "$REPO_DIR/kernel/dkms/dkms.conf" "$ROOT/usr/share/$PKG_NAME/kernel/dkms/dkms.conf"

if [[ "$INCLUDE_DOC" -eq 1 ]]; then
  install -d -m 0755 "$ROOT/usr/share/doc/$PKG_NAME" "$ROOT/usr/share/licenses/$PKG_NAME"
  install -m 0644 "$REPO_DIR/README.md" "$ROOT/usr/share/doc/$PKG_NAME/README.md"
  install -m 0644 "$REPO_DIR/LICENSE" "$ROOT/usr/share/licenses/$PKG_NAME/LICENSE"
fi
