#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-appimage.sh
# Builds a universal DE-agnostic portable AppImage for `sbx-command`
# (Pure Rust + iced + ALSA, zero GTK4/Qt6 runtime deps) using vendored Cargo
# crates and official `AppImage/appimagetool`.
#
# Usage:
#   ./packaging/build-appimage.sh
#
# Output:
#   Writes `sbx-command-0.7.0-x86-64.AppImage` into `dist/` owned by host UID:GID
#   and refreshes `dist/SHA256SUMS.txt`.
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$REPO_DIR/dist"
mkdir -p "$OUT_DIR"

BASE_IMAGE="${APPIMAGE_BASE_IMAGE:-ubuntu:24.04}"
APPIMAGETOOL_URL="${APPIMAGETOOL_URL:-https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage}"
PKG_VER="0.7.0"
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
  -cf - app configs kernel packaging README.md LICENSE \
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

echo "=== Building unified AppImage (sbx-command, x86-64) ==="

docker run --rm \
  -v "$SRC_STAGE:/work/src-ro:ro" \
  -v "$VENDOR_DIR:/work/vendor:ro" \
  -v "$TOOLS_DIR:/work/tools:ro" \
  -v "$OUT_DIR:/work/out" \
  -e DEBIAN_FRONTEND=noninteractive \
  -e CARGO_HOME=/tmp/sbx-cargo \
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

    # Pre-install curl cleanly first if absent so mirror bandwidth check runs smoothly.
    apt_update_safe
    apt-get install -y -qq --no-install-recommends curl ca-certificates >/dev/null
    if [[ -f /etc/apt/sources.list.d/ubuntu.sources ]]; then
      SPD="$(curl -r 0-524287 -sL --max-time 3 -o /dev/null -w "%{speed_download}" http://archive.ubuntu.com/ubuntu/ls-lR.gz 2>/dev/null | cut -d. -f1 || echo 0)"
      if [[ "${SPD:-0}" -lt 400000 ]]; then
        echo "[!] Ubuntu archive slow (${SPD:-0} B/s); switching apt sources to mirror.yandex.ru/ubuntu..."
        sed -i \
          -e "s|http://archive.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" \
          -e "s|http://security.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" \
          /etc/apt/sources.list.d/ubuntu.sources
        apt_update_safe
      fi
    fi

    apt-get install -y -qq --no-install-recommends \
      build-essential pkg-config libasound2-dev rustup \
      patchelf desktop-file-utils file python3 alsa-utils pciutils usbutils \
      librsvg2-bin hicolor-icon-theme >/dev/null

    export RUSTUP_HOME=/tmp/rustup
    mkdir -p "$RUSTUP_HOME"
    rustup toolchain install stable --profile minimal --no-self-update >/dev/null
    rustup default stable >/dev/null

    # Extract appimagetool inside container (avoids requiring host/container FUSE device).
    (cd /tmp && /work/tools/appimagetool.AppImage --appimage-extract >/dev/null)
    APPIMAGETOOL=/tmp/squashfs-root/AppRun

    cp -a /work/src-ro /tmp/repo
    mkdir -p "$CARGO_HOME"
    ln -sf /tmp/repo/.cargo/config.toml "$CARGO_HOME/config.toml"
    cd /tmp/repo
    export CARGO_TARGET_DIR=/tmp/cargo-target

    echo "=== Building AppImage (sbx-command) ==="
    pkg_name="sbx-command"
    appdir="/tmp/AppDir"
    rm -rf "$appdir"
    mkdir -p "$appdir/usr/bin" "$appdir/usr/lib"

    cargo build --manifest-path /tmp/repo/app/Cargo.toml --release --locked --offline
    bin_src="$CARGO_TARGET_DIR/release/sbx-command"

    /tmp/repo/packaging/stage-tree.sh --root "$appdir" --bin "$bin_src"
    install -m 0755 /tmp/repo/packaging/appimage/AppRun "$appdir/AppRun"

    # Include `speaker-test` & `lspci` fallbacks inside AppDir.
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

    # Root desktop entry & 256x256 PNG icon required by appimagetool.
    sed -i \
      -e "s|^Exec=/usr/bin/|Exec=|" \
      -e "s|^Icon=.*|Icon=$pkg_name|" \
      "$appdir/usr/share/applications/${pkg_name}.desktop"
    ln -sf "usr/share/applications/${pkg_name}.desktop" "$appdir/${pkg_name}.desktop"
    rsvg-convert -w 256 -h 256 /tmp/repo/packaging/sbx-command.svg -o "$appdir/${pkg_name}.png"
    rm -f "$appdir/.DirIcon"

    python3 /tmp/repo/packaging/appimage/bundle-libs.py "$appdir"

    out_name="${pkg_name}-${PKG_VER}-x86-64.AppImage"
    ARCH=x86_64 "$APPIMAGETOOL" --no-appstream "$appdir" "/tmp/$out_name"
    chmod +x "/tmp/$out_name"
    cp -f "/tmp/$out_name" "/work/out/$out_name"
    chown "$HOST_UID:$HOST_GID" "/work/out/$out_name"
  '

(
  cd "$OUT_DIR"
  shopt -s nullglob
  pkgs=(*.deb *.rpm *.pkg.tar.* *.AppImage)
  if [[ "${#pkgs[@]}" -gt 0 ]]; then
    sha256sum "${pkgs[@]}" > SHA256SUMS.txt
  fi
)

echo
echo "=== AppImage artifacts in $OUT_DIR ==="
ls -lh "$OUT_DIR"/*.AppImage
cat "$OUT_DIR/SHA256SUMS.txt"
