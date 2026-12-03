#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-snap.sh
# Builds Ubuntu 26.04 LTS (core26) classic `.snap` packages for `sbx-command`
# (GTK4) and/or `sbx-command-kde` (Qt 6 / KDE Plasma 6) inside a single
# ephemeral `ghcr.io/canonical/snapcraft:9_core26` container upgraded to
# `snapcraft 9.3.0` using vendored Cargo crates.
#
# Usage:
#   ./packaging/build-snap.sh [--gtk|--kde|all]
#
# Output:
#   Writes `.snap` packages to `dist/` owned by the calling host UID:GID and
#   refreshes `dist/SHA256SUMS.txt`.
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

SNAPCRAFT_IMAGE="${SNAPCRAFT_IMAGE:-ghcr.io/canonical/snapcraft:9_core26}"
SNAPCRAFT_TAG="${SNAPCRAFT_TAG:-9.3.0}"
HOST_UID="$(id -u)"
HOST_GID="$(id -g)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
VENDOR_DIR="$STAGE/vendor"
SRC_STAGE="$STAGE/repo"

echo "[0] Vendoring Cargo dependencies cleanly from host cache..."
cargo vendor --manifest-path "$REPO_DIR/app/Cargo.toml" --locked "$VENDOR_DIR" >/dev/null 2>&1

mkdir -p "$SRC_STAGE/.cargo"
tar -C "$REPO_DIR" \
  --exclude=app/target \
  --exclude=kde/build \
  -cf - app configs kde kernel packaging scripts README.md LICENSE \
  | tar -C "$SRC_STAGE" -xf -

chmod +x "$SRC_STAGE/packaging/stage-tree.sh" "$SRC_STAGE/packaging/snap/launcher.sh"

cat > "$SRC_STAGE/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "/work/vendor"
EOF

TARGETS_STR="${TARGETS[*]}"
echo "=== Building core26 snaps ($TARGETS_STR) via $SNAPCRAFT_IMAGE + snapcraft $SNAPCRAFT_TAG ==="

docker run --rm \
  --entrypoint bash \
  -v "$SRC_STAGE:/work/src-ro:ro" \
  -v "$VENDOR_DIR:/work/vendor:ro" \
  -v "$OUT_DIR:/work/out" \
  -e DEBIAN_FRONTEND=noninteractive \
  -e CARGO_HOME=/tmp/sbx-cargo \
  -e TARGETS_STR="$TARGETS_STR" \
  -e SNAPCRAFT_TAG="$SNAPCRAFT_TAG" \
  -e HOST_UID="$HOST_UID" \
  -e HOST_GID="$HOST_GID" \
  "$SNAPCRAFT_IMAGE" -euo pipefail -c '
    export PATH="$PATH:/usr/libexec/snapcraft"
    echo '\''Acquire::ForceIPv4 "true";'\'' > /etc/apt/apt.conf.d/99force-ipv4
    rm -f /etc/apt/apt.conf.d/docker-clean
    if [[ -f /etc/apt/sources.list.d/ubuntu.sources ]]; then
      if ! python3 -c "import urllib.request; urllib.request.urlopen(\"http://archive.ubuntu.com/ubuntu/\", timeout=3)" >/dev/null 2>&1; then
        sed -i "s|http://archive.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" /etc/apt/sources.list.d/ubuntu.sources
      fi
    fi
    if ! apt-get update -qq 2>/tmp/apt.err; then
      if grep -q "is not valid yet" /tmp/apt.err && ! grep -qvE "^(W:|E:|Err:|Get:|Hit:|Sub-process|Reading)" /tmp/apt.err; then
        echo "[!] Host clock lags Ubuntu InRelease timestamp; enabling Acquire::Check-Date=false while keeping OpenPGP/SHA-256 verification..."
        echo '\''Acquire::Check-Date "false";'\'' > /etc/apt/apt.conf.d/99clock-skew
        apt-get update -qq
      else
        cat /tmp/apt.err >&2
        exit 1
      fi
    fi

    # Canonical'\''s snapcraft:9_core26 image ships an unowned patchelf 0.9 binary that overwrites
    # PT_NOTE bytes (e.g. libLLVM.so.22.1) when adding PT_LOAD segments, causing Mesa libgallium
    # `build_id_find_nhdr_for_addr` to segfault at GTK4/EGL startup. Replace it with Ubuntu 26.04'\''s patchelf.
    PATCHELF_VER="$(patchelf --version 2>/dev/null | awk "{print \$2}" || true)"
    if [[ -z "$PATCHELF_VER" ]] || dpkg --compare-versions "$PATCHELF_VER" lt 0.14; then
      echo "=== Replacing patchelf (${PATCHELF_VER:-missing}) with Ubuntu 26.04 patchelf ==="
      apt-get install -y -qq --no-install-recommends patchelf >/dev/null
    fi
    patchelf --version

    CUR_VER="$(snapcraft --version | awk "{print \$2}")"
    if [[ "$CUR_VER" != "$SNAPCRAFT_TAG" ]]; then
      echo "=== Upgrading Snapcraft ($CUR_VER -> $SNAPCRAFT_TAG) ==="
      apt-get install -y -qq --no-install-recommends python3-pip git ca-certificates >/dev/null
      python3 -m pip install --break-system-packages --quiet --upgrade \
        craft-cli craft-parts craft-application craft-providers click
      python3 -m pip install --break-system-packages --quiet --no-deps --force-reinstall \
        "git+https://github.com/canonical/snapcraft.git@${SNAPCRAFT_TAG}"
    fi
    snapcraft --version

    for variant in $TARGETS_STR; do
      echo "=== Packing core26 snap ($variant) ==="
      work="/tmp/snap-work-$variant"
      rm -rf "$work"
      cp -a /work/src-ro "$work"
      mkdir -p "$work/snap"
      cp -f "$work/packaging/snap/$variant/snapcraft.yaml" "$work/snap/snapcraft.yaml"

      (cd "$work" && snapcraft pack --destructive-mode -v)

      shopt -s nullglob
      snaps=("$work"/*.snap)
      if [[ "${#snaps[@]}" -eq 0 ]]; then
        echo "[ERROR] No .snap output generated for $variant" >&2
        exit 1
      fi
      for f in "${snaps[@]}"; do
        dest="/work/out/$(basename "$f")"
        cp -f "$f" "$dest"
        chown "$HOST_UID:$HOST_GID" "$dest"
      done
      rm -rf "$work"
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
echo "=== Snap artifacts in $OUT_DIR ==="
ls -lh "$OUT_DIR"/*.snap
cat "$OUT_DIR/SHA256SUMS.txt"
