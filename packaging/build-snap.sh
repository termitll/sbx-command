#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-snap.sh
# Builds strict core24 `.snap` packages for `sbx-command` (GTK4) and/or
# `sbx-command-kde` (Qt 6 / KDE Plasma 6) inside a single ephemeral
# `ghcr.io/canonical/snapcraft:8_core24` container using vendored Cargo crates.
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

SNAPCRAFT_IMAGE="${SNAPCRAFT_IMAGE:-ghcr.io/canonical/snapcraft:8_core24}"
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
echo "=== Building core24 snaps ($TARGETS_STR) via $SNAPCRAFT_IMAGE ==="

docker run --rm \
  --entrypoint bash \
  -v "$SRC_STAGE:/work/src-ro:ro" \
  -v "$VENDOR_DIR:/work/vendor:ro" \
  -v "$OUT_DIR:/work/out" \
  -e DEBIAN_FRONTEND=noninteractive \
  -e RUSTUP_HOME=/tmp/sbx-rustup \
  -e CARGO_HOME=/tmp/sbx-cargo \
  -e TARGETS_STR="$TARGETS_STR" \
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
    apt-get update -qq

    for variant in $TARGETS_STR; do
      echo "=== Packing core24 snap ($variant) ==="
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
  pkgs=(*.deb *.rpm *.pkg.tar.* *.snap)
  if [[ "${#pkgs[@]}" -gt 0 ]]; then
    sha256sum "${pkgs[@]}" > SHA256SUMS.txt
  fi
)

echo
echo "=== Snap artifacts in $OUT_DIR ==="
ls -lh "$OUT_DIR"/*.snap
cat "$OUT_DIR/SHA256SUMS.txt"
