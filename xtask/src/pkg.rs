// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! Pure-Rust package builders (`.deb`, `.rpm`, `.pkg.tar.zst`, `.AppImage`) and Docker orchestrator.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle_libs::bundle_appdir;
use crate::sha256::{sha256_file, write_sha256sums};
use crate::stage::stage_tree;
use crate::util::{
    TempDir, copy_dir_recursive, current_uid_gid, ensure_dir, install_file, read_pkg_version,
    run_capture, run_quiet, run_status, stage_clean_repo_tree, symlink_force, write_text_mode,
};

const PKG_NAME: &str = "sbx-command";
const PKG_REV: &str = "1";
const DEFAULT_APPIMAGETOOL_URL: &str =
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage";

fn vendor_crates(repo_dir: &Path, vendor_dir: &Path) -> Result<(), String> {
    println!("[0] Vendoring Cargo dependencies cleanly from host cache...");
    run_quiet(
        Command::new("cargo")
            .args(["vendor", "--manifest-path"])
            .arg(repo_dir.join("app/Cargo.toml"))
            .arg("--locked")
            .arg(vendor_dir),
        "cargo vendor",
    )
}

fn write_vendored_cargo_config(repo_stage: &Path, vendor_spec: &str) -> Result<(), String> {
    let cfg = format!(
        "[source.crates-io]\nreplace-with = \"vendored-sources\"\n\n[source.vendored-sources]\ndirectory = \"{vendor_spec}\"\n"
    );
    write_text_mode(&repo_stage.join(".cargo/config.toml"), &cfg, 0o644)
}

fn add_optional_vendor(src_stage: &Path, vendor_dir: Option<&Path>) -> Result<(), String> {
    if let Some(vdir) = vendor_dir
        && vdir.is_dir()
    {
        println!("      Including pre-vendored Cargo crates from {}", vdir.display());
        copy_dir_recursive(vdir, &src_stage.join("vendor"), &[])?;
        write_vendored_cargo_config(src_stage, "vendor")?;
    }
    Ok(())
}

