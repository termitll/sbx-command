#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
# Copyright (C) 2026 termitll
"""Bundles non-system shared library dependencies into an AppDir and patches $ORIGIN RPATHs."""

import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

# Official AppImage excludelist: core system, glibc, graphics/Mesa, audio servers, and fontconfig/harfbuzz
# libraries that must come from the host to avoid ABI mismatches across Linux distributions.
EXCLUDELIST = {
    "ld-linux.so.2",
    "ld-linux-x86-64.so.2",
    "ld-linux-aarch64.so.1",
    "libanl.so.1",
    "libBrokenLocale.so.1",
    "libcidn.so.1",
    "libc.so.6",
    "libdl.so.2",
    "libm.so.6",
    "libmvec.so.1",
    "libnss_compat.so.2",
    "libnss_dns.so.2",
    "libnss_files.so.2",
    "libnss_hesiod.so.2",
    "libnss_nisplus.so.2",
    "libnss_nis.so.2",
    "libpthread.so.0",
    "libresolv.so.2",
    "librt.so.1",
    "libthread_db.so.1",
    "libutil.so.1",
    "libstdc++.so.6",
    "libgcc_s.so.1",
    "libGL.so.1",
    "libEGL.so.1",
    "libGLdispatch.so.0",
    "libGLX.so.0",
    "libdrm.so.2",
    "libglapi.so.0",
    "libgbm.so.1",
    "libxcb.so.1",
    "libxcb-dri2.so.0",
    "libxcb-dri3.so.0",
    "libX11.so.6",
    "libX11-xcb.so.1",
    "libwayland-client.so.0",
    "libasound.so.2",
    "libfontconfig.so.1",
    "libfreetype.so.6",
    "libcom_err.so.2",
    "libexpat.so.1",
    "libgpg-error.so.0",
    "libuuid.so.1",
    "libz.so.1",
    "libjack.so.0",
    "libpipewire-0.3.so.0",
    "libgmp.so.10",
}

LDD_LINE_RE = re.compile(r"^\s*([^\s]+)\s+=>\s+(/[^\s]+)\s+\(")


def parse_ldd(elf_path: Path, lib_dir: Path) -> list[tuple[str, Path]]:
    """Returns resolved `(soname, source_path)` dependencies reported by `ldd` for `elf_path`."""
    env = os.environ.copy()
    env["LD_LIBRARY_PATH"] = f"{lib_dir}:{env.get('LD_LIBRARY_PATH', '')}"
    out = subprocess.check_output(["ldd", str(elf_path)], env=env, text=True, stderr=subprocess.DEVNULL)
    deps: list[tuple[str, Path]] = []
    for line in out.splitlines():
        m = LDD_LINE_RE.match(line)
        if m:
            soname, resolved = m.group(1), Path(m.group(2))
            if resolved.exists():
                deps.append((soname, resolved))
    return deps


def bundle_appdir(appdir: Path) -> None:
    """Recursively collects non-excluded libraries into `AppDir/usr/lib` and sets `$ORIGIN` RPATHs."""
    lib_dir = appdir / "usr" / "lib"
    lib_dir.mkdir(parents=True, exist_ok=True)

    roots: list[Path] = []
    for candidate_dir in (appdir / "usr" / "bin", appdir / "usr" / "lib"):
        if not candidate_dir.exists():
            continue
        for root, _, files in os.walk(candidate_dir):
            for fname in files:
                fpath = Path(root) / fname
                if fpath.is_symlink() or not fpath.is_file():
                    continue
                if not fname.endswith(".sh"):
                    try:
                        with open(fpath, "rb") as fh:
                            if fh.read(4) == b"\x7fELF":
                                roots.append(fpath)
                    except OSError:
                        pass

    queue = list(roots)
    seen_scanned: set[Path] = set()
    bundled_libs: list[Path] = []

    while queue:
        current = queue.pop(0).resolve()
        if current in seen_scanned:
            continue
        seen_scanned.add(current)

        for soname, src_path in parse_ldd(current, lib_dir):
            if soname in EXCLUDELIST:
                continue
            dest = lib_dir / soname
            if dest.exists():
                continue
            shutil.copy2(src_path.resolve(), dest)
            os.chmod(dest, 0o644)
            bundled_libs.append(dest)
            queue.append(dest)

    # Patch RPATH on every ELF inside AppDir relative to AppDir/usr/lib so LD_LIBRARY_PATH stays clean.
    all_elves = list(roots) + bundled_libs
    for elf in all_elves:
        if not elf.exists() or elf.is_symlink():
            continue
        rel_to_lib = os.path.relpath(lib_dir, elf.parent)
        if rel_to_lib == ".":
            rpath = "$ORIGIN"
        else:
            rpath = f"$ORIGIN:{os.path.join('$ORIGIN', rel_to_lib)}"
        subprocess.run(
            ["patchelf", "--set-rpath", rpath, str(elf)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )

    print(f"[bundle-libs] Bundled {len(bundled_libs)} libraries and patched {len(all_elves)} ELF files.")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print(f"Usage: {sys.argv[0]} <AppDir>", file=sys.stderr)
        sys.exit(1)
    bundle_appdir(Path(sys.argv[1]).resolve())
