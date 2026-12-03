#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# stage-tree.sh
# Stages the installed FHS filesystem layout for either GTK4 (`sbx-command`) or
# KDE (`sbx-command-kde`), shared by Debian/Ubuntu, RPM, and Arch packaging recipes.
#
# Usage:
#   stage-tree.sh --variant gtk|kde --root <DESTDIR> --bin <BINARY_PATH> [--no-doc]
#
# Staged locations under `<DESTDIR>`:
#   - `/usr/bin/{PKG_NAME}` & helper symlinks (`{CMD_PREFIX}-diagnose`, `-fix-sound`, `-extract-ae9`)
#   - `/usr/lib/{PKG_NAME}/` helper shell scripts
#   - `/usr/share/applications/` & `/usr/share/icons/hicolor/scalable/apps/`
#   - `/etc/wireplumber/wireplumber.conf.d/` (`51-ae7.conf` for GTK, `52-ae7-kde.conf` for KDE)
#   - `/usr/share/{PKG_NAME}/kernel/{patches,dkms}` & modprobe templates
#   - `/usr/share/doc/{PKG_NAME}/README.md` (omitted when `--no-doc` is passed)
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

VARIANT="gtk"
ROOT=""
BIN_SRC=""
INCLUDE_DOC=1

while [[ $# -gt 0 ]]; do
  case "$1" in
    --variant)
      VARIANT="$2"
      shift 2
      ;;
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

case "$VARIANT" in
  gtk)
    PKG_NAME="sbx-command"
    CMD_PREFIX="sbx"
    WP_ETC_NAME="51-ae7.conf"
    DESKTOP_FILE="$REPO_DIR/packaging/sbx-command.desktop"
    ;;
  kde)
    PKG_NAME="sbx-command-kde"
    CMD_PREFIX="sbx-kde"
    WP_ETC_NAME="52-ae7-kde.conf"
    DESKTOP_FILE="$REPO_DIR/packaging/sbx-command-kde.desktop"
    ;;
  *)
    echo "[ERROR] Unsupported variant: $VARIANT" >&2
    exit 1
    ;;
esac

install -d -m 0755 \
  "$ROOT/usr/bin" \
  "$ROOT/usr/lib/$PKG_NAME" \
  "$ROOT/usr/share/applications" \
  "$ROOT/usr/share/icons/hicolor/scalable/apps" \
  "$ROOT/usr/share/$PKG_NAME/wireplumber" \
  "$ROOT/usr/share/$PKG_NAME/modprobe.d" \
  "$ROOT/usr/share/$PKG_NAME/kernel/patches" \
  "$ROOT/usr/share/$PKG_NAME/kernel/dkms" \
  "$ROOT/etc/wireplumber/wireplumber.conf.d"

install -m 0755 "$BIN_SRC" "$ROOT/usr/bin/$PKG_NAME"
strip --strip-unneeded "$ROOT/usr/bin/$PKG_NAME" 2>/dev/null || true

install -m 0755 "$REPO_DIR/scripts/diagnose-ae7.sh" "$ROOT/usr/lib/$PKG_NAME/diagnose-ae7.sh"
install -m 0755 "$REPO_DIR/scripts/fix-sound-now.sh" "$ROOT/usr/lib/$PKG_NAME/fix-sound-now.sh"
install -m 0755 "$REPO_DIR/scripts/extract-ae9-overlay.sh" "$ROOT/usr/lib/$PKG_NAME/extract-ae9-overlay.sh"
ln -sf "../lib/$PKG_NAME/diagnose-ae7.sh" "$ROOT/usr/bin/${CMD_PREFIX}-diagnose"
ln -sf "../lib/$PKG_NAME/fix-sound-now.sh" "$ROOT/usr/bin/${CMD_PREFIX}-fix-sound"
ln -sf "../lib/$PKG_NAME/extract-ae9-overlay.sh" "$ROOT/usr/bin/${CMD_PREFIX}-extract-ae9"

install -m 0644 "$DESKTOP_FILE" "$ROOT/usr/share/applications/${PKG_NAME}.desktop"
install -m 0644 "$REPO_DIR/packaging/sbx-command.svg" \
  "$ROOT/usr/share/icons/hicolor/scalable/apps/${PKG_NAME}.svg"

install -m 0644 "$REPO_DIR/configs/wireplumber/51-ae7.conf" \
  "$ROOT/usr/share/$PKG_NAME/wireplumber/51-ae7.conf"
install -m 0644 "$REPO_DIR/configs/wireplumber/52-ae9-no-capture.conf" \
  "$ROOT/usr/share/$PKG_NAME/wireplumber/52-ae9-no-capture.conf"
install -m 0644 "$REPO_DIR/configs/wireplumber/51-ae7.conf" \
  "$ROOT/etc/wireplumber/wireplumber.conf.d/${WP_ETC_NAME}"
install -m 0644 "$REPO_DIR/configs/modprobe.d/ae7-hda.conf" \
  "$ROOT/usr/share/$PKG_NAME/modprobe.d/ae7-hda.conf"

install -m 0644 "$REPO_DIR/kernel/patches/0001-ca0132-ae7-sbc-controls.patch" \
  "$ROOT/usr/share/$PKG_NAME/kernel/patches/0001-ca0132-ae7-sbc-controls.patch"
install -m 0644 "$REPO_DIR/kernel/dkms/Kbuild" "$ROOT/usr/share/$PKG_NAME/kernel/dkms/Kbuild"
install -m 0644 "$REPO_DIR/kernel/dkms/Makefile" "$ROOT/usr/share/$PKG_NAME/kernel/dkms/Makefile"
install -m 0644 "$REPO_DIR/kernel/dkms/dkms.conf" "$ROOT/usr/share/$PKG_NAME/kernel/dkms/dkms.conf"
install -m 0755 "$REPO_DIR/kernel/dkms/install-ae7-dkms.sh" \
  "$ROOT/usr/share/$PKG_NAME/kernel/dkms/install-ae7-dkms.sh"
ln -sf "../share/$PKG_NAME/kernel/dkms/install-ae7-dkms.sh" \
  "$ROOT/usr/bin/${CMD_PREFIX}-install-dkms"

if [[ "$INCLUDE_DOC" -eq 1 ]]; then
  install -d -m 0755 "$ROOT/usr/share/doc/$PKG_NAME" "$ROOT/usr/share/licenses/$PKG_NAME"
  install -m 0644 "$REPO_DIR/README.md" "$ROOT/usr/share/doc/$PKG_NAME/README.md"
  install -m 0644 "$REPO_DIR/LICENSE" "$ROOT/usr/share/licenses/$PKG_NAME/LICENSE"
fi
