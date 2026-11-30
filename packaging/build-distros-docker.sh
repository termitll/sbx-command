#!/usr/bin/env bash
set -euo pipefail

# Builds native GTK4 or KDE Plasma 6 (Qt 6) packages inside Docker containers for:
#   - Ubuntu 24.04 LTS (noble) -> .deb
#   - Debian 13 (trixie)       -> .deb
#   - Fedora 45                -> .rpm
#   - openSUSE Tumbleweed      -> .rpm
#   - openSUSE Leap 16.0       -> .rpm
#   - Arch Linux               -> .pkg.tar.zst
#
# Usage: ./packaging/build-distros-docker.sh [--gtk|--kde] [all|ubuntu24.04 debian fedora45 opensuse-tw opensuse-leap arch]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$REPO_DIR/dist"
mkdir -p "$OUT_DIR"

VARIANT="gtk"
TARGETS=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --kde)
      VARIANT="kde"
      shift
      ;;
    --gtk)
      VARIANT="gtk"
      shift
      ;;
    *)
      TARGETS+=("$1")
      shift
      ;;
  esac
done

if [[ "${#TARGETS[@]}" -eq 0 || "${TARGETS[0]}" == "all" ]]; then
  TARGETS=(ubuntu24.04 debian fedora45 opensuse-tw opensuse-leap arch)
fi

if [[ "$VARIANT" == "kde" ]]; then
  PKG_GLOB_PREFIX="sbx-command-kde"
else
  PKG_GLOB_PREFIX="sbx-command"
fi

HOST_UID="$(id -u)"
HOST_GID="$(id -g)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
VENDOR_DIR="$STAGE/vendor"
SRC_COPY="$STAGE/repo"

echo "[0] Vendoring Cargo dependencies cleanly from host cache ($VARIANT)..."
cargo vendor --manifest-path "$REPO_DIR/app/Cargo.toml" --locked "$VENDOR_DIR" >/dev/null 2>&1
mkdir -p "$SRC_COPY"
cp -a \
  "$REPO_DIR/app" \
  "$REPO_DIR/configs" \
  "$REPO_DIR/kde" \
  "$REPO_DIR/kernel" \
  "$REPO_DIR/packaging" \
  "$REPO_DIR/scripts" \
  "$REPO_DIR/README.md" \
  "$SRC_COPY/"
rm -rf "$SRC_COPY/app/target" "$SRC_COPY/kde/build"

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

