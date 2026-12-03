#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# Runtime environment wrapper for strict core26 Snap packages (`sbx-command` & `sbx-command-kde`).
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

export PATH="$SNAP/usr/sbin:$SNAP/usr/bin:$SNAP/sbin:$SNAP/bin${PATH:+:$PATH}"
export LD_LIBRARY_PATH="$SNAP/usr/lib/$ARCH_TRIPLET:$SNAP/usr/lib:$SNAP/lib/$ARCH_TRIPLET:$SNAP/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export XDG_DATA_DIRS="$SNAP/usr/share${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
export ALSA_CONFIG_DIR="$SNAP/usr/share/alsa"
export LIBGL_DRIVERS_PATH="$SNAP/usr/lib/$ARCH_TRIPLET/dri"

if [[ -d "$SNAP/etc/fonts" ]]; then
  export FONTCONFIG_PATH="$SNAP/etc/fonts"
  export FONTCONFIG_FILE="$SNAP/etc/fonts/fonts.conf"
fi

# GTK4 runtime environment (GSettings schemas, GdkPixbuf loaders)
if [[ -d "$SNAP/usr/share/glib-2.0/schemas" ]]; then
  export GSETTINGS_SCHEMA_DIR="$SNAP/usr/share/glib-2.0/schemas"
fi
PIXBUF_CACHE="$SNAP/usr/lib/$ARCH_TRIPLET/gdk-pixbuf-2.0/2.10.0/loaders.cache"
if [[ -f "$PIXBUF_CACHE" ]]; then
  export GDK_PIXBUF_MODULE_FILE="$PIXBUF_CACHE"
  export GDK_PIXBUF_MODULEDIR="$SNAP/usr/lib/$ARCH_TRIPLET/gdk-pixbuf-2.0/2.10.0/loaders"
fi

# Qt 6 runtime environment (QPA Wayland/XCB + image format plugins)
if [[ -d "$SNAP/usr/lib/$ARCH_TRIPLET/qt6/plugins" ]]; then
  export QT_PLUGIN_PATH="$SNAP/usr/lib/$ARCH_TRIPLET/qt6/plugins"
  export QT_QPA_PLATFORM="${QT_QPA_PLATFORM:-wayland;xcb}"
fi

# Keep settings.json and profiles.json writable inside strict confinement.
if [[ -n "${SNAP_USER_DATA:-}" ]]; then
  case "${XDG_CONFIG_HOME:-}" in
    "$SNAP_USER_DATA"*|"${SNAP_USER_COMMON:-}"*)
      ;;
    *)
      export XDG_CONFIG_HOME="$SNAP_USER_DATA/.config"
      ;;
  esac
  mkdir -p "$XDG_CONFIG_HOME"
fi

exec "$SNAP/$TARGET_REL" "$@"
