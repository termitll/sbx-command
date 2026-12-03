#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-appimage.sh
# Builds portable AppImage packages based on `ubuntu:26.04` (`resolute`) for
# `sbx-command` (GTK4) and/or `sbx-command-kde` (Qt 6 / KDE Plasma 6) using
# vendored Cargo crates and official `AppImage/appimagetool`.
#
# Usage:
#   ./packaging/build-appimage.sh [--gtk|--kde|all]
#
# Output:
#   Writes `<pkg>-0.6.1-x86_64.AppImage` into `dist/` owned by the host UID:GID
#   and refreshes `dist/SHA256SUMS.txt`.
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$REPO_DIR/dist"
mkdir -p "$OUT_DIR"

TARGETS=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --gtk|gtk)
      TARGETS+=(gtk)
      shift
      ;;
    --kde|kde)
      TARGETS+=(kde)
      shift
      ;;
    all)
      TARGETS=(gtk kde)
      shift
      ;;
    *)
      echo "[ERROR] Unknown argument: $1 (use --gtk, --kde, or all)" >&2
      exit 1
      ;;
  esac
done

if [[ "${#TARGETS[@]}" -eq 0 ]]; then
  TARGETS=(gtk kde)
fi

BASE_IMAGE="${APPIMAGE_BASE_IMAGE:-ubuntu:26.04}"
APPIMAGETOOL_URL="${APPIMAGETOOL_URL:-https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage}"
PKG_VER="0.6.1"
HOST_UID="$(id -u)"
HOST_GID="$(id -g)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
VENDOR_DIR="$STAGE/vendor"
SRC_STAGE="$STAGE/repo"
TOOLS_DIR="$STAGE/tools"
mkdir -p "$SRC_STAGE/.cargo" "$TOOLS_DIR"

echo "[0] Vendoring Cargo dependencies cleanly from host cache..."
cargo vendor --manifest-path "$REPO_DIR/app/Cargo.toml" --locked "$VENDOR_DIR" >/dev/null 2>&1

tar -C "$REPO_DIR" \
  --exclude=app/target \
  --exclude=kde/build \
  -cf - app configs kde kernel packaging scripts README.md LICENSE \
  | tar -C "$SRC_STAGE" --warning=no-timestamp -xf -

chmod +x \
  "$SRC_STAGE/packaging/stage-tree.sh" \
  "$SRC_STAGE/packaging/appimage/AppRun" \
  "$SRC_STAGE/packaging/appimage/bundle-libs.py"

cat > "$SRC_STAGE/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "/work/vendor"
EOF

echo "[1] Fetching official appimagetool-x86_64.AppImage..."
curl -sfL --proto '=https' --tlsv1.2 "$APPIMAGETOOL_URL" -o "$TOOLS_DIR/appimagetool.AppImage"
chmod +x "$TOOLS_DIR/appimagetool.AppImage"
if [[ ! -s "$TOOLS_DIR/appimagetool.AppImage" ]]; then
  echo "[ERROR] Failed to download appimagetool" >&2
  exit 1
fi

TARGETS_STR="${TARGETS[*]}"
echo "=== Building AppImage ($TARGETS_STR) on $BASE_IMAGE ==="