build_deb_container() {
  local title="$1"
  local image="$2"
  local force_rustup="$3"
  echo "=== Building $title .deb ($VARIANT) ==="
  docker run --rm \
    -v "$SRC_COPY:/work/repo" \
    -v "$VENDOR_DIR:/work/vendor:ro" \
    -v "$OUT_DIR:/work/out" \
    -e DEBIAN_FRONTEND=noninteractive \
    -e PKG_VARIANT="$VARIANT" \
    -e FORCE_RUSTUP="$force_rustup" \
    "$image" bash -euo pipefail -c '
      echo '\''Acquire::ForceIPv4 "true";'\'' > /etc/apt/apt.conf.d/99force-ipv4
      if ! apt-get update -qq 2>/tmp/apt.err; then
        if [[ -f /etc/apt/sources.list.d/debian.sources ]] && grep -q "Not live until" /tmp/apt.err && ! grep -qvE "^(W:|E:|Err:|Get:|Hit:|Sub-process|Reading)" /tmp/apt.err; then
          echo "[!] Host clock lags Debian updates/security InRelease timestamp; using OpenPGP-signed stable suite only..."
          awk -v RS= '\''!/debian-security/{gsub(/Suites: stable stable-updates/, "Suites: stable"); printf "%s\n\n", $0}'\'' /etc/apt/sources.list.d/debian.sources > /tmp/debian.sources
          mv /tmp/debian.sources /etc/apt/sources.list.d/debian.sources
          apt-get update -qq
        else
          cat /tmp/apt.err >&2
          exit 1
        fi
      fi
      COMMON_PKGS=(build-essential pkg-config libasound2-dev dpkg-dev fakeroot file alsa-utils pciutils)
      if [[ "$PKG_VARIANT" == "kde" ]]; then
        UI_PKGS=(cmake libgl-dev qt6-base-dev)
      else
        UI_PKGS=(libgtk-4-dev)
      fi
      if [[ "$FORCE_RUSTUP" == "1" || "$PKG_VARIANT" != "kde" ]]; then
        RUST_PKGS=(rustup ca-certificates)
        USE_RUSTUP=1
      else
        RUST_PKGS=(rustc cargo)
        USE_RUSTUP=0
      fi
      apt-get install -y -qq --no-install-recommends "${COMMON_PKGS[@]}" "${UI_PKGS[@]}" "${RUST_PKGS[@]}" >/dev/null
      if [[ "$USE_RUSTUP" == "1" ]]; then
        export RUSTUP_HOME=/tmp/rustup
        mkdir -p "$RUSTUP_HOME"
        rustup toolchain install stable --profile minimal --no-self-update >/dev/null
        rustup default stable >/dev/null
      fi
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

build_fedora45() {
  echo "=== Building Fedora 45 .rpm ($VARIANT) ==="
  docker run --rm \
    -v "$SRC_COPY:/work/repo" \
    -v "$VENDOR_DIR:/work/vendor:ro" \
    -v "$OUT_DIR:/work/out" \
    -e PKG_VARIANT="$VARIANT" \
    fedora:45 bash -euo pipefail -c '
      if [[ "$PKG_VARIANT" == "kde" ]]; then
        EXTRA_PKGS=(cmake gcc-c++ qt6-qtbase-devel)
      else
        EXTRA_PKGS=(gtk4-devel)
      fi
      dnf install -y -q --disablerepo="*openh264*" --setopt=install_weak_deps=False \
        rpm-build rust cargo gcc pkgconf-pkg-config alsa-lib-devel \
        alsa-utils pciutils "${EXTRA_PKGS[@]}" >/dev/null
      VENDOR_DIR=/work/vendor /work/repo/packaging/build-rpm.sh
      cp -f /work/repo/dist/*fc45*.rpm /work/out/
      chown '"$HOST_UID:$HOST_GID"' /work/out/*fc45*.rpm
      rm -rf /work/repo/dist
    '
}

build_opensuse() {
  local img="$1"
  local tag="$2"
  echo "=== Building openSUSE ($img -> $tag, $VARIANT) .rpm ==="
  docker run --rm \
    -v "$SRC_COPY:/work/repo" \
    -v "$VENDOR_DIR:/work/vendor:ro" \
    -v "$OUT_DIR:/work/out" \
    -e PKG_VARIANT="$VARIANT" \
    "$img" bash -euo pipefail -c '
      if [[ "$PKG_VARIANT" == "kde" ]]; then
        EXTRA_PKGS=(cmake gcc-c++ qt6-base-devel qt6-widgets-devel)
      else
        EXTRA_PKGS=(gtk4-devel)
      fi
      zypper --non-interactive --quiet refresh
      zypper --non-interactive --quiet install --no-recommends \
        rpm-build rust cargo gcc pkg-config alsa-devel \
        alsa-utils pciutils tar gzip "${EXTRA_PKGS[@]}" >/dev/null
      DISTRO_TAG="'"$tag"'" VENDOR_DIR=/work/vendor /work/repo/packaging/build-rpm.sh
      cp -f /work/repo/dist/*'"$tag"'*.rpm /work/out/
      chown '"$HOST_UID:$HOST_GID"' /work/out/*'"$tag"'*.rpm
      rm -rf /work/repo/dist
    '
}

build_arch() {
  echo "=== Building Arch Linux .pkg.tar.zst ($VARIANT) ==="
  docker run --rm \
    -v "$SRC_COPY:/work/repo" \
    -v "$VENDOR_DIR:/work/vendor:ro" \
    -v "$OUT_DIR:/work/out" \
    -e PKG_VARIANT="$VARIANT" \
    archlinux:latest bash -euo pipefail -c '
      if [[ "$PKG_VARIANT" == "kde" ]]; then
        EXTRA_PKGS=(cmake qt6-base)
      else
        EXTRA_PKGS=(gtk4)
      fi
      pacman -Syu --noconfirm --quiet base-devel rust pkgconf alsa-lib alsa-utils pciutils "${EXTRA_PKGS[@]}" >/dev/null
      useradd -m -s /bin/bash builder
      mkdir -p /tmp/build-work
      cp -a /work/repo /tmp/build-work/repo
      chown -R builder:builder /tmp/build-work
      su - builder -c "PKG_VARIANT='"$VARIANT"' VENDOR_DIR=/work/vendor /tmp/build-work/repo/packaging/build-arch.sh"
      cp -f /tmp/build-work/repo/dist/*.pkg.tar.* /work/out/
      chown '"$HOST_UID:$HOST_GID"' /work/out/*.pkg.tar.*
    '
}

for target in "${TARGETS[@]}"; do
  case "$target" in
    ubuntu24.04|noble)
      build_deb_container "Ubuntu 24.04 LTS (noble)" "ubuntu:24.04" "1"
      ;;
    debian)
      build_deb_container "Debian 13 (trixie)" "debian:stable" "0"
      ;;
    fedora45)
      build_fedora45
      ;;
    opensuse-tw)
      build_opensuse "opensuse/tumbleweed" ".opensuse_tumbleweed"
      ;;
    opensuse-leap)
      build_opensuse "opensuse/leap:16.0" ".opensuse_leap16.0"
      ;;
    arch)
      build_arch
      ;;
    *)
      echo "[ERROR] Unknown target: $target"
      exit 1
      ;;
  esac
done

(
  cd "$OUT_DIR"
  sha256sum *.deb *.rpm *.pkg.tar.* > SHA256SUMS.txt 2>/dev/null || true
)

echo
echo "=== Artifacts for $PKG_GLOB_PREFIX in $OUT_DIR ==="
ls -lh "$OUT_DIR"
cat "$OUT_DIR/SHA256SUMS.txt"
