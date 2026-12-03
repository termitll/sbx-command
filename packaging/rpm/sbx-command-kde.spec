%global debug_package %{nil}

Name:           sbx-command-kde
Version:        0.6.1
Release:        1%{?distro_tag}%{!?distro_tag:%{?dist}}
Summary:        Unofficial SBX Command Control Center for KDE Plasma 6 (Qt 6 + ALSA)

License:        GPL-2.0-or-later
URL:            https://github.com/termitll/sbx-command
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust >= 1.85
BuildRequires:  cmake
BuildRequires:  gcc-c++
BuildRequires:  pkgconfig(alsa)
BuildRequires:  pkgconfig(Qt6Widgets)

Requires:       alsa-utils
Requires:       pciutils

%if 0%{?suse_version}
Recommends:     dkms gcc make curl patch kernel-firmware-sound breeze6-style
%else
Recommends:     dkms gcc make curl patch linux-firmware plasma-breeze
%endif

%description
Unofficial native Rust Core + Qt 6 (KDE Plasma 6 Breeze) + ALSA control center
(SBX Command) for Creative Sound Blaster AE-7, AE-9 / AE-9 PE
(via verzic/sb-ae9), AE-5 / AE-5 Plus / Pure Edition, Sound Blaster Z / Z SE,
Audigy Fx V2, and Audigy Fx Pro on Linux, with zero GTK runtime dependencies.
Includes SBX Acoustic Engine, 10-band EQ + Preamp, Headphone Gain,
SABRE DAC Filters, AE-5 RGB LED Strip, Direct Mode, CrystalVoice,
AE-9 DSP overlay extractor, PipeWire/WirePlumber fix, and DKMS patches.

%prep
%setup -q -n %{name}-%{version}

%build
CARGO_ARGS="--manifest-path app/Cargo.toml --release --locked --no-default-features --features kde-ffi"
if [ -d vendor ] && [ -f .cargo/config.toml ]; then
  CARGO_ARGS="$CARGO_ARGS --offline"
fi
cargo build $CARGO_ARGS

cmake -S kde -B kde-build \
  -DCMAKE_BUILD_TYPE=Release \
  -DSBX_CORE_LIB="$PWD/app/target/release/libsbx_core.a"
cmake --build kde-build -j"%{?_smp_build_ncpus:%{_smp_build_ncpus}}%{!?_smp_build_ncpus:4}"

%install
rm -rf %{buildroot}
bash packaging/stage-tree.sh --variant kde --root %{buildroot} --bin kde-build/sbx-command-kde --no-doc

%post
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q %{_datadir}/applications || :
fi
for cache_cmd in gtk4-update-icon-cache gtk-update-icon-cache; do
  if command -v "$cache_cmd" >/dev/null 2>&1; then
    "$cache_cmd" -q -t -f %{_datadir}/icons/hicolor || :
  fi
done

%postun
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q %{_datadir}/applications || :
fi
for cache_cmd in gtk4-update-icon-cache gtk-update-icon-cache; do
  if command -v "$cache_cmd" >/dev/null 2>&1; then
    "$cache_cmd" -q -t -f %{_datadir}/icons/hicolor || :
  fi
done

%files
%license LICENSE
%doc README.md
%{_bindir}/sbx-command-kde
%{_bindir}/sbx-kde-diagnose
%{_bindir}/sbx-kde-fix-sound
%{_bindir}/sbx-kde-extract-ae9
%{_bindir}/sbx-kde-install-dkms
%dir %{_prefix}/lib/sbx-command-kde
%{_prefix}/lib/sbx-command-kde/diagnose-ae7.sh
%{_prefix}/lib/sbx-command-kde/fix-sound-now.sh
%{_prefix}/lib/sbx-command-kde/extract-ae9-overlay.sh
%{_datadir}/applications/sbx-command-kde.desktop
%{_datadir}/icons/hicolor/scalable/apps/sbx-command-kde.svg
%{_datadir}/sbx-command-kde
%config(noreplace) %{_sysconfdir}/wireplumber/wireplumber.conf.d/52-ae7-kde.conf

%changelog
* Thu Dec 03 2026 termitll <termitll@users.noreply.github.com> - 0.6.1-1
- Add root LICENSE (GPL-2.0), SPDX/Copyright headers across all sources, and package %license installation
- Rename visible app title to SBX Command across all 13 locales and .desktop entries
- Replace Valorant placeholder with neutral FPS label
* Tue Dec 01 2026 Contributors <termitll@users.noreply.github.com> - 0.6.0-1
- Fix hardware CA0132 equalizer DSP/cache activation and match GTK4 DropDown stability
- Add About tab with version & GitHub link and async redacted Diagnostic Log Collector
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
- Initial KDE Plasma 6 (Qt 6 + Rust Core) RPM package for Fedora and openSUSE
