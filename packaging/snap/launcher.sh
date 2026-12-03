#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# Runtime environment wrapper for classic core26 Snap packages (`sbx-command` & `sbx-command-kde`).
# Classic binaries rely on Snapcraft's patchelf RPATH/PT_INTERP so `LD_LIBRARY_PATH` is NOT exported
# globally (avoiding ABI conflicts when invoking host utilities such as `systemctl`, `journalctl`, or `dkms`).
if [[ $# -lt 1 ]]; then
  echo "Usage: sbx-snap-launch <snap-relative-binary> [args...]" >&2
  exit 1
fi

TARGET_REL="$1"
shift

ARCH_TRIPLET="x86_64-linux-gnu"
if [[ -d "$SNAP/usr/lib/aarch64-linux-gnu" && ! -d "$SNAP/usr/lib/x86_64-linux-gnu" ]]; then
  ARCH_TRIPLET="aarch64-linux-gnu"
fi

# Prefer host tools when present, falling back to tools bundled inside $SNAP (`speaker-test`, `lspci`, `lsusb`).
export PATH="${PATH:+$PATH:}$SNAP/usr/sbin:$SNAP/usr/bin:$SNAP/sbin:$SNAP/bin"
export XDG_DATA_DIRS="${XDG_DATA_DIRS:-/usr/local/share:/usr/share}:$SNAP/usr/share"

if [[ -z "${ALSA_CONFIG_DIR:-}" && ! -f /usr/share/alsa/alsa.conf && -d "$SNAP/usr/share/alsa" ]]; then
  export ALSA_CONFIG_DIR="$SNAP/usr/share/alsa"
fi
if [[ -z "${FONTCONFIG_PATH:-}" && ! -f /etc/fonts/fonts.conf && -d "$SNAP/etc/fonts" ]]; then
  export FONTCONFIG_PATH="$SNAP/etc/fonts"
  export FONTCONFIG_FILE="$SNAP/etc/fonts/fonts.conf"
fi
if [[ -z "${LIBGL_DRIVERS_PATH:-}" && -d "$SNAP/usr/lib/$ARCH_TRIPLET/dri" ]]; then
  export LIBGL_DRIVERS_PATH="$SNAP/usr/lib/$ARCH_TRIPLET/dri"
fi

# GTK4 runtime environment (GSettings schemas + per-user expanded GdkPixbuf loaders cache)
if [[ -d "$SNAP/usr/share/glib-2.0/schemas" ]]; then
  export GSETTINGS_SCHEMA_DIR="$SNAP/usr/share/glib-2.0/schemas${GSETTINGS_SCHEMA_DIR:+:$GSETTINGS_SCHEMA_DIR}"
fi
PIXBUF_TEMPLATE="$SNAP/usr/lib/$ARCH_TRIPLET/gdk-pixbuf-2.0/2.10.0/loaders.cache.in"
if [[ -f "$PIXBUF_TEMPLATE" ]]; then
  CACHE_DIR="${XDG_CACHE_HOME:-${HOME:-/tmp}/.cache}/sbx-command"
  mkdir -p "$CACHE_DIR"
  PIXBUF_CACHE="$CACHE_DIR/gdk-pixbuf-loaders-${SNAP_REVISION:-dev}.cache"
  if [[ ! -f "$PIXBUF_CACHE" ]]; then
    sed "s|__SNAP__|$SNAP|g" "$PIXBUF_TEMPLATE" > "${PIXBUF_CACHE}.tmp.$$"
    mv -f "${PIXBUF_CACHE}.tmp.$$" "$PIXBUF_CACHE"
  fi
  export GDK_PIXBUF_MODULE_FILE="$PIXBUF_CACHE"
  export GDK_PIXBUF_MODULEDIR="$SNAP/usr/lib/$ARCH_TRIPLET/gdk-pixbuf-2.0/2.10.0/loaders"
fi

# Qt 6 runtime environment (bundled QPA plugins matched to snapped Qt 6 libraries)
if [[ -d "$SNAP/usr/lib/$ARCH_TRIPLET/qt6/plugins" ]]; then
  export QT_PLUGIN_PATH="$SNAP/usr/lib/$ARCH_TRIPLET/qt6/plugins"
  export QT_QPA_PLATFORM="${QT_QPA_PLATFORM:-wayland;xcb}"
fi

exec "$SNAP/$TARGET_REL" "$@"
