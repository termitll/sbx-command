%global debug_package %{nil}

Name:           sbx-command
Version:        0.1.0
Release:        1%{?distro_tag}%{!?distro_tag:%{?dist}}
Summary:        Sound Blaster AE-7 Command Control Center and Linux CA0132 Tools

License:        GPL-2.0-or-later
URL:            https://github.com/termitll/soundblaster-ae7-command
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust >= 1.85
BuildRequires:  gcc
BuildRequires:  pkgconfig(alsa)
BuildRequires:  pkgconfig(gtk4) >= 4.12

Requires:       alsa-utils
Requires:       pciutils

%if 0%{?suse_version}
Recommends:     dkms gcc make curl patch kernel-firmware-sound
%else
Recommends:     dkms gcc make curl patch linux-firmware
%endif

%description
Native Rust + GTK4 + ALSA control center replicating Sound Blaster Command
for the Creative Sound Blaster AE-7 (CA0132 HDA codec) on Linux.
Includes SBX Acoustic Engine, 10-band EQ + Preamp, Headphone Gain,
SABRE DAC Filters, Direct Mode, CrystalVoice, PipeWire/WirePlumber fix,
and optional DKMS kernel driver extension patches.

%prep
%setup -q -n %{name}-%{version}

%build
CARGO_ARGS="--manifest-path app/Cargo.toml --release --locked"
if [ -d vendor ] && [ -f .cargo/config.toml ]; then
  CARGO_ARGS="$CARGO_ARGS --offline"
fi
cargo build $CARGO_ARGS

%install
rm -rf %{buildroot}
install -d -m 0755 \
  %{buildroot}%{_bindir} \
  %{buildroot}%{_prefix}/lib/sbx-command \
  %{buildroot}%{_datadir}/applications \
  %{buildroot}%{_datadir}/icons/hicolor/scalable/apps \
  %{buildroot}%{_datadir}/sbx-command/wireplumber \
  %{buildroot}%{_datadir}/sbx-command/modprobe.d \
  %{buildroot}%{_datadir}/sbx-command/kernel/patches \
  %{buildroot}%{_datadir}/sbx-command/kernel/dkms \
  %{buildroot}%{_sysconfdir}/wireplumber/wireplumber.conf.d

install -m 0755 app/target/release/sbx-command %{buildroot}%{_bindir}/sbx-command
strip --strip-unneeded %{buildroot}%{_bindir}/sbx-command || :

install -m 0755 scripts/diagnose-ae7.sh %{buildroot}%{_prefix}/lib/sbx-command/diagnose-ae7.sh
install -m 0755 scripts/fix-sound-now.sh %{buildroot}%{_prefix}/lib/sbx-command/fix-sound-now.sh
ln -s ../lib/sbx-command/diagnose-ae7.sh %{buildroot}%{_bindir}/sbx-diagnose
ln -s ../lib/sbx-command/fix-sound-now.sh %{buildroot}%{_bindir}/sbx-fix-sound

install -m 0644 packaging/sbx-command.desktop %{buildroot}%{_datadir}/applications/sbx-command.desktop
install -m 0644 packaging/sbx-command.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/sbx-command.svg

install -m 0644 configs/wireplumber/51-ae7.conf %{buildroot}%{_datadir}/sbx-command/wireplumber/51-ae7.conf
install -m 0644 configs/wireplumber/51-ae7.conf %{buildroot}%{_sysconfdir}/wireplumber/wireplumber.conf.d/51-ae7.conf
install -m 0644 configs/modprobe.d/ae7-hda.conf %{buildroot}%{_datadir}/sbx-command/modprobe.d/ae7-hda.conf

install -m 0644 kernel/patches/0001-ca0132-ae7-sbc-controls.patch \
  %{buildroot}%{_datadir}/sbx-command/kernel/patches/0001-ca0132-ae7-sbc-controls.patch
install -m 0644 kernel/dkms/Kbuild %{buildroot}%{_datadir}/sbx-command/kernel/dkms/Kbuild
install -m 0644 kernel/dkms/Makefile %{buildroot}%{_datadir}/sbx-command/kernel/dkms/Makefile
install -m 0644 kernel/dkms/dkms.conf %{buildroot}%{_datadir}/sbx-command/kernel/dkms/dkms.conf
install -m 0755 kernel/dkms/install-ae7-dkms.sh %{buildroot}%{_datadir}/sbx-command/kernel/dkms/install-ae7-dkms.sh
ln -s ../share/sbx-command/kernel/dkms/install-ae7-dkms.sh %{buildroot}%{_bindir}/sbx-install-dkms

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
%doc README.md
%{_bindir}/sbx-command
%{_bindir}/sbx-diagnose
%{_bindir}/sbx-fix-sound
%{_bindir}/sbx-install-dkms
%dir %{_prefix}/lib/sbx-command
%{_prefix}/lib/sbx-command/diagnose-ae7.sh
%{_prefix}/lib/sbx-command/fix-sound-now.sh
%{_datadir}/applications/sbx-command.desktop
%{_datadir}/icons/hicolor/scalable/apps/sbx-command.svg
%{_datadir}/sbx-command
%config(noreplace) %{_sysconfdir}/wireplumber/wireplumber.conf.d/51-ae7.conf

%changelog
* Sun Nov 29 2026 Contributors <termitll@users.noreply.github.com> - 0.1.0-1
- Initial cross-distro RPM package for Fedora and openSUSE