/// Builds a universal `.deb` package into `dist/sbx-command_<ver>-1_x86-64.deb`.
pub fn cmd_deb(repo_dir: &Path) -> Result<(), String> {
    let pkg_ver = read_pkg_version(repo_dir)?;
    let full_ver = format!("{pkg_ver}-{PKG_REV}");
    let arch = run_capture(
        Command::new("dpkg").arg("--print-architecture"),
        "dpkg --print-architecture",
    )?
    .trim()
    .to_string();
    let file_arch = if arch == "amd64" { "x86-64" } else { &arch };

    let out_dir = repo_dir.join("dist");
    let out_deb = out_dir.join(format!("{PKG_NAME}_{full_ver}_{file_arch}.deb"));
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_dir.join("app/target"));

    let mut cargo = Command::new("cargo");
    cargo
        .args(["build", "--manifest-path"])
        .arg(repo_dir.join("app/Cargo.toml"))
        .args(["--release", "--locked"]);
    if std::env::var_os("CARGO_NET_OFFLINE").is_some_and(|v| v == "true" || v == "1") {
        cargo.arg("--offline");
    }

    println!("[1/5] Building unified pure-Rust release binary (iced + ALSA)...");
    run_status(&mut cargo, "cargo build release")?;

    let bin_src = target_dir.join("release").join(PKG_NAME);
    if !bin_src.is_file() {
        return Err(format!("Missing compiled binary at {}", bin_src.display()));
    }

    let stage = TempDir::new("sbx-deb")?;
    let root = stage.path().join("pkg");
    ensure_dir(&root.join("DEBIAN"))?;

    println!("[2/5] Staging package filesystem...");
    stage_tree(repo_dir, &root, &bin_src, true)?;

    let copyright = format!(
        "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\n\
         Upstream-Name: {PKG_NAME}\n\
         Source: https://github.com/termitll/sbx-command\n\
         \n\
         Files: *\n\
         Copyright: 2026 termitll\n\
         License: GPL-2.0-or-later\n\
          On Debian systems, the complete text of the GNU General Public License\n\
          version 2 can be found in '/usr/share/common-licenses/GPL-2'.\n\
         \n\
         Files: usr/share/{PKG_NAME}/kernel/*\n\
         Copyright: 2026 termitll\n\
         License: GPL-2.0\n\
          On Debian systems, the complete text of the GNU General Public License\n\
          version 2 can be found in '/usr/share/common-licenses/GPL-2'.\n"
    );
    write_text_mode(
        &root.join("usr/share/doc/sbx-command/copyright"),
        &copyright,
        0o644,
    )?;

    println!("[3/5] Computing shared library dependencies via dpkg-shlibdeps...");
    let fake_debian_ctrl = format!(
        "Source: {PKG_NAME}\n\
         Section: sound\n\
         Priority: optional\n\
         Maintainer: termitll <termitll@users.noreply.github.com>\n\
         \n\
         Package: {PKG_NAME}\n\
         Architecture: {arch}\n"
    );
    write_text_mode(&stage.path().join("debian/control"), &fake_debian_ctrl, 0o644)?;

    let shlibs_out = run_capture(
        Command::new("dpkg-shlibdeps")
            .arg("-O")
            .arg(root.join("usr/bin/sbx-command"))
            .current_dir(stage.path()),
        "dpkg-shlibdeps",
    )?;
    let shlibs_dep = shlibs_out
        .lines()
        .find_map(|l| l.strip_prefix("shlibs:Depends="))
        .unwrap_or("")
        .trim()
        .to_string();

    let du_out = run_capture(Command::new("du").arg("-sk").arg(&root), "du -sk")?;
    let installed_kb = du_out.split_whitespace().next().unwrap_or("0");

    println!("[4/5] Writing DEBIAN metadata...");
    let control = format!(
        "Package: {PKG_NAME}\n\
         Version: {full_ver}\n\
         Section: sound\n\
         Priority: optional\n\
         Architecture: {arch}\n\
         Maintainer: termitll <termitll@users.noreply.github.com>\n\
         Installed-Size: {installed_kb}\n\
         Depends: {shlibs_dep}, alsa-utils, pciutils\n\
         Recommends: dkms, build-essential, curl, patch, linux-firmware | firmware-misc-nonfree, libxkbcommon0, libxkbcommon-x11-0, fontconfig, fonts-dejavu-core | fonts-noto-core\n\
         Description: Unofficial SBX Command Control Center (Pure Rust + iced)\n \
         Unofficial DE-agnostic pure Rust + iced + ALSA control center for Creative Sound Blaster\n \
         AE-7, AE-9, AE-5 / AE-5 Plus / Pure Edition, Sound Blaster Z / Z SE,\n \
         Audigy Fx V2, and Audigy Fx Pro on Linux.\n \
         Zero GTK4, Qt6, or OpenGL runtime dependencies.\n \
         Includes SBX Acoustic Engine, 10-band EQ + Preamp, Headphone Gain,\n \
         SABRE DAC Filters, AE-5 RGB LED Strip, Direct Mode, CrystalVoice,\n \
         AE-9 DSP overlay extractor, PipeWire/WirePlumber fix, and optional DKMS patches.\n"
    );
    write_text_mode(&root.join("DEBIAN/control"), &control, 0o644)?;
    write_text_mode(
        &root.join("DEBIAN/conffiles"),
        "/etc/wireplumber/wireplumber.conf.d/51-ae7.conf\n",
        0o644,
    )?;

    let postinst = "#!/bin/sh\nset -e\ncase \"$1\" in\n  configure)\n\
        if command -v update-desktop-database >/dev/null 2>&1; then\n\
          update-desktop-database -q /usr/share/applications || true\n\
        fi\n\
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then\n\
          gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true\n\
        fi\n\
        echo \"================================================================\"\n\
        echo \" sbx-command installed.\"\n\
        echo \" - GUI app:          sbx-command\"\n\
        echo \" - Diagnose card:    sbx-diagnose\"\n\
        echo \" - Fix sound now:    sbx-fix-sound headphone   (or speakers)\"\n\
        echo \" - AE-9 overlay:     sbx-extract-ae9 --exe <AECMDMasterInstaller.exe>\"\n\
        echo \" - Install DKMS mod: sudo sbx-install-dkms\"\n\
        echo \"================================================================\"\n\
        ;;\nesac\nexit 0\n";
    let postrm = "#!/bin/sh\nset -e\ncase \"$1\" in\n  remove|purge)\n\
        if command -v update-desktop-database >/dev/null 2>&1; then\n\
          update-desktop-database -q /usr/share/applications || true\n\
        fi\n\
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then\n\
          gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true\n\
        fi\n\
        ;;\nesac\nexit 0\n";
    write_text_mode(&root.join("DEBIAN/postinst"), postinst, 0o755)?;
    write_text_mode(&root.join("DEBIAN/postrm"), postrm, 0o755)?;

    println!("[5/5] Building .deb archive...");
    ensure_dir(&out_dir)?;
    run_status(
        Command::new("fakeroot")
            .args(["dpkg-deb", "--build", "--root-owner-group"])
            .arg(&root)
            .arg(&out_deb),
        "fakeroot dpkg-deb",
    )?;

    println!("\n[OK] Built package: {}", out_deb.display());
    run_status(Command::new("dpkg-deb").arg("-I").arg(&out_deb), "dpkg-deb -I")
}

