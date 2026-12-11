#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
set -euo pipefail

# ==============================================================================
# build-distros-docker.sh
# Builds one clean universal DE-agnostic (`Pure Rust + iced`) `x86-64` package per format
# inside reproducible Docker containers using vendored Cargo crates from the host cache:
#   - `.deb`         (`sbx-command_0.7.0-1_x86-64.deb`, glibc >= 2.39)
#   - `.rpm`         (`sbx-command-0.7.0-1.x86-64.rpm`, glibc >= 2.39)
#   - `.pkg.tar.zst` (`sbx-command-0.7.0-1-x86-64.pkg.tar.zst`)
#   - `.AppImage`    (`sbx-command-0.7.0-x86-64.AppImage`, glibc >= 2.39)
#
# Usage:
#   ./packaging/build-distros-docker.sh [all|deb rpm arch appimage]
#
# Output:
#   Writes artifacts into `dist/` owned by the calling host UID:GID and refreshes
#   `dist/SHA256SUMS.txt` across all 4 formats.
# ==============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$REPO_DIR/dist"
mkdir -p "$OUT_DIR"

TARGETS=("$@")
if [[ "${#TARGETS[@]}" -eq 0 || "${TARGETS[0]}" == "all" ]]; then
  TARGETS=(deb rpm arch appimage)
fi

HOST_UID="$(id -u)"
HOST_GID="$(id -g)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
VENDOR_DIR="$STAGE/vendor"
SRC_COPY="$STAGE/repo"

echo "[0] Vendoring Cargo dependencies cleanly from host cache..."
cargo vendor --manifest-path "$REPO_DIR/app/Cargo.toml" --locked "$VENDOR_DIR" >/dev/null 2>&1
mkdir -p "$SRC_COPY"
# Stage source tree via tar --exclude so multi-gigabyte target/ never fills tmpfs /tmp.
tar -C "$REPO_DIR" \
  --exclude=app/target \
  -cf - app configs kernel packaging README.md LICENSE \
  | tar -C "$SRC_COPY" -xf -

chmod +x \
  "$SRC_COPY/packaging/stage-tree.sh" \
  "$SRC_COPY/packaging/build-deb.sh" \
  "$SRC_COPY/packaging/build-rpm.sh" \
  "$SRC_COPY/packaging/build-arch.sh"

mkdir -p "$SRC_COPY/.cargo"
cat > "$SRC_COPY/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "/work/vendor"
EOF

