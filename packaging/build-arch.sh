#!/usr/bin/env bash
set -euo pipefail

# Builds an Arch Linux .pkg.tar.zst package from the current repository tree using makepkg.
# Optional env:
#   VENDOR_DIR=/path/to/vendor   Reuse pre-vendored Cargo crates for offline builds

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
PKG_NAME="sbx-command"
PKG_VER="0.1.0"
OUT_DIR="$REPO_DIR/dist"

if [[ "$(id -u)" -eq 0 ]]; then
  echo "[ERROR] makepkg cannot run as root. Run as a regular user (or via build-distros-docker.sh)."
  exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

SRC_STAGE="$STAGE/${PKG_NAME}-${PKG_VER}"
BUILD_DIR="$STAGE/pkgbuild"
mkdir -p "$SRC_STAGE" "$BUILD_DIR"

echo "[1/3] Staging Arch source tarball..."
cp -a \
  "$REPO_DIR/app" \
  "$REPO_DIR/configs" \
  "$REPO_DIR/kernel" \
  "$REPO_DIR/packaging" \
  "$REPO_DIR/scripts" \
  "$REPO_DIR/README.md" \
  "$SRC_STAGE/"
rm -rf "$SRC_STAGE/app/target"

if [[ -n "${VENDOR_DIR:-}" && -d "${VENDOR_DIR}" ]]; then
  echo "      Including pre-vendored Cargo crates from $VENDOR_DIR"
  mkdir -p "$SRC_STAGE/.cargo"
  cp -a "$VENDOR_DIR" "$SRC_STAGE/vendor"
  cat > "$SRC_STAGE/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF
fi

tar -C "$STAGE" -czf "$BUILD_DIR/${PKG_NAME}-${PKG_VER}.tar.gz" "${PKG_NAME}-${PKG_VER}"
cp "$REPO_DIR/packaging/arch/PKGBUILD" "$BUILD_DIR/PKGBUILD"
cp "$REPO_DIR/packaging/arch/sbx-command.install" "$BUILD_DIR/sbx-command.install"

echo "[2/3] Running makepkg..."
(
  cd "$BUILD_DIR"
  PKGDEST="$BUILD_DIR/out"
  mkdir -p "$PKGDEST"
  export PKGDEST
  makepkg -f --noconfirm
)

echo "[3/3] Copying .pkg.tar.* into $OUT_DIR..."
mkdir -p "$OUT_DIR"
while IFS= read -r pkg_file; do
  cp -f "$pkg_file" "$OUT_DIR/"
  echo "[OK] Built package: $OUT_DIR/$(basename "$pkg_file")"
done < <(find "$BUILD_DIR/out" -type f -name '*.pkg.tar.*' | sort)