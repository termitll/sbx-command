# Changelog

All notable changes to `sbx-command` are documented in this file.

## [0.8.0] - 2026-12-29

### Changed
- Synchronized the pure-Rust `iced` UI design with `sbx-command-win` `v0.3.7` while keeping all Linux ALSA controls intact:
  - Window default size `1140×760` (min `940×620`) and `Playback` set as the default landing tab and first sidebar item.
  - Symmetrical centered header (`left_slot` reserved for single-line clipped error messages) with inline Theme and 5-column Language picker drawers replacing `pick_list` dropdowns.
  - Sidebar brand title resized to `12.0` with tighter spacing and version-only footer (`v0.8.0`).
  - Footer updated across all 13 locales (`Sound` / `Refresh`), placing the mute-aware speaker icon to the right of the `Sound` toggle next to the volume slider (preserving the low-master tooltip warning).
  - Playback tab: `chip_button` rows for Active Output, Headphone Gain, ESS SABRE DAC Filter, Direct Mode (`DSP Mode` / `Direct Stereo`), and horizontally scrollable Speaker Configuration strip; preserved Jack Auto-Detect, Speaker Test, AE-5 RGB LED Strip, Bass Redirection, and 6-ch Speaker Calibration.
  - SBX tab: hero SBX Profiles card with count badge, slim Acoustic Engine master toggle bar, and a single unified card with compact effect rows and `Smart Volume Mode` chip buttons.
  - About tab: aligned `info_row` labels (`185.0`) and `link_button` for the repository URL.

### Added
- Added `CHANGELOG.md` and `deny.toml` (`GPL-2.0-or-later` compatible dependency license policy).
- Added GitHub Actions workflows (`.github/workflows/ci.yml` and `.github/workflows/release.yml`) for automated testing, license verification, and building/publishing universal `x86-64` `.deb`, `.rpm`, `.pkg.tar.zst`, and `.AppImage` release artifacts.

## [0.7.1] - 2026-12-12

### Changed
- Rewrote build, staging, AppImage library bundling, SHA-256 checksum generation, and AppRun launcher in pure Rust (`xtask` + `app/src/main.rs`).
- Removed Python and packaging shell scripts; retained only mandatory RPM spec, Arch `PKGBUILD`, and kernel DKMS files.

## [0.7.0] - 2026-12-12

### Changed
- Rewrote UI in pure Rust (`iced 0.14` + `tiny-skia`), removing GTK4, Qt6/KDE, C FFI, Snap, and shell helpers.
- Replaced shell/Python CLI utilities with built-in Rust subcommands and multi-call symlinks.
- Unified packaging to one DE-agnostic `x86-64` artifact per format (`.deb`, `.rpm`, `.pkg.tar.zst`, `AppImage`).

## [0.6.1] - 2026-12-03

### Added
- Added root `LICENSE` (`GPL-2.0`) and SPDX/Copyright headers across all source files.
- Renamed visible app title to `SBX Command` across all 13 locales and `.desktop` entries.

## [0.6.0] - 2026-12-01

### Fixed
- Fixed GTK4 DropDown language-switch freeze and hardware CA0132 equalizer DSP/cache activation.

### Added
- Added About tab with version/GitHub link and built-in redacted Diagnostic Log Collector.
