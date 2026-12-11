// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Filesystem, subprocess, and manifest helpers for pure-Rust packaging tasks.

use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// RAII temporary directory deleted automatically on drop.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(prefix: &str) -> Result<Self, String> {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = base.join(format!("{prefix}-{pid}-{nanos}"));
        fs::create_dir_all(&path)
            .map_err(|e| format!("create temp dir {}: {e}", path.display()))?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Locates repository root containing `app/Cargo.toml` and `packaging/`.
pub fn find_repo_root() -> Result<PathBuf, String> {
    if let Some(manifest_dir) = option_env!("CARGO_MANIFEST_DIR") {
        let p = Path::new(manifest_dir);
        if let Some(parent) = p.parent()
            && parent.join("app/Cargo.toml").is_file()
        {
            return Ok(parent.to_path_buf());
        }
    }
    let mut cur = std::env::current_dir().map_err(|e| e.to_string())?;
    loop {
        if cur.join("app/Cargo.toml").is_file() && cur.join("packaging").is_dir() {
            return Ok(cur);
        }
        if !cur.pop() {
            return Err("Could not locate repository root (missing app/Cargo.toml)".into());
        }
    }
}

/// Reads `[package] version = "..."` from `app/Cargo.toml`.
pub fn read_pkg_version(repo_dir: &Path) -> Result<String, String> {
    let manifest = fs::read_to_string(repo_dir.join("app/Cargo.toml"))
        .map_err(|e| format!("read app/Cargo.toml: {e}"))?;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("version") {
            let rest = rest.trim_start();
            if let Some(val) = rest.strip_prefix('=') {
                let ver = val.trim().trim_matches('"');
                if !ver.is_empty() {
                    return Ok(ver.to_string());
                }
            }
        }
    }
    Err("Missing package version in app/Cargo.toml".into())
}

/// Returns effective `(uid, gid)` of the current process via `/proc/self`.
pub fn current_uid_gid() -> Result<(u32, u32), String> {
    let meta = fs::metadata("/proc/self").map_err(|e| format!("stat /proc/self: {e}"))?;
    Ok((meta.uid(), meta.gid()))
}

pub fn run_status(cmd: &mut Command, context: &str) -> Result<(), String> {
    let status = cmd
        .status()
        .map_err(|e| format!("{context}: failed to spawn: {e}"))?;
    if !status.success() {
        return Err(format!("{context}: exited with {status}"));
    }
    Ok(())
}

pub fn run_quiet(cmd: &mut Command, context: &str) -> Result<(), String> {
    let status = cmd
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("{context}: failed to spawn: {e}"))?;
    if !status.success() {
        return Err(format!("{context}: exited with {status}"));
    }
    Ok(())
}

pub fn run_capture(cmd: &mut Command, context: &str) -> Result<String, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("{context}: failed to spawn: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{context}: exited with {} ({stderr})", out.status));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("{context}: non-UTF8 output: {e}"))
}

pub fn ensure_dir(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))
}

pub fn install_file(src: &Path, dst: &Path, mode: u32) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        ensure_dir(parent)?;
    }
    fs::copy(src, dst).map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    fs::set_permissions(dst, Permissions::from_mode(mode))
        .map_err(|e| format!("chmod {}: {e}", dst.display()))
}

pub fn write_text_mode(dst: &Path, content: &str, mode: u32) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        ensure_dir(parent)?;
    }
    fs::write(dst, content).map_err(|e| format!("write {}: {e}", dst.display()))?;
    fs::set_permissions(dst, Permissions::from_mode(mode))
        .map_err(|e| format!("chmod {}: {e}", dst.display()))
}

pub fn symlink_force(target: &str, link: &Path) -> Result<(), String> {
    if let Some(parent) = link.parent() {
        ensure_dir(parent)?;
    }
    if link.symlink_metadata().is_ok() {
        let _ = fs::remove_file(link);
    }
    symlink(target, link).map_err(|e| format!("symlink {} -> {target}: {e}", link.display()))
}

/// Copies a directory tree recursively, preserving symlinks and permissions.
pub fn copy_dir_recursive(src: &Path, dst: &Path, skip_rel: &[&str]) -> Result<(), String> {
    copy_dir_inner(src, src, dst, skip_rel)
}

fn copy_dir_inner(root: &Path, src: &Path, dst: &Path, skip_rel: &[&str]) -> Result<(), String> {
    ensure_dir(dst)?;
    for entry in fs::read_dir(src).map_err(|e| format!("readdir {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let sp = entry.path();
        let rel = sp.strip_prefix(root).unwrap_or(&sp);
        let rel_str = rel.to_string_lossy();
        if skip_rel.iter().any(|s| *s == rel_str.as_ref()) {
            continue;
        }
        let dp = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&sp).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            let target = fs::read_link(&sp).map_err(|e| e.to_string())?;
            if dp.symlink_metadata().is_ok() {
                let _ = fs::remove_file(&dp);
            }
            symlink(&target, &dp).map_err(|e| e.to_string())?;
        } else if meta.is_dir() {
            copy_dir_inner(root, &sp, &dp, skip_rel)?;
        } else if meta.is_file() {
            install_file(&sp, &dp, meta.mode() & 0o7777)?;
        }
    }
    Ok(())
}

/// Stages clean project sources (`app`, `xtask`, `configs`, `kernel`, `packaging`, `README.md`, `LICENSE`)
/// excluding `app/target` and `xtask/target`.
pub fn stage_clean_repo_tree(repo_dir: &Path, dest: &Path) -> Result<(), String> {
    ensure_dir(dest)?;
    for dir_name in ["app", "xtask", "configs", "kernel", "packaging"] {
        let src = repo_dir.join(dir_name);
        if src.is_dir() {
            copy_dir_recursive(&src, &dest.join(dir_name), &["target"])?;
        }
    }
    for file_name in ["README.md", "LICENSE"] {
        let src = repo_dir.join(file_name);
        if src.is_file() {
            install_file(&src, &dest.join(file_name), 0o644)?;
        }
    }
    Ok(())
}