/// Builds a universal `.rpm` package into `dist/sbx-command-<ver>-1.x86-64.rpm`.
pub fn cmd_rpm(repo_dir: &Path, vendor_dir: Option<&Path>) -> Result<(), String> {
    let pkg_ver = read_pkg_version(repo_dir)?;
    let out_dir = repo_dir.join("dist");
    let stage = TempDir::new("sbx-rpm")?;

    let rpmtop = stage.path().join("rpmbuild");
    for sub in ["BUILD", "BUILDROOT", "RPMS", "SOURCES", "SPECS", "SRPMS"] {
        ensure_dir(&rpmtop.join(sub))?;
    }
    let src_dir_name = format!("{PKG_NAME}-{pkg_ver}");
    let src_stage = stage.path().join(&src_dir_name);

    println!("[1/3] Staging source tarball ({PKG_NAME})...");
    stage_clean_repo_tree(repo_dir, &src_stage)?;
    add_optional_vendor(&src_stage, vendor_dir)?;

    let tarball = rpmtop.join("SOURCES").join(format!("{src_dir_name}.tar.gz"));
    run_status(
        Command::new("tar")
            .arg("-C")
            .arg(stage.path())
            .arg("-czf")
            .arg(&tarball)
            .arg(&src_dir_name),
        "tar RPM source",
    )?;
    let spec_dst = rpmtop.join("SPECS/sbx-command.spec");
    install_file(
        &repo_dir.join("packaging/rpm/sbx-command.spec"),
        &spec_dst,
        0o644,
    )?;

    println!("[2/3] Running rpmbuild...");
    let topdir_def = format!("_topdir {}", rpmtop.display());
    run_status(
        Command::new("rpmbuild")
            .args(["--define", &topdir_def, "-bb"])
            .arg(&spec_dst),
        "rpmbuild",
    )?;

    println!("[3/3] Copying RPM into {}...", out_dir.display());
    ensure_dir(&out_dir)?;
    let built = find_files_with_suffix(&rpmtop.join("RPMS"), ".rpm")?;
    if built.is_empty() {
        return Err("rpmbuild produced no .rpm files".into());
    }
    let out_rpm = out_dir.join(format!("{PKG_NAME}-{pkg_ver}-{PKG_REV}.x86-64.rpm"));
    install_file(&built[0], &out_rpm, 0o644)?;
    println!("[OK] Built package: {}", out_rpm.display());
    run_status(Command::new("rpm").args(["-qip"]).arg(&out_rpm), "rpm -qip")
}

