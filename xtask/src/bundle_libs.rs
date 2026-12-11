// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Pure-Rust replacement for `packaging/appimage/bundle-libs.py`.

use std::collections::{HashSet, VecDeque};
use std::fs::{self, File, Permissions};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use crate::util::{ensure_dir, install_file, run_quiet};

/// Official AppImage excludelist: core system, glibc, graphics/Mesa, audio servers,
/// and fontconfig/harfbuzz libraries that must come from the host to avoid ABI mismatches.
const EXCLUDELIST: &[&str] = &[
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
];

fn is_elf_file(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return false;
    }
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).is_ok() && magic == *b"\x7fELF"
}

fn collect_elf_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_elf_files(&p, out);
        } else if is_elf_file(&p) {
            out.push(p);
        }
    }
}

fn parse_ldd(elf_path: &Path, lib_dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let existing = std::env::var_os("LD_LIBRARY_PATH").unwrap_or_default();
    let mut ld_path = lib_dir.as_os_str().to_os_string();
    if !existing.is_empty() {
        ld_path.push(":");
        ld_path.push(existing);
    }
    let out = Command::new("ldd")
        .arg(elf_path)
        .env("LD_LIBRARY_PATH", ld_path)
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("run ldd on {}: {e}", elf_path.display()))?;
    if !out.status.success() {
        return Err(format!("ldd {} failed with {}", elf_path.display(), out.status));
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let mut deps = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let Some((lhs, rhs)) = trimmed.split_once("=>") else {
            continue;
        };
        let soname = lhs.trim();
        let rhs_trim = rhs.trim();
        let Some(path_part) = rhs_trim.split_whitespace().next() else {
            continue;
        };
        if path_part.starts_with('/') {
            let resolved = PathBuf::from(path_part);
            if resolved.exists() {
                deps.push((soname.to_string(), resolved));
            }
        }
    }
    Ok(deps)
}

fn relative_path(from_dir: &Path, to_dir: &Path) -> PathBuf {
    let from_comps: Vec<Component<'_>> = from_dir.components().collect();
    let to_comps: Vec<Component<'_>> = to_dir.components().collect();
    let common = from_comps
        .iter()
        .zip(to_comps.iter())
        .take_while(|(a, b)| a == b)
        .count();

    let mut rel = PathBuf::new();
    for _ in common..from_comps.len() {
        rel.push("..");
    }
    for comp in &to_comps[common..] {
        rel.push(comp.as_os_str());
    }
    if rel.as_os_str().is_empty() {
        rel.push(".");
    }
    rel
}

/// Recursively collects non-excluded shared libraries into `AppDir/usr/lib` and sets `$ORIGIN` RPATHs.
pub fn bundle_appdir(appdir: &Path) -> Result<(), String> {
    let appdir = fs::canonicalize(appdir)
        .map_err(|e| format!("canonicalize {}: {e}", appdir.display()))?;
    let lib_dir = appdir.join("usr/lib");
    ensure_dir(&lib_dir)?;

    let mut roots = Vec::new();
    let apprun = appdir.join("AppRun");
    if is_elf_file(&apprun) {
        roots.push(apprun);
    }
    for candidate in [appdir.join("usr/bin"), appdir.join("usr/lib")] {
        if candidate.is_dir() {
            collect_elf_files(&candidate, &mut roots);
        }
    }

    let excluded: HashSet<&'static str> = EXCLUDELIST.iter().copied().collect();
    let mut queue: VecDeque<PathBuf> = roots.iter().cloned().collect();
    let mut seen_scanned = HashSet::new();
    let mut bundled_libs = Vec::new();

    while let Some(item) = queue.pop_front() {
        let Ok(current) = fs::canonicalize(&item) else {
            continue;
        };
        if !seen_scanned.insert(current.clone()) {
            continue;
        }
        for (soname, src_path) in parse_ldd(&current, &lib_dir)? {
            if excluded.contains(soname.as_str()) {
                continue;
            }
            let dest = lib_dir.join(&soname);
            if dest.exists() {
                continue;
            }
            let real_src = fs::canonicalize(&src_path).unwrap_or(src_path);
            install_file(&real_src, &dest, 0o644)?;
            fs::set_permissions(&dest, Permissions::from_mode(0o644))
                .map_err(|e| format!("chmod {}: {e}", dest.display()))?;
            bundled_libs.push(dest.clone());
            queue.push_back(dest);
        }
    }

    let mut all_elves = roots;
    all_elves.extend(bundled_libs.iter().cloned());

    let mut patched = 0usize;
    for elf in &all_elves {
        if !elf.exists() || elf.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
            continue;
        }
        let parent = fs::canonicalize(elf.parent().unwrap_or(&appdir))
            .unwrap_or_else(|_| appdir.clone());
        let rel_to_lib = relative_path(&parent, &lib_dir);
        let rpath = if rel_to_lib == Path::new(".") {
            "$ORIGIN".to_string()
        } else {
            format!("$ORIGIN:$ORIGIN/{}", rel_to_lib.display())
        };
        run_quiet(
            Command::new("patchelf").args(["--set-rpath", &rpath]).arg(elf),
            &format!("patchelf {}", elf.display()),
        )?;
        patched += 1;
    }

    println!(
        "[bundle-libs] Bundled {} libraries and patched {} ELF files.",
        bundled_libs.len(),
        patched
    );
    Ok(())
}
