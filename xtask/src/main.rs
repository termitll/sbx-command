// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Pure-Rust build, staging, bundling, and packaging runner (`xtask`) for `sbx-command`.

mod bundle_libs;
mod pkg;
mod sha256;
mod stage;
mod util;

use std::path::PathBuf;

use crate::bundle_libs::bundle_appdir;
use crate::pkg::{cmd_appimage, cmd_appimage_internal, cmd_arch, cmd_deb, cmd_docker, cmd_rpm};
use crate::sha256::write_sha256sums;
use crate::stage::stage_tree;
use crate::util::find_repo_root;

fn print_usage() {
    println!(
        "sbx-command pure-Rust packager (`xtask`)\n\
         Usage:\n  \
           cargo run --manifest-path xtask/Cargo.toml -- <command> [options]\n\n\
         Commands:\n  \
           deb                                   Build local .deb package\n  \
           rpm [--vendor <dir>]                  Build local .rpm package\n  \
           arch [--vendor <dir>]                 Build local .pkg.tar.zst package (non-root)\n  \
           appimage                              Build portable x86-64 AppImage in Docker\n  \
           docker [all|deb rpm arch appimage]    Build universal packages in Docker\n  \
           stage --root <dir> --bin <path> [--no-doc]\n  \
           bundle-libs <AppDir>                  Bundle shared libs and set $ORIGIN RPATHs\n  \
           sha256                                Refresh dist/SHA256SUMS.txt"
    );
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return Ok(());
    };
    let repo_dir = find_repo_root()?;
    let rest = &args[1..];

    match cmd {
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        "deb" => cmd_deb(&repo_dir),
        "rpm" => {
            let vendor = parse_opt_path(rest, "--vendor")?
                .or_else(|| std::env::var_os("VENDOR_DIR").map(PathBuf::from));
            cmd_rpm(&repo_dir, vendor.as_deref())
        }
        "arch" => {
            let vendor = parse_opt_path(rest, "--vendor")?
                .or_else(|| std::env::var_os("VENDOR_DIR").map(PathBuf::from));
            cmd_arch(&repo_dir, vendor.as_deref())
        }
        "appimage" => cmd_appimage(&repo_dir),
        "docker" => cmd_docker(&repo_dir, rest),
        "stage" => {
            let root = parse_opt_path(rest, "--root")?
                .ok_or_else(|| "Missing --root <dir>".to_string())?;
            let bin = parse_opt_path(rest, "--bin")?
                .ok_or_else(|| "Missing --bin <path>".to_string())?;
            let include_doc = !rest.iter().any(|a| a == "--no-doc");
            stage_tree(&repo_dir, &root, &bin, include_doc)
        }
        "bundle-libs" => {
            let appdir = rest
                .first()
                .map(PathBuf::from)
                .ok_or_else(|| "Usage: xtask bundle-libs <AppDir>".to_string())?;
            bundle_appdir(&appdir)
        }
        "appimage-internal" => {
            let repo = parse_opt_path(rest, "--repo")?.unwrap_or(repo_dir);
            let tool = parse_opt_path(rest, "--appimagetool")?
                .ok_or_else(|| "Missing --appimagetool <path>".to_string())?;
            let out = parse_opt_path(rest, "--out")?
                .ok_or_else(|| "Missing --out <dir>".to_string())?;
            cmd_appimage_internal(&repo, &tool, &out)
        }
        "sha256" => write_sha256sums(&repo_dir.join("dist")),
        other => Err(format!("Unknown subcommand '{other}'. Run with --help.")),
    }
}

fn parse_opt_path(args: &[String], flag: &str) -> Result<Option<PathBuf>, String> {
    for (idx, arg) in args.iter().enumerate() {
        if arg == flag {
            let val = args
                .get(idx + 1)
                .ok_or_else(|| format!("Missing value for {flag}"))?;
            return Ok(Some(PathBuf::from(val)));
        }
    }
    Ok(None)
}

fn main() {
    if let Err(err) = run() {
        eprintln!("[ERROR] {err}");
        std::process::exit(1);
    }
}