# Builds the single universal .deb (glibc >= 2.39 for broad APT compatibility).
build_deb() {
  echo "=== Building universal .deb (x86-64) ==="
  docker run --rm \
    -v "$SRC_COPY:/work/repo" \
    -v "$VENDOR_DIR:/work/vendor:ro" \
    -v "$OUT_DIR:/work/out" \
    -e DEBIAN_FRONTEND=noninteractive \
    ubuntu:24.04 bash -euo pipefail -c '
      echo '\''Acquire::ForceIPv4 "true";'\'' > /etc/apt/apt.conf.d/99force-ipv4
      apt_update_safe() {
        if ! apt-get update -qq 2>/tmp/apt.err; then
          if [[ -f /etc/apt/sources.list.d/debian.sources ]] && grep -q "Not live until" /tmp/apt.err && ! grep -qvE "^(W:|E:|Err:|Get:|Hit:|Sub-process|Reading)" /tmp/apt.err; then
            echo "[!] Host clock lags Debian updates/security OpenPGP signature creation time; using OpenPGP-signed stable suite only..."
            awk -v RS= '\''!/debian-security/{gsub(/Suites: stable stable-updates/, "Suites: stable"); printf "%s\n\n", $0}'\'' /etc/apt/sources.list.d/debian.sources > /tmp/debian.sources
            mv /tmp/debian.sources /etc/apt/sources.list.d/debian.sources
            apt-get update -qq
          elif grep -q "is not valid yet" /tmp/apt.err && ! grep -qvE "^(W:|E:|Err:|Get:|Hit:|Sub-process|Reading)" /tmp/apt.err; then
            echo "[!] Host clock lags Ubuntu InRelease timestamp; enabling Acquire::Check-Date=false while keeping OpenPGP/SHA-256 verification..."
            echo '\''Acquire::Check-Date "false";'\'' > /etc/apt/apt.conf.d/99clock-skew
            apt-get update -qq
          else
            cat /tmp/apt.err >&2
            exit 1
          fi
        fi
      }
      apt_update_safe
      COMMON_PKGS=(build-essential pkg-config libasound2-dev dpkg-dev fakeroot file alsa-utils pciutils)
      RUST_PKGS=(rustup ca-certificates)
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
      apt-get install -y -qq --no-install-recommends "${COMMON_PKGS[@]}" "${RUST_PKGS[@]}" >/dev/null
      export RUSTUP_HOME=/tmp/rustup
      mkdir -p "$RUSTUP_HOME"
      rustup toolchain install stable --profile minimal --no-self-update >/dev/null
      rustup default stable >/dev/null
      export CARGO_HOME=/tmp/cargo-home
      export CARGO_TARGET_DIR=/tmp/cargo-target
      export CARGO_NET_OFFLINE=true
      mkdir -p "$CARGO_HOME"
      ln -sf /work/repo/.cargo/config.toml "$CARGO_HOME/config.toml"
      cd /work/repo
      /work/repo/packaging/build-deb.sh
      cp -f /work/repo/dist/*.deb /work/out/
      chown '"$HOST_UID:$HOST_GID"' /work/out/*.deb
      rm -rf /work/repo/dist
    '
}

# Builds the single universal .rpm on glibc 2.39 baseline (cross-compatible with RPM distros).
build_rpm() {
  echo "=== Building universal .rpm (x86-64) ==="
  docker run --rm \
    -v "$SRC_COPY:/work/repo" \
    -v "$VENDOR_DIR:/work/vendor:ro" \
    -v "$OUT_DIR:/work/out" \
    opensuse/leap:16.0 bash -euo pipefail -c '
      zypper --non-interactive --quiet refresh
      zypper --non-interactive --quiet install --no-recommends \
        rpm-build rust cargo gcc pkg-config alsa-devel \
        alsa-utils pciutils tar gzip >/dev/null
      VENDOR_DIR=/work/vendor /work/repo/packaging/build-rpm.sh
      cp -f /work/repo/dist/*.rpm /work/out/
      chown '"$HOST_UID:$HOST_GID"' /work/out/*.rpm
      rm -rf /work/repo/dist
    '
}

# Builds a single .pkg.tar.zst using makepkg under an unprivileged builder user.
build_arch() {
  echo "=== Building universal .pkg.tar.zst (x86-64) ==="
  docker run --rm \
    -v "$SRC_COPY:/work/repo" \
    -v "$VENDOR_DIR:/work/vendor:ro" \
    -v "$OUT_DIR:/work/out" \
    archlinux:latest bash -euo pipefail -c '
      pacman -Syu --noconfirm --quiet base-devel rust pkgconf alsa-lib alsa-utils pciutils >/dev/null
      useradd -m -s /bin/bash builder
      mkdir -p /tmp/build-work
      cp -a /work/repo /tmp/build-work/repo
      chown -R builder:builder /tmp/build-work
      su - builder -c "VENDOR_DIR=/work/vendor /tmp/build-work/repo/packaging/build-arch.sh"
      cp -f /tmp/build-work/repo/dist/*.pkg.tar.zst /work/out/
      chown '"$HOST_UID:$HOST_GID"' /work/out/*.pkg.tar.zst
    '
}

for target in "${TARGETS[@]}"; do
  case "$target" in
    deb)
      build_deb
      ;;
    rpm)
      build_rpm
      ;;
    arch|pkg.tar.zst)
      build_arch
      ;;
    appimage|AppImage)
      "$REPO_DIR/packaging/build-appimage.sh"
      ;;
    *)
      echo "[ERROR] Unknown target: $target (use deb, rpm, arch, appimage, or all)"
      exit 1
      ;;
  esac
done

(
  cd "$OUT_DIR"
  shopt -s nullglob
  pkgs=(*.deb *.rpm *.pkg.tar.* *.AppImage)
  if [[ "${#pkgs[@]}" -gt 0 ]]; then
    sha256sum "${pkgs[@]}" > SHA256SUMS.txt
  fi
)

echo
echo "=== Artifacts in $OUT_DIR ==="
ls -lh "$OUT_DIR"
cat "$OUT_DIR/SHA256SUMS.txt"
