<div align="center">

# Unofficial Linux Control Center for Creative Sound Blaster

**`sbx-command` (GTK4) & `sbx-command-kde` (KDE Plasma 6 / Qt 6) for Creative Sound Blaster AE-7, AE-9 / AE-9 PE, AE-5 / AE-5 Plus / Pure Edition, Sound Blaster Z / Z SE, Audigy Fx V2, and Audigy Fx Pro (Ubuntu, Debian, Fedora, openSUSE, Arch)**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![GTK4](https://img.shields.io/badge/UI-GTK4-4A86CF?logo=gnome)](https://gtk.org/)
[![KDE Plasma 6](https://img.shields.io/badge/KDE_Plasma_6-Qt_6-1D99F3?logo=kde)](https://kde.org/)
[![ALSA](https://img.shields.io/badge/Audio-ALSA%20%2B%20CA0132%20%2B%20HDA%2FUSB-red)](https://www.alsa-project.org/)
[![License: GPL-2.0+](https://img.shields.io/badge/License-GPL--2.0--or--later-blue.svg)](#license)

<br/>

<img src="docs/screenshot.jpg" alt="GNOME / GTK4 interface (sbx-command) showing Sound Blaster AE-7 SBX Acoustic Engine" width="860" />
<br/>
<sub><b>GNOME / GTK4 Edition (<code>sbx-command</code>)</b></sub>

<br/><br/>

<img src="docs/screenshot-kde.jpg" alt="KDE Plasma 6 / Qt 6 interface (sbx-command-kde) showing Sound Blaster AE-7 SBX Acoustic Engine" width="860" />
<br/>
<sub><b>KDE Plasma 6 / Qt 6 Edition (<code>sbx-command-kde</code>)</b></sub>

</div>

---

## Architecture

```mermaid
flowchart LR
    GTK["GTK4 UI (sbx-command)"] --> Backend["Rust Core & ALSA Backend (sbx_core)"]
    KDE["KDE Plasma 6 / Qt 6 UI (sbx-command-kde)"] -->|"C FFI (libsbx_core.a)"| Backend
    Backend -->|"CA0132 Cards (AE-7 / AE-9 / AE-5 / Z)"| CA0132["snd-hda-codec-ca0132 / verzic/sb-ae9 / DKMS"]
    Backend -->|"Audigy Fx V2 (ALC1220)"| Realtek["snd-hda-codec-realtek (Channel Mode, Auto-Mute, 7.1)"]
    Backend -->|"Audigy Fx Pro (USB ALC4082)"| Usb["snd-usb-audio (041e:32b7, 7.1 Side/Front/Surround)"]
    Backend -->|"Demo Mode (--demo-model ae7|ae9|ae5|sbz|fxv2|fxpro)"| Sim["Hardware Capability Simulator"]
    PipeWire["WirePlumber Rules (51-ae7.conf / 52-ae9-no-capture.conf)"] -. "Output Select & AE-9 safety" .-> CA0132
```

---

## Overview
Sound Blaster desktop cards on Linux span **three hardware architectures**:
- **Creative CA0132 DSP HDA** (`snd-hda-codec-ca0132`): **Sound Blaster AE-7**, **AE-5 / AE-5 Plus / Pure Edition**, **Z / Z SE / ZxR**, and **Sound Blaster AE-9 / AE-9 PE** (via [verzic/sb-ae9](https://github.com/verzic/sb-ae9)).
- **Realtek HDA Codec (`snd_hda_codec_realtek`)**: **Sound Blaster Audigy Fx V2 (`SB1870`, ALC1220)** and classic **Audigy Fx (`SB1570`, ALC898)**.
- **USB Audio Class (`snd_usb_audio`)**: **Sound Blaster Audigy Fx Pro (`SB1970`, PCIe-to-USB + Realtek ALC4082 `041e:32b7`)**.

sbx-command solves two problems across Ubuntu, Debian, Fedora, openSUSE, and Arch Linux:
1. **Fixes common "no sound" issues immediately**: jack auto-detect override, `Output Select` / `AE-9 Output` / `Auto-Mute Mode` routing, PipeWire/WirePlumber mixer-path reset prevention, `Master >= 80%` scaling rule, `ctefx.bin` + `ae9-dsp-output-overlay.bin` checks, and ASMedia/Tundra bridge diagnostics.
2. **Replicates Windows Sound Blaster Command with honest hardware capability detection** across two native frontends sharing one Rust ALSA/DSP core (`sbx_core`):
   - **GTK4 (`sbx-command`)** for GNOME / standard desktop environments
   - **KDE Plasma 6 / Qt 6 (`sbx-command-kde`)** with native Breeze styling, Plasma 6 system color scheme tracking (`Dark` / `Light` / `System`), `QPainter` EQ curve, and zero GTK runtime dependencies

> **Note on Sound Blaster AE-X**: Sound Blaster AE-X is intentionally excluded because no physical hardware unit is available for testing.

## Supported Cards (Auto-Detected via PCI Subsystem, HDA Codec, USB VID:PID & ALSA)
| Card Model | Linux Driver & ID | Adaptive UI & Kernel Features |
| :--- | :--- | :--- |
| **Sound Blaster AE-7** | `ca0132` (`1102:0081`) | Full SBX DSP, 10-band EQ + Preamp, Xamp Headphone Gain, ESS SABRE DAC filters, 2 inputs (`Rear Mic`, `Line In`) |
| **Sound Blaster AE-9 / AE-9 PE** | `sb-ae9` (`1102:0071` / `0073`) | Hardware SBX DSP & 10-band EQ, `AE-9 Output` routing, Xamp Gain, ESS SABRE filters, `sbx-extract-ae9` extractor; **analog capture is locked off by default** to match `verzic/sb-ae9` safety guard |
| **Sound BlasterX AE-5 / AE-5 Plus / Pure** | `ca0132` (`1102:0051` / `0191`) | Full SBX DSP, EQ + Preamp, Xamp Gain, SABRE filters, **3 inputs (`+ Front Mic`)**, **AE-5 RGB LED Strip (`AE-5 LED Strip`)** |
| **Sound Blaster Z / Z SE / ZxR** | `ca0132` (`1102:0010`/`0023`/`0027`/`0033`) | Full SBX DSP, EQ + Preamp, Direct Mode, **3 inputs (`+ Front Mic`)**; gracefully disables absent Xamp/SABRE controls |
| **Sound Blaster Audigy Fx V2** (`SB1870` / `SB1570`) | `snd-hda-codec-realtek` (`10ec:1220` sub `1102:0048`) | ALSA `Auto-Mute Mode`, `Channel Mode` (`2ch`/`4ch`/`6ch`/`8ch`), **7.1 mixer (`+ Side`)**, Rear/Front Mic Boost; hardware SBX/CrystalVoice/EQ disabled honestly (Windows-only APOs — use EasyEffects on Linux) |
| **Sound Blaster Audigy Fx Pro** (`SB1970`) | `snd-usb-audio` (`041e:32b7`, ALC4082) | USB Audio Class `PCM` / `Speaker` / **7.1 mixer (`+ Side`)** & capture volume; hardware SBX/CrystalVoice/EQ disabled honestly (Windows-only APOs) |

> Offline UI/profile simulation works for any supported model via `--demo-model ae7|ae9|ae5|sbz|fxv2|fxpro`.

## Sound Blaster AE-9 Notes (`verzic/sb-ae9`)
- **432-byte DSP Overlay (`ae9-dsp-output-overlay.bin`)**: Proprietary Creative firmware is never bundled in packages. Use the included local extractor with your own installer from Creative support:
  ```bash
  sbx-extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe
  # (or sbx-kde-extract-ae9 if only KDE package is installed)
  ```
- **Capture Safety Guard**: Opening the analog Capture stream on AE-9 without full ADC bring-up can cause hardware freezes (`Hazard 4` in `verzic/sb-ae9`). The Recording tab locks Capture controls on AE-9, and an optional WirePlumber fragment is installed to `/usr/share/sbx-command*/wireplumber/52-ae9-no-capture.conf`.
- **IOMMU Recommendation**: Add `iommu=pt` to kernel boot parameters on AMD-Vi / Intel VT-d boards if audio drops with `IO_PAGE_FAULT`.

## Key Features
- **Modern Adaptive UI**:
  - **Theme Switcher**: `System` (follows GNOME/GTK or Plasma 6 Breeze dark/light setting by default), `Dark`, and `Light` modes — including a theme-aware 10-band frequency response plot.
  - **System Language Auto-Detection & All 13 Sound Blaster Command Languages**: Dropdown selector matching the Theme control, starting with **System** (automatically detects the OS / Plasma 6 locale from `LC_ALL`, `LC_MESSAGES`, `LANGUAGE`, `LANG`, `plasma-localerc`, and `/etc/locale.conf` by default) followed by **English**, **Deutsch**, **Español**, **Français**, **Italiano**, **简体中文**, **繁體中文**, **日本語**, **한국어**, **Polski**, **Русский**, **Nederlands**, and **Português**, persisted in `~/.config/sbx-command/settings.json` (and configurable via `--lang system|<code>`).
  - **Capability Masking & Banners**: Unsupported tabs/controls per hardware architecture are cleanly disabled with clear guidance banners instead of non-functional sliders.
  - **AE-5 / AE-5 Plus RGB Lighting**: Adaptive LED Strip card (`1..=100` LEDs, R/G/B sliders, color presets) wired to ALSA `ElemIface::Card` `"AE-5 LED Strip"` and `"AE-5 LED Strip Count"`.
- **SBX Acoustic Engine**: Master `OutFX` toggle, `Surround`, `Crystalizer`, `X-Bass`, `Smart Volume`, `Dialog+`, and custom JSON profiles (CA0132 cards).
- **10-Band Hardware Equalizer**: `31 Hz – 16 kHz` (`-24..+24 dB`), hardware EQ presets, `EQ Preamp`, and live interactive response curve (CA0132 cards).
- **Playback, 7.1 Mixer & Calibration**: `Speakers` / `Headphones`, Direct Mode, Xamp Headphone Gain, SABRE DAC filters, dynamic `Channel Mode` / Speaker Configuration, 7.1 `Front`/`Surround`/`Side`/`Center`/`LFE` mixer, and per-channel calibration.
- **Recording & CrystalVoice**: Dynamic ALSA `Input Source` / `Capture Source` enumeration, Mic Boost, capture volume/mute, and CrystalVoice DSP controls.
- **Kernel Driver Extension (`kernel/patches/0001-ca0132-ae7-sbc-controls.patch`)**:
  - Exposes `EQ Preamp Playback Volume`, `Direct Mode Playback Switch`, `FX: Noise Reduction Capture Volume`, `Bass Redirection Sub Gain Playback Volume`, and `Speaker Cal ...` on CA0132 cards.

## Quick Start (Packages in Releases or Local Build)
Download prebuilt packages for **Ubuntu 26.04 / 24.04 LTS**, **Debian 13 (`trixie`)**, **Fedora 45**, **openSUSE (Tumbleweed / Leap 16.0)**, and **Arch Linux** from [GitHub Releases](https://github.com/termitll/sbx-command/releases/latest) — choose either **`sbx-command` (GTK4)** or **`sbx-command-kde` (KDE Plasma 6 / Qt 6)**:

```bash
# --- KDE Plasma 6 (Qt 6, zero GTK dependencies) ---
# Ubuntu 26.04 / 24.04 LTS / Debian 13 Trixie (amd64)
sudo apt install ./sbx-command-kde_0.6.1-1+ubuntu26.04_amd64.deb
sudo apt install ./sbx-command-kde_0.6.1-1+ubuntu24.04_amd64.deb
sudo apt install ./sbx-command-kde_0.6.1-1+debian13_amd64.deb

# Fedora 45 (x86_64)
sudo dnf install ./sbx-command-kde-0.6.1-1.fc45.x86_64.rpm

# openSUSE Tumbleweed / Leap 16.0 (x86_64)
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.6.1-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.6.1-1.opensuse_leap16.0.x86_64.rpm

# Arch Linux (x86_64)
sudo pacman -U ./sbx-command-kde-0.6.1-1-x86_64.pkg.tar.zst

# Universal Snap (core26, classic confinement — direct hardware & host access)
sudo snap install --classic --dangerous ./sbx-command-kde_0.6.1_amd64.snap

# Portable AppImage (built on Ubuntu 26.04)
chmod +x ./sbx-command-kde-0.6.1-x86_64.AppImage && ./sbx-command-kde-0.6.1-x86_64.AppImage

# --- GTK4 Edition (sbx-command) ---
sudo apt install ./sbx-command_0.6.1-1+ubuntu26.04_amd64.deb       # Ubuntu 26.04
sudo apt install ./sbx-command_0.6.1-1+ubuntu24.04_amd64.deb       # Ubuntu 24.04 LTS
sudo apt install ./sbx-command_0.6.1-1+debian13_amd64.deb          # Debian 13
sudo dnf install ./sbx-command-0.6.1-1.fc45.x86_64.rpm             # Fedora 45
sudo zypper --no-gpg-checks install ./sbx-command-0.6.1-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-0.6.1-1.opensuse_leap16.0.x86_64.rpm
sudo pacman -U ./sbx-command-0.6.1-1-x86_64.pkg.tar.zst            # Arch Linux

# Universal Snap (core26, classic confinement — direct hardware & host access)
sudo snap install --classic --dangerous ./sbx-command_0.6.1_amd64.snap

# Portable AppImage (built on Ubuntu 26.04)
chmod +x ./sbx-command-0.6.1-x86_64.AppImage && ./sbx-command-0.6.1-x86_64.AppImage
```

> **Snap note:** `classic` snaps expose helper commands as `sbx-command.<cmd>` / `sbx-command-kde.<cmd>` (`diagnose`, `fix-sound`, `extract-ae9`, and `sudo sbx-command.install-dkms`) with direct access to ALSA devices, host WirePlumber configs, and kernel DKMS.
>
> **AppImage note:** Portable AppImages support `--diagnose`, `--fix-sound`, `--extract-ae9`, and `sudo ... --install-dkms` directly (or via `sbx-command-<cmd>` symlinks).

After installation:
```bash
# 1. Diagnose hardware, firmware, PCIe/USB topology, and ALSA controls
sbx-diagnose             # or: sbx-kde-diagnose

# 2. Get sound working immediately (headphone or speakers)
sbx-fix-sound headphone  # or: sbx-kde-fix-sound headphone

# 3. AE-9 only: extract 432B DSP overlay from Creative installer (for verzic/sb-ae9)
sbx-extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe

# 4. (Optional CA0132) Install extended ca0132 controls via DKMS
sudo sbx-install-dkms    # or: sudo sbx-kde-install-dkms

# 5. Launch GUI (or simulate any supported card / language offline)
sbx-command-kde                                  # KDE Plasma 6 (Qt 6, System language)
sbx-command                                      # GTK4 (System language)
sbx-command-kde --demo-model ae9                 # Simulate AE-9 / AE-9 PE
sbx-command-kde --demo-model fxv2 --lang ja      # Simulate Audigy Fx V2 in Japanese
sbx-command-kde --demo-model fxpro --lang system # Simulate Audigy Fx Pro using OS locale
```

## Build Packages or Compile from Source
```bash
# Build native packages locally (pass --kde for KDE Plasma 6 packages)
./packaging/build-deb.sh [--kde]                 # Debian / Ubuntu (.deb)
./packaging/build-rpm.sh [--kde]                 # Fedora / openSUSE (.rpm)
./packaging/build-arch.sh [--kde]                # Arch Linux (.pkg.tar.zst, non-root)
./packaging/build-distros-docker.sh [--kde]      # Build Ubuntu 24.04, Debian, Fedora 45, openSUSE & Arch via Docker
./packaging/build-snap.sh [--gtk|--kde|all]      # Build core26 classic .snap packages (Ubuntu 26.04 / snapcraft 9.3.0)
./packaging/build-appimage.sh [--gtk|--kde|all]  # Build portable .AppImage packages (Ubuntu 26.04)

# Or compile KDE Plasma 6 UI directly from source
cargo test --manifest-path app/Cargo.toml --no-default-features --features kde-ffi
cargo build --manifest-path app/Cargo.toml --no-default-features --features kde-ffi --release
cmake -S kde -B kde/build -DCMAKE_BUILD_TYPE=Release
cmake --build kde/build -j"$(nproc)"
./kde/build/sbx-command-kde --demo-model ae9
```

## Repository Structure
- `app/` — Rust (`sbx_core` library + C FFI + `gtk4` UI) source & unit tests
- `kde/` — KDE Plasma 6 / Qt 6 (`Widgets`) frontend (`sbx-command-kde`) linking `libsbx_core.a`
- `docs/` — UI screenshots (`docs/screenshot.jpg`, `docs/screenshot-kde.jpg`)
- `kernel/patches/` — `0001-ca0132-ae7-sbc-controls.patch` for `ca0132.c` / `patch_ca0132.c`
- `kernel/dkms/` — DKMS build & installer (`install-ae7-dkms.sh`)
- `scripts/` — `diagnose-ae7.sh`, `fix-sound-now.sh`, and `extract-ae9-overlay.sh`
- `configs/` — WirePlumber (`51-ae7.conf`, `52-ae9-no-capture.conf`) and optional `modprobe.d` rules
- `packaging/` — shared tree stager (`stage-tree.sh`), `.deb` (`build-deb.sh`), `.rpm` (`rpm/sbx-command*.spec`, `build-rpm.sh`), Arch (`arch/`, `arch-kde/`, `build-arch.sh`), Snap (`snap/`, `build-snap.sh`), AppImage (`appimage/`, `build-appimage.sh`), Docker multi-distro builder (`build-distros-docker.sh`), desktop entries, and SVG icon

## License
[GPL-2.0-or-later](LICENSE) — kernel patch and DKMS module files under `kernel/` are licensed under `GPL-2.0` for Linux kernel compatibility.

---

**Disclaimer:** This is an independent, unofficial open-source project (`SBX Command`) and is not affiliated with, endorsed by, or sponsored by Creative Technology Ltd. Sound Blaster is a registered trademark of Creative Technology Ltd. All other trademarks are the property of their respective owners.