docker run --rm \
  -v "$SRC_STAGE:/work/src-ro:ro" \
  -v "$VENDOR_DIR:/work/vendor:ro" \
  -v "$TOOLS_DIR:/work/tools:ro" \
  -v "$OUT_DIR:/work/out" \
  -e DEBIAN_FRONTEND=noninteractive \
  -e CARGO_HOME=/tmp/sbx-cargo \
  -e TARGETS_STR="$TARGETS_STR" \
  -e BASE_IMAGE="$BASE_IMAGE" \
  -e PKG_VER="$PKG_VER" \
  -e HOST_UID="$HOST_UID" \
  -e HOST_GID="$HOST_GID" \
  "$BASE_IMAGE" bash -euo pipefail -c '
    echo '\''Acquire::ForceIPv4 "true";'\'' > /etc/apt/apt.conf.d/99force-ipv4

    apt_update_safe() {
      if ! apt-get update -qq 2>/tmp/apt.err; then
        if grep -q "is not valid yet" /tmp/apt.err && ! grep -qvE "^(W:|E:|Err:|Get:|Hit:|Sub-process|Reading)" /tmp/apt.err; then
          echo '\''Acquire::Check-Date "false";'\'' > /etc/apt/apt.conf.d/99clock-skew
          apt-get update -qq
        else
          cat /tmp/apt.err >&2
          exit 1
        fi
      fi
    }

    # Pre-install curl cleanly first if absent so mirror latency check or appimagetool extraction runs smoothly.
    apt_update_safe
    apt-get install -y -qq --no-install-recommends curl ca-certificates >/dev/null
    if [[ -f /etc/apt/sources.list.d/ubuntu.sources ]]; then
      LAT="$(curl -sIo /dev/null -w "%{time_total}" --max-time 3 http://archive.ubuntu.com/ubuntu/ 2>/dev/null | tr "," "." || true)"
      if awk "BEGIN{exit !(${LAT:-9} > 2.5)}"; then
        sed -i "s|http://archive.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" /etc/apt/sources.list.d/ubuntu.sources
        apt_update_safe
      fi
    fi

    EXTRA_PKGS=()
    for v in $TARGETS_STR; do
      if [[ "$v" == "gtk" ]]; then
        EXTRA_PKGS+=(libgtk-4-dev librsvg2-common gsettings-desktop-schemas libglib2.0-bin libgdk-pixbuf2.0-bin adwaita-icon-theme)
      elif [[ "$v" == "kde" ]]; then
        EXTRA_PKGS+=(cmake libgl-dev qt6-base-dev qt6-wayland qt6-qpa-plugins libqt6svg6 qt6-image-formats-plugins breeze-icon-theme)
      fi
    done

    apt-get install -y -qq --no-install-recommends \
      build-essential pkg-config libasound2-dev rustc cargo \
      patchelf desktop-file-utils file python3 alsa-utils pciutils usbutils \
      librsvg2-bin hicolor-icon-theme "${EXTRA_PKGS[@]}" >/dev/null

    # Extract appimagetool inside container (avoids requiring host/container FUSE device).
    (cd /tmp && /work/tools/appimagetool.AppImage --appimage-extract >/dev/null)
    APPIMAGETOOL=/tmp/squashfs-root/AppRun

    cp -a /work/src-ro /tmp/repo
    mkdir -p "$CARGO_HOME"
    ln -sf /tmp/repo/.cargo/config.toml "$CARGO_HOME/config.toml"
    cd /tmp/repo
    export CARGO_TARGET_DIR=/tmp/cargo-target

    for variant in $TARGETS_STR; do
      echo "=== Building AppImage ($variant, $BASE_IMAGE) ==="
      appdir="/tmp/AppDir-$variant"
      rm -rf "$appdir"
      mkdir -p "$appdir/usr/bin" "$appdir/usr/lib"

      if [[ "$variant" == "kde" ]]; then
        pkg_name="sbx-command-kde"
        cargo build --manifest-path /tmp/repo/app/Cargo.toml --no-default-features --features kde-ffi --release --locked --offline
        cmake -S /tmp/repo/kde -B /tmp/kde-build \
          -DCMAKE_BUILD_TYPE=Release \
          -DSBX_CORE_LIB="$CARGO_TARGET_DIR/release/libsbx_core.a"
        cmake --build /tmp/kde-build -j"$(nproc)"
        bin_src="/tmp/kde-build/sbx-command-kde"
      else
        pkg_name="sbx-command"
        cargo build --manifest-path /tmp/repo/app/Cargo.toml --release --locked --offline
        bin_src="$CARGO_TARGET_DIR/release/sbx-command"
      fi

      /tmp/repo/packaging/stage-tree.sh --variant "$variant" --root "$appdir" --bin "$bin_src"
      install -m 0755 /tmp/repo/packaging/appimage/AppRun "$appdir/AppRun"

      # Include `speaker-test` & `lspci` fallbacks inside AppDir (linking host libc/libasound).
      for util in /usr/bin/speaker-test /usr/bin/lspci; do
        if [[ -x "$util" ]]; then
          install -m 0755 "$util" "$appdir/usr/bin/$(basename "$util")"
        fi
      done
      if [[ -f /usr/share/misc/pci.ids ]]; then
        install -d -m 0755 "$appdir/usr/share/misc"
        install -m 0644 /usr/share/misc/pci.ids "$appdir/usr/share/misc/pci.ids"
      fi
      if [[ -d /usr/share/alsa ]]; then
        cp -a /usr/share/alsa "$appdir/usr/share/"
      fi

      # Copy runtime assets & plugin trees per toolkit.
      if [[ "$variant" == "gtk" ]]; then
        if [[ -d /usr/share/glib-2.0/schemas ]]; then
          install -d -m 0755 "$appdir/usr/share/glib-2.0/schemas"
          cp -a /usr/share/glib-2.0/schemas/. "$appdir/usr/share/glib-2.0/schemas/"
          glib-compile-schemas "$appdir/usr/share/glib-2.0/schemas"
        fi
        pix_src="/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders"
        if [[ -d "$pix_src" ]]; then
          pix_dst="$appdir/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders"
          install -d -m 0755 "$pix_dst"
          cp -a "$pix_src"/*.so "$pix_dst/"
          GDK_PIXBUF_MODULEDIR="$pix_dst" /usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders \
            | sed "s|$appdir|__APPDIR__|g" \
            > "$appdir/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in"
        fi
      else
        qt_plugins="/usr/lib/x86_64-linux-gnu/qt6/plugins"
        install -d -m 0755 "$appdir/usr/lib/qt6/plugins"
        for sub in platforms wayland-decoration-client wayland-graphics-integration-client wayland-shell-integration xcbglintegrations imageformats iconengines; do
          if [[ -d "$qt_plugins/$sub" ]]; then
            cp -a "$qt_plugins/$sub" "$appdir/usr/lib/qt6/plugins/"
          fi
        done
      fi

      # Root desktop entry & 256x256 PNG icon required by appimagetool (.DirIcon must be PNG).
      sed -i \
        -e "s|^Exec=/usr/bin/|Exec=|" \
        -e "s|^Icon=.*|Icon=$pkg_name|" \
        "$appdir/usr/share/applications/${pkg_name}.desktop"
      ln -sf "usr/share/applications/${pkg_name}.desktop" "$appdir/${pkg_name}.desktop"
      rsvg-convert -w 256 -h 256 /tmp/repo/packaging/sbx-command.svg -o "$appdir/${pkg_name}.png"
      rm -f "$appdir/.DirIcon"

      python3 /tmp/repo/packaging/appimage/bundle-libs.py "$appdir"

      out_name="${pkg_name}-${PKG_VER}-x86_64.AppImage"
      ARCH=x86_64 "$APPIMAGETOOL" --no-appstream "$appdir" "/tmp/$out_name"
      chmod +x "/tmp/$out_name"
      cp -f "/tmp/$out_name" "/work/out/$out_name"
      chown "$HOST_UID:$HOST_GID" "/work/out/$out_name"
    done
  '

(
  cd "$OUT_DIR"
  shopt -s nullglob
  pkgs=(*.deb *.rpm *.pkg.tar.* *.snap *.AppImage)
  if [[ "${#pkgs[@]}" -gt 0 ]]; then
    sha256sum "${pkgs[@]}" > SHA256SUMS.txt
  fi
)

echo
echo "=== AppImage artifacts in $OUT_DIR ==="
ls -lh "$OUT_DIR"/*.AppImage
cat "$OUT_DIR/SHA256SUMS.txt"