/// Builds a universal `.pkg.tar.zst` package into `dist/sbx-command-<ver>-1-x86-64.pkg.tar.zst`.
pub fn cmd_arch(repo_dir: &Path, vendor_dir: Option<&Path>) -> Result<(), String> {
    if current_uid_gid()?.0 == 0 {
        return Err("makepkg cannot run as root. Run as a regular user (or via `xtask docker arch`).".into());
    }
    let pkg_ver = read_pkg_version(repo_dir)?;
    let out_dir = repo_dir.join("dist");
    let stage = TempDir::new("sbx-arch")?;

    let src_dir_name = format!("{PKG_NAME}-{pkg_ver}");
    let src_stage = stage.path().join(&src_dir_name);
    let build_dir = stage.path().join("pkgbuild");
    let pkgdest = build_dir.join("out");
    ensure_dir(&pkgdest)?;

    println!("[1/3] Staging package source tarball ({PKG_NAME})...");
    stage_clean_repo_tree(repo_dir, &src_stage)?;
    add_optional_vendor(&src_stage, vendor_dir)?;

    let tarball = build_dir.join(format!("{src_dir_name}.tar.gz"));
    run_status(
        Command::new("tar")
            .arg("-C")
            .arg(stage.path())
            .arg("-czf")
            .arg(&tarball)
            .arg(&src_dir_name),
        "tar Arch source",
    )?;
    let tar_sha = sha256_file(&tarball)?;

    let pkgbuild_src = fs::read_to_string(repo_dir.join("packaging/arch/PKGBUILD"))
        .map_err(|e| format!("read PKGBUILD: {e}"))?;
    let mut pkgbuild_patched = String::new();
    for line in pkgbuild_src.lines() {
        if line.starts_with("sha256sums=") {
            pkgbuild_patched.push_str(&format!("sha256sums=('{tar_sha}')\n"));
        } else {
            pkgbuild_patched.push_str(line);
            pkgbuild_patched.push('\n');
        }
    }
    write_text_mode(&build_dir.join("PKGBUILD"), &pkgbuild_patched, 0o644)?;
    install_file(
        &repo_dir.join("packaging/arch/sbx-command.install"),
        &build_dir.join("sbx-command.install"),
        0o644,
    )?;

    println!("[2/3] Running makepkg...");
    run_status(
        Command::new("makepkg")
            .args(["-f", "--noconfirm"])
            .current_dir(&build_dir)
            .env("PKGDEST", &pkgdest),
        "makepkg",
    )?;

    println!("[3/3] Copying .pkg.tar.zst into {}...", out_dir.display());
    ensure_dir(&out_dir)?;
    let built = find_files_containing(&pkgdest, ".pkg.tar.")?;
    if built.is_empty() {
        return Err("makepkg produced no .pkg.tar.* files".into());
    }
    let out_pkg = out_dir.join(format!("{PKG_NAME}-{pkg_ver}-{PKG_REV}-x86-64.pkg.tar.zst"));
    install_file(&built[0], &out_pkg, 0o644)?;
    println!("[OK] Built package: {}", out_pkg.display());
    Ok(())
}

