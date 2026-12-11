// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Pure-Rust replacement for `packaging/stage-tree.sh`.

use std::path::Path;
use std::process::Command;

use crate::util::{ensure_dir, install_file, symlink_force};

const PKG_NAME: &str = "sbx-command";

/// Stages FHS directory layout for `sbx-command` under `root`.
pub fn stage_tree(
    repo_dir: &Path,
    root: &Path,
    bin_src: &Path,
    include_doc: bool,
) -> Result<(), String> {
    if !bin_src.is_file() {
        return Err(format!("Missing compiled binary at {}", bin_src.display()));
    }

    for rel in [
        "usr/bin",
        "usr/share/applications",
        "usr/share/icons/hicolor/scalable/apps",
        "usr/share/sbx-command/wireplumber",
        "usr/share/sbx-command/modprobe.d",
        "usr/share/sbx-command/kernel/patches",
        "usr/share/sbx-command/kernel/dkms",
        "etc/wireplumber/wireplumber.conf.d",
    ] {
        ensure_dir(&root.join(rel))?;
    }

    let bin_dst = root.join("usr/bin").join(PKG_NAME);
    install_file(bin_src, &bin_dst, 0o755)?;
    let _ = Command::new("strip")
        .args(["--strip-unneeded"])
        .arg(&bin_dst)
        .status();

    for cmd_link in [
        "sbx-diagnose",
        "sbx-fix-sound",
        "sbx-extract-ae9",
        "sbx-install-dkms",
    ] {
        symlink_force(PKG_NAME, &root.join("usr/bin").join(cmd_link))?;
    }

    install_file(
        &repo_dir.join("packaging/sbx-command.desktop"),
        &root.join("usr/share/applications/sbx-command.desktop"),
        0o644,
    )?;
    install_file(
        &repo_dir.join("packaging/sbx-command.svg"),
        &root.join("usr/share/icons/hicolor/scalable/apps/sbx-command.svg"),
        0o644,
    )?;

    install_file(
        &repo_dir.join("configs/wireplumber/51-ae7.conf"),
        &root.join("usr/share/sbx-command/wireplumber/51-ae7.conf"),
        0o644,
    )?;
    install_file(
        &repo_dir.join("configs/wireplumber/52-ae9-no-capture.conf"),
        &root.join("usr/share/sbx-command/wireplumber/52-ae9-no-capture.conf"),
        0o644,
    )?;
    install_file(
        &repo_dir.join("configs/wireplumber/51-ae7.conf"),
        &root.join("etc/wireplumber/wireplumber.conf.d/51-ae7.conf"),
        0o644,
    )?;
    install_file(
        &repo_dir.join("configs/modprobe.d/ae7-hda.conf"),
        &root.join("usr/share/sbx-command/modprobe.d/ae7-hda.conf"),
        0o644,
    )?;

    install_file(
        &repo_dir.join("kernel/patches/0001-ca0132-ae7-sbc-controls.patch"),
        &root.join("usr/share/sbx-command/kernel/patches/0001-ca0132-ae7-sbc-controls.patch"),
        0o644,
    )?;
    for f in ["Kbuild", "Makefile", "dkms.conf"] {
        install_file(
            &repo_dir.join("kernel/dkms").join(f),
            &root.join("usr/share/sbx-command/kernel/dkms").join(f),
            0o644,
        )?;
    }

    if include_doc {
        install_file(
            &repo_dir.join("README.md"),
            &root.join("usr/share/doc/sbx-command/README.md"),
            0o644,
        )?;
        install_file(
            &repo_dir.join("LICENSE"),
            &root.join("usr/share/licenses/sbx-command/LICENSE"),
            0o644,
        )?;
    }

    Ok(())
}
