%global debug_package %{nil}

Name:           sbx-command
Version:        0.8.0
Release:        1
Summary:        Unofficial SBX Command Control Center for Sound Blaster cards

License:        GPL-2.0-or-later
URL:            https://github.com/termitll/sbx-command
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust >= 1.88
BuildRequires:  gcc
BuildRequires:  pkgconfig(alsa)

Requires:       alsa-utils
Requires:       pciutils

Recommends:     fontconfig dkms gcc make curl patch

%description
Unofficial DE-agnostic pure Rust + iced + ALSA control center (SBX Command)
for Creative Sound Blaster AE-7, AE-9 / AE-9 PE (via verzic/sb-ae9),
AE-5 / AE-5 Plus / Pure Edition, Sound Blaster Z / Z SE, Audigy Fx V2,
and Audigy Fx Pro on Linux, with zero GTK4, Qt6, or OpenGL dependencies.
Includes SBX Acoustic Engine, 10-band EQ + Preamp, Headphone Gain,
SABRE DAC Filters, AE-5 RGB LED Strip, Direct Mode, CrystalVoice,
AE-9 DSP overlay extractor, PipeWire/WirePlumber fix, and DKMS patches.

%prep
%setup -q -n %{name}-%{version}

%build
CARGO_ARGS="--manifest-path app/Cargo.toml --release --locked"
XTASK_ARGS="--manifest-path xtask/Cargo.toml --release --target-dir xtask/target"
if [ -d vendor ] && [ -f .cargo/config.toml ]; then
  CARGO_ARGS="$CARGO_ARGS --offline"
  XTASK_ARGS="$XTASK_ARGS --offline"
fi
cargo build $CARGO_ARGS
cargo build $XTASK_ARGS

%install
rm -rf %{buildroot}
./xtask/target/release/xtask stage --root %{buildroot} --bin app/target/release/sbx-command --no-doc

%post
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q %{_datadir}/applications || :
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f %{_datadir}/icons/hicolor || :
fi

%postun
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q %{_datadir}/applications || :
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f %{_datadir}/icons/hicolor || :
fi

%files
%license LICENSE
%doc README.md
%{_bindir}/sbx-command
%{_bindir}/sbx-diagnose
%{_bindir}/sbx-fix-sound
%{_bindir}/sbx-extract-ae9
%{_bindir}/sbx-install-dkms
%{_datadir}/applications/sbx-command.desktop
%{_datadir}/icons/hicolor/scalable/apps/sbx-command.svg
%{_datadir}/sbx-command
%config(noreplace) %{_sysconfdir}/wireplumber/wireplumber.conf.d/51-ae7.conf

%changelog
* Tue Dec 29 2026 termitll <termitll@users.noreply.github.com> - 0.8.0-1
- Synchronize pure-Rust iced UI layout with sbx-command-win v0.3.7 (centered header, inline Theme/Language pickers, Playback first, chip buttons on Playback & SBX, speaker icon right of Sound toggle, version-only sidebar footer)
- Add CHANGELOG.md, deny.toml, and GitHub Actions CI/Release workflows (deb, rpm, pkg.tar.zst, AppImage)
* Sat Dec 12 2026 termitll <termitll@users.noreply.github.com> - 0.7.1-1
- Rewrite build, staging, AppImage library bundling, SHA-256, and AppRun launcher in pure Rust (xtask + app/src/main.rs)
- Remove Python and packaging shell scripts; keep only mandatory spec, PKGBUILD, and kernel DKMS files
* Sat Dec 12 2026 termitll <termitll@users.noreply.github.com> - 0.7.0-1
- Rewrite UI in pure Rust (iced + tiny-skia), removing GTK4, Qt6/KDE, C FFI, Snap, and shell helpers
- Replace shell/Python CLI utilities with built-in Rust subcommands and multi-call symlinks
- Unify packaging to one DE-agnostic x86-64 artifact per format (.deb, .rpm, .pkg.tar.zst, AppImage)
* Thu Dec 03 2026 termitll <termitll@users.noreply.github.com> - 0.6.1-1
- Add root LICENSE (GPL-2.0), SPDX/Copyright headers across all sources, and package %license installation
- Rename visible app title to SBX Command across all 13 locales and .desktop entries
- Replace Valorant placeholder with neutral FPS label
* Tue Dec 01 2026 Contributors <termitll@users.noreply.github.com> - 0.6.0-1
- Fix GTK4 DropDown language-switch freeze and hardware CA0132 equalizer DSP/cache activation
- Add About tab with version & GitHub link and built-in redacted Diagnostic Log Collector
- Add complete rustdoc, Doxygen, and shell script documentation
* Mon Nov 30 2026 Contributors <termitll@users.noreply.github.com> - 0.5.1-1
- Fix security issues (DKMS source verification/fuzzing, backend capability/AE-9 checks, atomic 0600 configs, thread-safe FFI mutex, Ubuntu 24.04 LTS packages)
* Sun Nov 29 2026 Contributors <termitll@users.noreply.github.com> - 0.5.0-1
- Add System language auto-detection option in Language dropdown and rename repository to sbx-command
* Sun Nov 29 2026 Contributors <termitll@users.noreply.github.com> - 0.4.0-1
- Expand localization to all 13 Sound Blaster Command languages with dropdown selector and rename repository to SBCCCL
* Sun Nov 29 2026 Contributors <termitll@users.noreply.github.com> - 0.3.0-1
- Add Sound Blaster AE-9 (verzic/sb-ae9 + overlay extractor), Audigy Fx V2 (ALC1220), and Audigy Fx Pro (USB ALC4082)
* Sun Nov 29 2026 Contributors <termitll@users.noreply.github.com> - 0.2.0-1
- Add Sound BlasterX AE-5 Plus / Pure Edition (RGB LED + 3 inputs) and Sound Blaster Z SE support
* Sun Nov 29 2026 Contributors <termitll@users.noreply.github.com> - 0.1.0-1
- Initial cross-distro RPM package for Fedora and openSUSE