/// Container-internal step for AppImage assembly (executed inside `ubuntu:24.04` Docker container).
pub fn cmd_appimage_internal(repo_dir: &Path, appimagetool_bin: &Path, out_dir: &Path) -> Result<(), String> {
    let pkg_ver = read_pkg_version(repo_dir)?;
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/cargo-target"));

    println!("=== Building AppImage ({PKG_NAME} v{pkg_ver}, x86-64) ===");
    run_status(
        Command::new("cargo")
            .args(["build", "--manifest-path"])
            .arg(repo_dir.join("app/Cargo.toml"))
            .args(["--release", "--locked", "--offline"])
            .env("CARGO_TARGET_DIR", &target_dir),
        "cargo build release (AppImage)",
    )?;

    let bin_src = target_dir.join("release/sbx-command");
    let appdir = PathBuf::from("/tmp/AppDir");
    let _ = fs::remove_dir_all(&appdir);
    ensure_dir(&appdir.join("usr/bin"))?;
    ensure_dir(&appdir.join("usr/lib"))?;

    stage_tree(repo_dir, &appdir, &bin_src, true)?;

    for util in ["/usr/bin/speaker-test", "/usr/bin/lspci"] {
        let src = Path::new(util);
        if src.is_file()
            && let Some(name) = src.file_name()
        {
            install_file(src, &appdir.join("usr/bin").join(name), 0o755)?;
        }
    }
    let pci_ids = Path::new("/usr/share/misc/pci.ids");
    if pci_ids.is_file() {
        install_file(pci_ids, &appdir.join("usr/share/misc/pci.ids"), 0o644)?;
    }
    let usr_alsa = Path::new("/usr/share/alsa");
    if usr_alsa.is_dir() {
        copy_dir_recursive(usr_alsa, &appdir.join("usr/share/alsa"), &[])?;
    }

    let desktop_path = appdir.join("usr/share/applications/sbx-command.desktop");
    let desktop_txt = fs::read_to_string(&desktop_path).map_err(|e| e.to_string())?;
    let rewritten: String = desktop_txt
        .lines()
        .map(|l| {
            if let Some(rest) = l.strip_prefix("Exec=/usr/bin/") {
                format!("Exec={rest}\n")
            } else if l.starts_with("Icon=") {
                "Icon=sbx-command\n".to_string()
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    write_text_mode(&desktop_path, &rewritten, 0o644)?;
    symlink_force(
        "usr/share/applications/sbx-command.desktop",
        &appdir.join("sbx-command.desktop"),
    )?;

    run_status(
        Command::new("rsvg-convert")
            .args(["-w", "256", "-h", "256"])
            .arg(repo_dir.join("packaging/sbx-command.svg"))
            .arg("-o")
            .arg(appdir.join("sbx-command.png")),
        "rsvg-convert icon",
    )?;
    let _ = fs::remove_file(appdir.join(".DirIcon"));

    bundle_appdir(&appdir)?;
    // Install AppRun as an identical copy after patchelf so SquashFS deduplicates the 14 MB ELF (0 extra bytes).
    install_file(&appdir.join("usr/bin/sbx-command"), &appdir.join("AppRun"), 0o755)?;

    let out_name = format!("{PKG_NAME}-{pkg_ver}-x86-64.AppImage");
    let tmp_out = PathBuf::from("/tmp").join(&out_name);
    run_status(
        Command::new(appimagetool_bin)
            .arg("--no-appstream")
            .arg(&appdir)
            .arg(&tmp_out)
            .env("ARCH", "x86_64"),
        "appimagetool",
    )?;
    fs::set_permissions(&tmp_out, fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;

    ensure_dir(out_dir)?;
    let final_out = out_dir.join(&out_name);
    install_file(&tmp_out, &final_out, 0o755)?;
    Ok(())
}

/// Builds a universal `x86-64` AppImage inside `ubuntu:24.04` Docker (`glibc 2.39`).
pub fn cmd_appimage(repo_dir: &Path) -> Result<(), String> {
    let out_dir = repo_dir.join("dist");
    ensure_dir(&out_dir)?;
    let base_image = std::env::var("APPIMAGE_BASE_IMAGE").unwrap_or_else(|_| "ubuntu:24.04".into());
    let tool_url =
        std::env::var("APPIMAGETOOL_URL").unwrap_or_else(|_| DEFAULT_APPIMAGETOOL_URL.into());
    let (host_uid, host_gid) = current_uid_gid()?;

    let stage = TempDir::new("sbx-appimage-host")?;
    let vendor_dir = stage.path().join("vendor");
    let src_stage = stage.path().join("repo");
    let tools_dir = stage.path().join("tools");
    ensure_dir(&tools_dir)?;

    vendor_crates(repo_dir, &vendor_dir)?;
    stage_clean_repo_tree(repo_dir, &src_stage)?;
    write_vendored_cargo_config(&src_stage, "/work/vendor")?;

    println!("[1] Fetching official appimagetool-x86_64.AppImage...");
    let tool_bin = tools_dir.join("appimagetool.AppImage");
    run_status(
        Command::new("curl")
            .args(["-sfL", "--proto", "=https", "--tlsv1.2", &tool_url, "-o"])
            .arg(&tool_bin),
        "curl appimagetool",
    )?;
    fs::set_permissions(&tool_bin, fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    if fs::metadata(&tool_bin).map(|m| m.len()).unwrap_or(0) == 0 {
        return Err("Downloaded empty appimagetool.AppImage".into());
    }

    println!("=== Building unified AppImage (sbx-command, x86-64) ===");
    let container_script = format!(
        r#"
echo 'Acquire::ForceIPv4 "true";' > /etc/apt/apt.conf.d/99force-ipv4
apt_update_safe() {{
  if ! apt-get update -qq 2>/tmp/apt.err; then
    if grep -q "is not valid yet" /tmp/apt.err && ! grep -qvE "^(W:|E:|Err:|Get:|Hit:|Sub-process|Reading)" /tmp/apt.err; then
      echo 'Acquire::Check-Date "false";' > /etc/apt/apt.conf.d/99clock-skew
      apt-get update -qq
    else
      cat /tmp/apt.err >&2
      exit 1
    fi
  fi
}}
apt_update_safe
apt-get install -y -qq --no-install-recommends curl ca-certificates >/dev/null
if [[ -f /etc/apt/sources.list.d/ubuntu.sources ]]; then
  SPD="$(curl -r 0-524287 -sL --max-time 3 -o /dev/null -w "%{{speed_download}}" http://archive.ubuntu.com/ubuntu/ls-lR.gz 2>/dev/null | cut -d. -f1 || echo 0)"
  if [[ "${{SPD:-0}}" -lt 400000 ]]; then
    echo "[!] Ubuntu archive slow (${{SPD:-0}} B/s); switching apt sources to mirror.yandex.ru/ubuntu..."
    sed -i \
      -e "s|http://archive.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" \
      -e "s|http://security.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" \
      /etc/apt/sources.list.d/ubuntu.sources
    apt_update_safe
  fi
fi
apt-get install -y -qq --no-install-recommends \
  build-essential pkg-config libasound2-dev rustup \
  patchelf desktop-file-utils file alsa-utils pciutils usbutils \
  librsvg2-bin hicolor-icon-theme >/dev/null
export RUSTUP_HOME=/tmp/rustup
mkdir -p "$RUSTUP_HOME"
rustup toolchain install stable --profile minimal --no-self-update >/dev/null
rustup default stable >/dev/null
(cd /tmp && /work/tools/appimagetool.AppImage --appimage-extract >/dev/null)
cp -a /work/src-ro /tmp/repo
mkdir -p "$CARGO_HOME"
ln -sf /tmp/repo/.cargo/config.toml "$CARGO_HOME/config.toml"
export CARGO_TARGET_DIR=/tmp/cargo-target
cargo build --manifest-path /tmp/repo/xtask/Cargo.toml --release --offline --target-dir /tmp/xtask-target
/tmp/xtask-target/release/xtask appimage-internal --repo /tmp/repo --appimagetool /tmp/squashfs-root/AppRun --out /work/out
chown {host_uid}:{host_gid} /work/out/*.AppImage
"#
    );

    run_status(
        Command::new("docker")
            .args(["run", "--rm"])
            .args(["-v", &format!("{}:/work/src-ro:ro", src_stage.display())])
            .args(["-v", &format!("{}:/work/vendor:ro", vendor_dir.display())])
            .args(["-v", &format!("{}:/work/tools:ro", tools_dir.display())])
            .args(["-v", &format!("{}:/work/out", out_dir.display())])
            .args([
                "-e",
                "DEBIAN_FRONTEND=noninteractive",
                "-e",
                "CARGO_HOME=/tmp/sbx-cargo",
                &base_image,
                "bash",
                "-euo",
                "pipefail",
                "-c",
                &container_script,
            ]),
        "docker build AppImage",
    )?;

    write_sha256sums(&out_dir)?;
    println!("\n=== AppImage artifacts in {} ===", out_dir.display());
    print_dist_summary(&out_dir)
}

/// Orchestrates universal `deb`, `rpm`, `arch`, and `appimage` builds in reproducible Docker containers.
pub fn cmd_docker(repo_dir: &Path, raw_targets: &[String]) -> Result<(), String> {
    let targets: Vec<&str> = if raw_targets.is_empty() || raw_targets[0] == "all" {
        vec!["deb", "rpm", "arch", "appimage"]
    } else {
        raw_targets.iter().map(String::as_str).collect()
    };

    let out_dir = repo_dir.join("dist");
    ensure_dir(&out_dir)?;
    let (host_uid, host_gid) = current_uid_gid()?;

    let need_container_src = targets
        .iter()
        .any(|t| matches!(*t, "deb" | "rpm" | "arch" | "pkg.tar.zst"));
    let mut vendor_dir = PathBuf::new();
    let mut src_copy = PathBuf::new();

    let _stage_guard = if need_container_src {
        let stage = TempDir::new("sbx-docker-src")?;
        vendor_dir = stage.path().join("vendor");
        src_copy = stage.path().join("repo");
        vendor_crates(repo_dir, &vendor_dir)?;
        stage_clean_repo_tree(repo_dir, &src_copy)?;
        write_vendored_cargo_config(&src_copy, "/work/vendor")?;
        Some(stage)
    } else {
        None
    };

    for target in targets {
        match target {
            "deb" => run_docker_deb(&src_copy, &vendor_dir, &out_dir, host_uid, host_gid)?,
            "rpm" => run_docker_rpm(&src_copy, &vendor_dir, &out_dir, host_uid, host_gid)?,
            "arch" | "pkg.tar.zst" => {
                run_docker_arch(&src_copy, &vendor_dir, &out_dir, host_uid, host_gid)?
            }
            "appimage" | "AppImage" => cmd_appimage(repo_dir)?,
            other => {
                return Err(format!(
                    "Unknown docker target '{other}' (expected: all, deb, rpm, arch, appimage)"
                ));
            }
        }
    }

    write_sha256sums(&out_dir)?;
    println!("\n=== Artifacts in {} ===", out_dir.display());
    print_dist_summary(&out_dir)
}

fn run_docker_deb(
    src_copy: &Path,
    vendor_dir: &Path,
    out_dir: &Path,
    host_uid: u32,
    host_gid: u32,
) -> Result<(), String> {
    println!("=== Building universal .deb (x86-64) ===");
    let script = format!(
        r#"
echo 'Acquire::ForceIPv4 "true";' > /etc/apt/apt.conf.d/99force-ipv4
apt_update_safe() {{
  if ! apt-get update -qq 2>/tmp/apt.err; then
    if grep -q "is not valid yet" /tmp/apt.err && ! grep -qvE "^(W:|E:|Err:|Get:|Hit:|Sub-process|Reading)" /tmp/apt.err; then
      echo 'Acquire::Check-Date "false";' > /etc/apt/apt.conf.d/99clock-skew
      apt-get update -qq
    else
      cat /tmp/apt.err >&2
      exit 1
    fi
  fi
}}
apt_update_safe
apt-get install -y -qq --no-install-recommends curl ca-certificates >/dev/null
if [[ -f /etc/apt/sources.list.d/ubuntu.sources ]]; then
  SPD="$(curl -r 0-524287 -sL --max-time 3 -o /dev/null -w "%{{speed_download}}" http://archive.ubuntu.com/ubuntu/ls-lR.gz 2>/dev/null | cut -d. -f1 || echo 0)"
  if [[ "${{SPD:-0}}" -lt 400000 ]]; then
    echo "[!] Ubuntu archive slow (${{SPD:-0}} B/s); switching apt sources to mirror.yandex.ru/ubuntu..."
    sed -i \
      -e "s|http://archive.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" \
      -e "s|http://security.ubuntu.com/ubuntu|http://mirror.yandex.ru/ubuntu|g" \
      /etc/apt/sources.list.d/ubuntu.sources
    apt_update_safe
  fi
fi
apt-get install -y -qq --no-install-recommends \
  build-essential pkg-config libasound2-dev dpkg-dev fakeroot file alsa-utils pciutils rustup ca-certificates >/dev/null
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
cargo build --manifest-path /work/repo/xtask/Cargo.toml --release --offline --target-dir /tmp/xtask-target
/tmp/xtask-target/release/xtask deb
cp -f /work/repo/dist/*.deb /work/out/
chown {host_uid}:{host_gid} /work/out/*.deb
rm -rf /work/repo/dist
"#
    );
    run_status(
        Command::new("docker")
            .args(["run", "--rm"])
            .args(["-v", &format!("{}:/work/repo", src_copy.display())])
            .args(["-v", &format!("{}:/work/vendor:ro", vendor_dir.display())])
            .args(["-v", &format!("{}:/work/out", out_dir.display())])
            .args([
                "-e",
                "DEBIAN_FRONTEND=noninteractive",
                "ubuntu:24.04",
                "bash",
                "-euo",
                "pipefail",
                "-c",
                &script,
            ]),
        "docker build deb",
    )
}

fn run_docker_rpm(
    src_copy: &Path,
    vendor_dir: &Path,
    out_dir: &Path,
    host_uid: u32,
    host_gid: u32,
) -> Result<(), String> {
    println!("=== Building universal .rpm (x86-64) ===");
    let script = format!(
        r#"
zypper --non-interactive --quiet refresh
zypper --non-interactive --quiet install --no-recommends \
  rpm-build rust cargo gcc pkg-config alsa-devel alsa-utils pciutils tar gzip >/dev/null
cargo build --manifest-path /work/repo/xtask/Cargo.toml --release --offline --target-dir /tmp/xtask-target
/tmp/xtask-target/release/xtask rpm --vendor /work/vendor
cp -f /work/repo/dist/*.rpm /work/out/
chown {host_uid}:{host_gid} /work/out/*.rpm
rm -rf /work/repo/dist
"#
    );
    run_status(
        Command::new("docker")
            .args(["run", "--rm"])
            .args(["-v", &format!("{}:/work/repo", src_copy.display())])
            .args(["-v", &format!("{}:/work/vendor:ro", vendor_dir.display())])
            .args(["-v", &format!("{}:/work/out", out_dir.display())])
            .args([
                "opensuse/leap:16.0",
                "bash",
                "-euo",
                "pipefail",
                "-c",
                &script,
            ]),
        "docker build rpm",
    )
}

fn run_docker_arch(
    src_copy: &Path,
    vendor_dir: &Path,
    out_dir: &Path,
    host_uid: u32,
    host_gid: u32,
) -> Result<(), String> {
    println!("=== Building universal .pkg.tar.zst (x86-64) ===");
    let script = format!(
        r#"
pacman -Syu --noconfirm --quiet base-devel rust pkgconf alsa-lib alsa-utils pciutils >/dev/null
useradd -m -s /bin/bash builder
mkdir -p /tmp/build-work
cp -a /work/repo /tmp/build-work/repo
chown -R builder:builder /tmp/build-work
su - builder -c "cargo build --manifest-path /tmp/build-work/repo/xtask/Cargo.toml --release --offline --target-dir /tmp/build-work/xtask-target && /tmp/build-work/xtask-target/release/xtask arch --vendor /work/vendor"
cp -f /tmp/build-work/repo/dist/*.pkg.tar.zst /work/out/
chown {host_uid}:{host_gid} /work/out/*.pkg.tar.zst
"#
    );
    run_status(
        Command::new("docker")
            .args(["run", "--rm"])
            .args(["-v", &format!("{}:/work/repo", src_copy.display())])
            .args(["-v", &format!("{}:/work/vendor:ro", vendor_dir.display())])
            .args(["-v", &format!("{}:/work/out", out_dir.display())])
            .args([
                "archlinux:latest",
                "bash",
                "-euo",
                "pipefail",
                "-c",
                &script,
            ]),
        "docker build arch",
    )
}

fn print_dist_summary(out_dir: &Path) -> Result<(), String> {
    let _ = run_status(Command::new("ls").arg("-lh").arg(out_dir), "ls dist");
    let sums = out_dir.join("SHA256SUMS.txt");
    if sums.is_file() {
        let txt = fs::read_to_string(sums).map_err(|e| e.to_string())?;
        print!("{txt}");
    }
    Ok(())
}

fn find_files_with_suffix(dir: &Path, suffix: &str) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    walk_collect(dir, &mut |p| {
        if p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|s| s.ends_with(suffix))
        {
            out.push(p.to_path_buf());
        }
    })?;
    out.sort();
    Ok(out)
}

fn find_files_containing(dir: &Path, needle: &str) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    walk_collect(dir, &mut |p| {
        if p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|s| s.contains(needle))
        {
            out.push(p.to_path_buf());
        }
    })?;
    out.sort();
    Ok(out)
}

fn walk_collect(dir: &Path, cb: &mut impl FnMut(&Path)) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let p = entry.path();
        if p.is_dir() {
            walk_collect(&p, cb)?;
        } else if p.is_file() {
            cb(&p);
        }
    }
    Ok(())
}
