<div align="center">

# Sound Blaster Command Control Center for Linux (`sbx-command` / `sbx-command-kde`)

**Native Linux Control Center for Creative Sound Blaster AE-7, AE-9 / AE-9 PE, AE-5 / AE-5 Plus / Pure Edition, Sound Blaster Z / Z SE, Audigy Fx V2, and Audigy Fx Pro (Ubuntu, Debian, Fedora, openSUSE, Arch)**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![GTK4](https://img.shields.io/badge/UI-GTK4-4A86CF?logo=gnome)](https://gtk.org/)
[![KDE Plasma 6](https://img.shields.io/badge/KDE_Plasma_6-Qt_6-1D99F3?logo=kde)](https://kde.org/)
[![ALSA](https://img.shields.io/badge/Audio-ALSA%20%2B%20CA0132%20%2B%20HDA%2FUSB-red)](https://www.alsa-project.org/)
[![License: GPL-2.0+](https://img.shields.io/badge/License-GPL--2.0--or--later-blue.svg)](#license)

[🇬🇧 English Documentation](#-english) • [🇷🇺 Русская документация](#-русский)

</div>

---

## Architecture / Архитектура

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

<a name="-english"></a>
## 🇬🇧 English

### Overview
Sound Blaster desktop cards on Linux span **three hardware architectures**:
- **Creative CA0132 DSP HDA** (`snd-hda-codec-ca0132`): **Sound Blaster AE-7**, **AE-5 / AE-5 Plus / Pure Edition**, **Z / Z SE / ZxR**, and **Sound Blaster AE-9 / AE-9 PE** (via [verzic/sb-ae9](https://github.com/verzic/sb-ae9)).
- **Realtek HDA Codec (`snd_hda_codec_realtek`)**: **Sound Blaster Audigy Fx V2 (`SB1870`, ALC1220)** and classic **Audigy Fx (`SB1570`, ALC898)**.
- **USB Audio Class (`snd_usb_audio`)**: **Sound Blaster Audigy Fx Pro (`SB1970`, PCIe-to-USB + Realtek ALC4082 `041e:32b7`)**.

This project solves two problems across Ubuntu, Debian, Fedora, openSUSE, and Arch Linux:
1. **Fixes common "no sound" issues** immediately (jack auto-detect override, `Output Select` / `AE-9 Output` / `Auto-Mute Mode` routing, PipeWire/WirePlumber mixer-path reset prevention, `Master >= 80%` scaling rule, `ctefx.bin` + `ae9-dsp-output-overlay.bin` checks, and ASMedia/Tundra bridge diagnostics).
2. **Replicates Windows Sound Blaster Command** with **honest hardware capability detection** across two native frontends sharing one Rust ALSA/DSP core (`sbx_core`):
   - **GTK4 (`sbx-command`)** for GNOME / standard desktop environments
   - **KDE Plasma 6 / Qt 6 (`sbx-command-kde`)** with native Breeze styling, Plasma 6 system color scheme tracking (`Dark` / `Light` / `System`), `QPainter` EQ curve, and zero GTK runtime dependencies

> **Note on Sound Blaster AE-X**: Sound Blaster AE-X is intentionally excluded because no hardware unit is available for protocol reverse-engineering and testing.

### Supported Cards (Auto-Detected via PCI Subsystem, HDA Codec, USB VID:PID & ALSA)
| Card Model | Linux Driver & ID | Adaptive UI & Kernel Features |
| :--- | :--- | :--- |
| **Sound Blaster AE-7** | `ca0132` (`1102:0081`) | Full SBX DSP, 10-band EQ + Preamp, Xamp Headphone Gain, ESS SABRE DAC filters, 2 inputs (`Rear Mic`, `Line In`) |
| **Sound Blaster AE-9 / AE-9 PE** | `sb-ae9` (`1102:0071` / `0073`) | Hardware SBX DSP & 10-band EQ, `AE-9 Output` routing, Xamp Gain, ESS SABRE filters, `extract-ae9-overlay.sh` extractor; **analog capture is locked off by default** to match `verzic/sb-ae9` safety guard |
| **Sound BlasterX AE-5 / AE-5 Plus / Pure** | `ca0132` (`1102:0051` / `0191`) | Full SBX DSP, EQ + Preamp, Xamp Gain, SABRE filters, **3 inputs (`+ Front Mic`)**, **AE-5 RGB LED Strip (`AE-5 LED Strip`)** |
| **Sound Blaster Z / Z SE / ZxR** | `ca0132` (`1102:0010`/`0023`/`0027`/`0033`) | Full SBX DSP, EQ + Preamp, Direct Mode, **3 inputs (`+ Front Mic`)**; gracefully disables absent Xamp/SABRE controls |
| **Sound Blaster Audigy Fx V2** (`SB1870` / `SB1570`) | `snd-hda-codec-realtek` (`10ec:1220` sub `1102:0048`) | ALSA `Auto-Mute Mode`, `Channel Mode` (`2ch`/`4ch`/`6ch`/`8ch`), **7.1 mixer (`+ Side`)**, Rear/Front Mic Boost; hardware SBX/CrystalVoice/EQ disabled honestly (Windows-only APOs — use EasyEffects on Linux) |
| **Sound Blaster Audigy Fx Pro** (`SB1970`) | `snd-usb-audio` (`041e:32b7`, ALC4082) | USB Audio Class `PCM` / `Speaker` / **7.1 mixer (`+ Side`)** & capture volume; hardware SBX/CrystalVoice/EQ disabled honestly (Windows-only APOs) |

> Offline UI/profile simulation works for any supported model via `--demo-model ae7|ae9|ae5|sbz|fxv2|fxpro`.

### Sound Blaster AE-9 Notes (`verzic/sb-ae9`)
- **432-byte DSP Overlay (`ae9-dsp-output-overlay.bin`)**: Proprietary Creative firmware is never bundled in packages. Use the included local extractor with your own installer from Creative support:
  ```bash
  sbx-extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe
  # (or sbx-kde-extract-ae9 if only KDE package is installed)
  ```
- **Capture Safety Guard**: Opening the analog Capture stream on AE-9 without full ADC bring-up can cause hardware freezes (`Hazard 4` in `verzic/sb-ae9`). The Recording tab locks Capture controls on AE-9, and an optional WirePlumber fragment is installed to `/usr/share/sbx-command*/wireplumber/52-ae9-no-capture.conf`.
- **IOMMU Recommendation**: Add `iommu=pt` to kernel boot parameters on AMD-Vi / Intel VT-d boards if audio drops with `IO_PAGE_FAULT`.

### Key Features
- **Modern Adaptive UI**:
  - **Theme Switcher**: `System` (follows GNOME/GTK or Plasma 6 Breeze dark/light setting by default), `Dark`, and `Light` modes — including a theme-aware 10-band frequency response plot.
  - **Bilingual Interface**: Instant live switching between **English (`EN`)** and **Russian (`RU`)** persisted across restarts.
  - **Capability Masking & Banners**: Unsupported tabs/controls per hardware architecture are cleanly disabled with clear guidance banners instead of fake sliders.
  - **AE-5 / AE-5 Plus RGB Lighting**: Adaptive LED Strip card (`1..=100` LEDs, R/G/B sliders, color presets) wired to ALSA `ElemIface::Card` `"AE-5 LED Strip"` and `"AE-5 LED Strip Count"`.
- **SBX Acoustic Engine**: Master `OutFX` toggle, `Surround`, `Crystalizer`, `X-Bass`, `Smart Volume`, `Dialog+`, and custom JSON profiles (CA0132 cards).
- **10-Band Hardware Equalizer**: `31 Hz – 16 kHz` (`-24..+24 dB`), hardware EQ presets, `EQ Preamp`, and live interactive response curve (CA0132 cards).
- **Playback, 7.1 Mixer & Calibration**: `Speakers` / `Headphones`, Direct Mode, Xamp Headphone Gain, SABRE DAC filters, dynamic `Channel Mode` / Speaker Configuration, 7.1 `Front`/`Surround`/`Side`/`Center`/`LFE` mixer, and per-channel calibration.
- **Recording & CrystalVoice**: Dynamic ALSA `Input Source` / `Capture Source` enumeration, Mic Boost, capture volume/mute, and CrystalVoice DSP controls.
- **Kernel Driver Extension (`kernel/patches/0001-ca0132-ae7-sbc-controls.patch`)**:
  - Exposes `EQ Preamp Playback Volume`, `Direct Mode Playback Switch`, `FX: Noise Reduction Capture Volume`, `Bass Redirection Sub Gain Playback Volume`, and `Speaker Cal ...` on CA0132 cards.

### Quick Start (Packages in Releases or Local Build)
Download prebuilt packages for **Ubuntu 26.04**, **Debian 13 (`trixie`)**, **Fedora 45**, **openSUSE (Tumbleweed / Leap 16.0)**, and **Arch Linux** from [GitHub Releases](https://github.com/termitll/soundblaster-ae7-command/releases/latest) — choose either **`sbx-command` (GTK4)** or **`sbx-command-kde` (KDE Plasma 6 / Qt 6)**:

```bash
# --- KDE Plasma 6 (Qt 6, zero GTK dependencies) ---
# Ubuntu 26.04 LTS / Debian 13 Trixie (amd64)
sudo apt install ./sbx-command-kde_0.3.0-1+ubuntu26.04_amd64.deb
sudo apt install ./sbx-command-kde_0.3.0-1+debian13_amd64.deb

# Fedora 45 (x86_64)
sudo dnf install ./sbx-command-kde-0.3.0-1.fc45.x86_64.rpm

# openSUSE Tumbleweed / Leap 16.0 (x86_64)
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.3.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.3.0-1.opensuse_leap16.0.x86_64.rpm

# Arch Linux (x86_64)
sudo pacman -U ./sbx-command-kde-0.3.0-1-x86_64.pkg.tar.zst

# --- GTK4 Edition (sbx-command) ---
sudo apt install ./sbx-command_0.3.0-1+ubuntu26.04_amd64.deb       # Ubuntu 26.04
sudo apt install ./sbx-command_0.3.0-1+debian13_amd64.deb          # Debian 13
sudo dnf install ./sbx-command-0.3.0-1.fc45.x86_64.rpm             # Fedora 45
sudo zypper --no-gpg-checks install ./sbx-command-0.3.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-0.3.0-1.opensuse_leap16.0.x86_64.rpm
sudo pacman -U ./sbx-command-0.3.0-1-x86_64.pkg.tar.zst            # Arch Linux
```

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

# 5. Launch GUI (or simulate any supported card offline)
sbx-command-kde                    # KDE Plasma 6 (Qt 6)
sbx-command                        # GTK4
sbx-command-kde --demo-model ae9   # Simulate AE-9 / AE-9 PE
sbx-command-kde --demo-model fxv2  # Simulate Audigy Fx V2 (ALC1220 7.1)
sbx-command-kde --demo-model fxpro # Simulate Audigy Fx Pro (USB ALC4082)
```

### Build Packages or Compile from Source
```bash
# Build native packages locally (pass --kde for KDE Plasma 6 packages)
./packaging/build-deb.sh [--kde]                 # Debian / Ubuntu (.deb)
./packaging/build-rpm.sh [--kde]                 # Fedora / openSUSE (.rpm)
./packaging/build-arch.sh [--kde]                # Arch Linux (.pkg.tar.zst, non-root)
./packaging/build-distros-docker.sh [--kde]      # Build Debian, Fedora 45, openSUSE & Arch via Docker

# Or compile KDE Plasma 6 UI directly from source
cargo test --manifest-path app/Cargo.toml --no-default-features --features kde-ffi
cargo build --manifest-path app/Cargo.toml --no-default-features --features kde-ffi --release
cmake -S kde -B kde/build -DCMAKE_BUILD_TYPE=Release
cmake --build kde/build -j"$(nproc)"
./kde/build/sbx-command-kde --demo-model ae9
```

---

<a name="-русский"></a>
## 🇷🇺 Русский

### Описание
Звуковые карты Creative под Linux делятся на **три аппаратные архитектуры**:
- **Creative CA0132 DSP HDA** (`snd-hda-codec-ca0132`): **Sound Blaster AE-7**, **AE-5 / AE-5 Plus / Pure Edition**, **Z / Z SE / ZxR**, а также **Sound Blaster AE-9 / AE-9 PE** (драйвер [verzic/sb-ae9](https://github.com/verzic/sb-ae9)).
- **Realtek HDA Codec (`snd_hda_codec_realtek`)**: **Sound Blaster Audigy Fx V2 (`SB1870`, ALC1220)** и классическая **Audigy Fx (`SB1570`, ALC898)**.
- **USB Audio Class (`snd_usb_audio`)**: **Sound Blaster Audigy Fx Pro (`SB1970`, мост PCIe-to-USB + Realtek ALC4082 `041e:32b7`)**.

Проект решает две ключевые задачи на Ubuntu, Debian, Fedora, openSUSE и Arch Linux:
1. **Мгновенно решает проблему «нет звука»** (отключение проблемного автодетекта джека, переключение `Output Select` / `AE-9 Output` / `Auto-Mute Mode`, правило PipeWire/WirePlumber, громкость `Master >= 80%`, проверка `ctefx.bin` + `ae9-dsp-output-overlay.bin` и диагностика PCIe-мостов ASMedia/Tundra).
2. **Повторяет Sound Blaster Command с честной адаптацией возможностей под реальное железо** через два нативных интерфейса поверх общего Rust ALSA/DSP-ядра (`sbx_core`):
   - **GTK4 (`sbx-command`)** для GNOME и классических DE
   - **KDE Plasma 6 / Qt 6 (`sbx-command-kde`)** с нативным стилем Breeze, отслеживанием темы Plasma 6 (`Системная` / `Тёмная` / `Светлая`), графиком АЧХ на `QPainter` и без зависимостей от GTK

> **Примечание по Sound Blaster AE-X**: поддержка **AE-X намеренно не добавлялась**, так как у разработчика отсутствует физическая карта AE-X для проверки протокола и тестирования.

### Поддерживаемые карты (автодетект по PCI Subsystem, HDA Codec, USB VID:PID и ALSA)
| Модель | Драйвер и ID в Linux | Адаптивные возможности в UI и ядре |
| :--- | :--- | :--- |
| **Sound Blaster AE-7** | `ca0132` (`1102:0081`) | Полный SBX DSP, 10-полосный EQ + преамп, усиление наушников Xamp, фильтры ESS SABRE, 2 входа (`Микрофон`, `Line In`) |
| **Sound Blaster AE-9 / AE-9 PE** | `sb-ae9` (`1102:0071` / `0073`) | Аппаратный SBX DSP и 10-полосный EQ, маршрутизация `AE-9 Output`, усиление Xamp, фильтры SABRE, скрипт `extract-ae9-overlay.sh`; **аналоговая запись заблокирована по умолчанию** в целях безопасности (как в `verzic/sb-ae9`) |
| **Sound BlasterX AE-5 / AE-5 Plus / Pure** | `ca0132` (`1102:0051` / `0191`) | Полный SBX DSP, EQ + преамп, Xamp, фильтры SABRE, **3 входа (`+ Передний микрофон`)**, **RGB-лента (`AE-5 LED Strip`)** |
| **Sound Blaster Z / Z SE / ZxR** | `ca0132` (`1102:0010`/`0023`/`0027`/`0033`) | Полный SBX DSP, EQ + преамп, Direct Mode, **3 входа (`+ Передний микрофон`)**; отсутствующие Xamp/SABRE аккуратно отключаются |
| **Sound Blaster Audigy Fx V2** (`SB1870` / `SB1570`) | `snd-hda-codec-realtek` (`10ec:1220` sub `1102:0048`) | `Auto-Mute Mode`, `Channel Mode` (`2ch`/`4ch`/`6ch`/`8ch`), **микшер 7.1 (`+ Side`)**, Rear/Front Mic Boost; аппаратные SBX/CrystalVoice/EQ честно отключены с подсказкой об EasyEffects |
| **Sound Blaster Audigy Fx Pro** (`SB1970`) | `snd-usb-audio` (`041e:32b7`, ALC4082) | USB Audio Class `PCM` / `Speaker` / **микшер 7.1 (`+ Side`)** и громкость записи; аппаратные SBX/CrystalVoice/EQ честно отключены (программные Windows APO) |

> Для офлайн-тестирования любого профиля интерфейса используйте `--demo-model ae7|ae9|ae5|sbz|fxv2|fxpro`.

### Особенности Sound Blaster AE-9 (`verzic/sb-ae9`)
- **432-байтный DSP-оверлей (`ae9-dsp-output-overlay.bin`)**: проприетарная прошивка Creative не распространяется внутри пакетов. Извлеките её локально из вашего официального установщика Creative:
  ```bash
  sbx-extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe
  # (или sbx-kde-extract-ae9, если установлен только KDE-пакет)
  ```
- **Защита от зависания на записи**: в `verzic/sb-ae9` открытие потока Capture на AE-9 вызывает аппаратное зависание (`Hazard 4`). Вкладка записи блокируется на AE-9, а готовый конфиг PipeWire лежит в `/usr/share/sbx-command*/wireplumber/52-ae9-no-capture.conf`.
- **Рекомендация `iommu=pt`**: добавьте параметр ядра `iommu=pt` на платформах AMD-Vi / Intel VT-d для стабильной работы DMA.

### Основные возможности
- **Адаптивный интерфейс и темы**:
  - **Переключатель тем**: `Системная`, `Тёмная` и `Светлая` (включая живой график АЧХ эквалайзера).
  - **Языки `RU / EN`**: мгновенное переключение прямо в заголовке окна с сохранением настроек.
  - **Честное отключение недоступных функций**: для карт Realtek / USB / AE-9 неактивные аппаратные DSP-секции сопровождаются понятными баннерами-подсказками.
  - **RGB-подсветка AE-5 / AE-5 Plus**: управление лентой (`1..=100` светодиодов, R/G/B, пресеты) через `AE-5 LED Strip`.
- **SBX Acoustic Engine и 10-полосный EQ**: полный набор эффектов SBX, 6+ профилей и живой график АЧХ (для карт CA0132).
- **Воспроизведение, микшер 7.1 и запись**: переключатели маршрутизации, динамические списки `Channel Mode` и `Input Source` из ALSA, канал `Side` (7.1) для Audigy Fx V2 / Pro, а также расширенная диагностика ALSA и железа.

### Быстрая установка (готовые пакеты из Releases или сборка)
Скачайте готовые пакеты для **Ubuntu 26.04**, **Debian 13 (`trixie`)**, **Fedora 45**, **openSUSE (Tumbleweed / Leap 16.0)** и **Arch Linux** со страницы [GitHub Releases](https://github.com/termitll/soundblaster-ae7-command/releases/latest) — доступны **KDE Plasma 6 (`sbx-command-kde`)** и **GTK4 (`sbx-command`)**:

```bash
# --- KDE Plasma 6 (Qt 6, без GTK-зависимостей) ---
# Ubuntu 26.04 LTS / Debian 13 Trixie (amd64)
sudo apt install ./sbx-command-kde_0.3.0-1+ubuntu26.04_amd64.deb
sudo apt install ./sbx-command-kde_0.3.0-1+debian13_amd64.deb

# Fedora 45 (x86_64)
sudo dnf install ./sbx-command-kde-0.3.0-1.fc45.x86_64.rpm

# openSUSE Tumbleweed / Leap 16.0 (x86_64)
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.3.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.3.0-1.opensuse_leap16.0.x86_64.rpm

# Arch Linux (x86_64)
sudo pacman -U ./sbx-command-kde-0.3.0-1-x86_64.pkg.tar.zst

# --- GTK4-версия (sbx-command) ---
sudo apt install ./sbx-command_0.3.0-1+ubuntu26.04_amd64.deb       # Ubuntu 26.04
sudo apt install ./sbx-command_0.3.0-1+debian13_amd64.deb          # Debian 13
sudo dnf install ./sbx-command-0.3.0-1.fc45.x86_64.rpm             # Fedora 45
sudo zypper --no-gpg-checks install ./sbx-command-0.3.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-0.3.0-1.opensuse_leap16.0.x86_64.rpm
sudo pacman -U ./sbx-command-0.3.0-1-x86_64.pkg.tar.zst            # Arch Linux
```

После установки:
```bash
# 1. Диагностика карты, прошивки, мостов PCIe/USB и контролов ALSA
sbx-diagnose             # или: sbx-kde-diagnose

# 2. Быстрый запуск звука (наушники или динамики)
sbx-fix-sound headphone  # или: sbx-kde-fix-sound headphone

# 3. Только для AE-9: извлечь 432B DSP-оверлей из установщика Creative
sbx-extract-ae9 --exe ~/Downloads/AECMDMasterInstaller_3.4.92.00.exe

# 4. (Опционально CA0132) Установить патч ядра ca0132 через DKMS
sudo sbx-install-dkms    # или: sudo sbx-kde-install-dkms

# 5. Запуск GUI (или офлайн-симуляция конкретной карты)
sbx-command-kde                    # KDE Plasma 6 (Qt 6)
sbx-command                        # GTK4
sbx-command-kde --demo-model ae9   # Симулятор AE-9 / AE-9 PE
sbx-command-kde --demo-model fxv2  # Симулятор Audigy Fx V2 (ALC1220 7.1)
sbx-command-kde --demo-model fxpro # Симулятор Audigy Fx Pro (USB ALC4082)
```

### Сборка пакетов или из исходников
```bash
# Локальная сборка пакетов (флаг --kde собирает пакеты KDE Plasma 6)
./packaging/build-deb.sh [--kde]                 # Debian / Ubuntu (.deb)
./packaging/build-rpm.sh [--kde]                 # Fedora / openSUSE (.rpm)
./packaging/build-arch.sh [--kde]                # Arch Linux (.pkg.tar.zst, не от root)
./packaging/build-distros-docker.sh [--kde]      # Сборка пакетов Debian, Fedora 45, openSUSE и Arch в Docker

# Или сборка KDE-интерфейса вручную
cargo test --manifest-path app/Cargo.toml --no-default-features --features kde-ffi
cargo build --manifest-path app/Cargo.toml --no-default-features --features kde-ffi --release
cmake -S kde -B kde/build -DCMAKE_BUILD_TYPE=Release
cmake --build kde/build -j"$(nproc)"
./kde/build/sbx-command-kde --demo-model ae9
```

---

## Repository Structure / Структура репозитория
- `app/` — Rust (`sbx_core` library + C FFI + `gtk4` UI) source & unit tests
- `kde/` — KDE Plasma 6 / Qt 6 (`Widgets`) frontend (`sbx-command-kde`) linking `libsbx_core.a`
- `kernel/patches/` — `0001-ca0132-ae7-sbc-controls.patch` for `ca0132.c` / `patch_ca0132.c`
- `kernel/dkms/` — DKMS build & installer (`install-ae7-dkms.sh`)
- `scripts/` — `diagnose-ae7.sh`, `fix-sound-now.sh`, and `extract-ae9-overlay.sh`
- `configs/` — WirePlumber (`51-ae7.conf`, `52-ae9-no-capture.conf`) and optional `modprobe.d` rules
- `packaging/` — shared tree stager (`stage-tree.sh`), `.deb` (`build-deb.sh`), `.rpm` (`rpm/sbx-command*.spec`, `build-rpm.sh`), Arch (`arch/`, `arch-kde/`, `build-arch.sh`), Docker multi-distro builder (`build-distros-docker.sh`), desktop entries, and SVG icon

## License
GPL-2.0-or-later
