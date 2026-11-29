<div align="center">

# Sound Blaster Command Control Center for Linux (`sbx-command` / `sbx-command-kde`)

**Native Sound Blaster Command replacement & Linux `ca0132` kernel extension for Sound Blaster AE-7, AE-5 / AE-5 Plus / Pure Edition, and Sound Blaster Z / Z SE (Ubuntu, Debian, Fedora, openSUSE, Arch)**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![GTK4](https://img.shields.io/badge/UI-GTK4-4A86CF?logo=gnome)](https://gtk.org/)
[![KDE Plasma 6](https://img.shields.io/badge/KDE_Plasma_6-Qt_6-1D99F3?logo=kde)](https://kde.org/)
[![ALSA](https://img.shields.io/badge/Audio-ALSA%20%2B%20CA0132-red)](https://www.alsa-project.org/)
[![License: GPL-2.0+](https://img.shields.io/badge/License-GPL--2.0--or--later-blue.svg)](#license)

[🇬🇧 English Documentation](#-english) • [🇷🇺 Русская документация](#-русский)

</div>

---

## Architecture / Архитектура

```mermaid
flowchart LR
    GTK["GTK4 UI (sbx-command)"] --> Backend["Rust Core & ALSA Backend (sbx_core)"]
    KDE["KDE Plasma 6 / Qt 6 UI (sbx-command-kde)"] -->|"C FFI (libsbx_core.a)"| Backend
    Backend -->|"Hardware Mode (hw:Creative)"| Kernel["snd-hda-codec-ca0132 (Stock or DKMS Patched)"]
    Backend -->|"Demo Mode (--demo-model ae7|ae5|sbz)"| Sim["CA0132 Hardware Simulator (AE-7 / AE-5 Plus / Z SE)"]
    Kernel --> DSP["Creative CA0132 Sound Core3D DSP + DAC + AE-5 RGB LED"]
    PipeWire["WirePlumber Rule (51-ae7.conf / 52-ae7-kde.conf)"] -. "Prevents Output Select reset" .-> Kernel
```

---

<a name="-english"></a>
## 🇬🇧 English

### Overview
**Creative CA0132 PCIe desktop cards** (**Sound Blaster AE-7**, **Sound BlasterX AE-5 / AE-5 Plus / Pure Edition**, **Sound Blaster Z / Z SE / ZxR**) are supported by the mainline Linux kernel via `snd_hda_intel` and `snd-hda-codec-ca0132`, so you don't need to rewrite a PCIe driver from scratch. This project solves two problems on Ubuntu/Linux:
1. **Fixes common "no sound" issues** immediately (jack auto-detect override, `Output Select` routing, PipeWire/WirePlumber mixer-path reset prevention, `Master >= 80%` scaling rule, `ctefx.bin` / `ctefx-desktop.bin` DSP firmware checks, and ASMedia/Tundra bridge diagnostics).
2. **Replicates Windows Sound Blaster Command** with model-aware capability adaptation across two native frontends sharing one Rust ALSA/DSP core (`sbx_core`):
   - **GTK4 (`sbx-command`)** for GNOME / standard desktop environments
   - **KDE Plasma 6 / Qt 6 (`sbx-command-kde`)** with native Breeze styling, Plasma 6 system color scheme tracking (`Dark` / `Light` / `System`), `QPainter` EQ curve, and zero GTK runtime dependencies
   Paired with an optional **DKMS kernel patch** for `ca0132.c` / `patch_ca0132.c`.

### Supported Cards (Auto-Detected via PCI Subsystem + ALSA)
| Card Model | PCI Subsystem | Adaptive UI & Kernel Features |
| :--- | :--- | :--- |
| **Sound Blaster AE-7** | `1102:0081` | Full SBX DSP, 10-band EQ + Preamp, Xamp Headphone Gain, ESS SABRE DAC filters, 2 inputs (`Rear Mic`, `Line In`) |
| **Sound BlasterX AE-5 / AE-5 Plus / Pure Edition** | `1102:0051` / `1102:0191` | Full SBX DSP, 10-band EQ + Preamp, Xamp Headphone Gain, SABRE filters, **3 inputs (`+ Front Mic`)**, **AE-5 RGB LED Strip (`AE-5 LED Strip` ALSA control)** |
| **Sound Blaster Z / Z SE / ZxR** | `1102:0010` / `0023` / `0027` / `0033` | Full SBX DSP, 10-band EQ + Preamp, Direct Mode, **3 inputs (`+ Front Mic`)**; gracefully disables absent Xamp/SABRE DAC controls |

> Offline UI/profile simulation works for any supported model via `--demo-model ae7`, `--demo-model ae5`, or `--demo-model sbz`.

### Key Features
- **Modern Adaptive UI**:
  - **Theme Switcher**: `System` (follows GNOME/GTK or Plasma 6 Breeze dark/light setting by default), `Dark`, and `Light` modes — including a theme-aware 10-band frequency response plot.
  - **Bilingual Interface**: Instant live switching between **English (`EN`)** and **Russian (`RU`)** persisted across restarts.
  - **AE-5 / AE-5 Plus RGB Lighting**: Adaptive LED Strip card (`1..=100` LEDs, R/G/B sliders, color presets) wired to ALSA `ElemIface::Card` `"AE-5 LED Strip"` and `"AE-5 LED Strip Count"`.
- **SBX Acoustic Engine**: Master `OutFX` toggle, `Surround`, `Crystalizer`, `X-Bass` (+ crossover 10–1000 Hz), `Smart Volume` (`Normal` / `Loud` / `Night`), `Dialog+`, and custom JSON profiles (`Music`, `Cinema`, `Gaming`, `FPS Footsteps`, `Night`, `Pure / Flat`, plus user profiles).
- **10-Band Hardware Equalizer**: `31 Hz – 16 kHz` (`-24..+24 dB`), hardware EQ presets, `EQ Preamp`, and live interactive response curve.
- **Playback & DAC**: `Speakers` / `Headphones` switching, jack auto-detect toggle, **Direct Mode** DSP bypass, Headphone Amp Gain (`16–31 Ω`, `32–149 Ω`, `150–600 Ω`, AE-5/AE-7), DAC interpolation filters (`Slow Roll Off`, `Minimum Phase`, `Fast Roll Off`, AE-5/AE-7), surround layout (`2.0`–`5.1`), bass redirection, and per-channel calibration (`Gain` & `Delay`).
- **Recording & CrystalVoice**: `Rear Microphone` / `Line In` (+ `Front Microphone` on AE-5/Z SE), `Mic Boost (0–30 dB)`, `Noise Reduction`, `Mic Smart Volume`, `Voice Focus` (`20°–180°`), and `VoiceFX` (14 hardware morphing presets).
- **Kernel Driver Extension (`kernel/patches/0001-ca0132-ae7-sbc-controls.patch`)**:
  - Fixes 6 ALSA `kcontrol.put` return-value bugs (`0` instead of `1`) that blocked `SNDRV_CTL_EVENT_MASK_VALUE` notifications.
  - Exposes `EQ Preamp Playback Volume`, `Direct Mode Playback Switch`, `FX: Noise Reduction Capture Volume`, `Bass Redirection Sub Gain Playback Volume`, and per-channel `Speaker Cal ...` gain/delay controls across AE-7, AE-5 Plus, and Sound Blaster Z / Z SE.

### Quick Start (Packages in Releases or Local Build)
Download prebuilt packages for **Ubuntu 26.04**, **Debian 13 (`trixie`)**, **Fedora 45**, **openSUSE (Tumbleweed / Leap 16.0)**, and **Arch Linux** from [GitHub Releases](https://github.com/termitll/soundblaster-ae7-command/releases/latest) — choose either **`sbx-command` (GTK4)** or **`sbx-command-kde` (KDE Plasma 6 / Qt 6)**:

```bash
# --- KDE Plasma 6 (Qt 6, zero GTK dependencies) ---
# Ubuntu 26.04 LTS / Debian 13 Trixie (amd64)
sudo apt install ./sbx-command-kde_0.2.0-1+ubuntu26.04_amd64.deb
sudo apt install ./sbx-command-kde_0.2.0-1+debian13_amd64.deb

# Fedora 45 (x86_64)
sudo dnf install ./sbx-command-kde-0.2.0-1.fc45.x86_64.rpm

# openSUSE Tumbleweed / Leap 16.0 (x86_64)
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.2.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.2.0-1.opensuse_leap16.0.x86_64.rpm

# Arch Linux (x86_64)
sudo pacman -U ./sbx-command-kde-0.2.0-1-x86_64.pkg.tar.zst

# --- GTK4 Edition (sbx-command) ---
sudo apt install ./sbx-command_0.2.0-1+ubuntu26.04_amd64.deb       # Ubuntu 26.04
sudo apt install ./sbx-command_0.2.0-1+debian13_amd64.deb          # Debian 13
sudo dnf install ./sbx-command-0.2.0-1.fc45.x86_64.rpm             # Fedora 45
sudo zypper --no-gpg-checks install ./sbx-command-0.2.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-0.2.0-1.opensuse_leap16.0.x86_64.rpm
sudo pacman -U ./sbx-command-0.2.0-1-x86_64.pkg.tar.zst            # Arch Linux
```

After installation:
```bash
# 1. Diagnose hardware, firmware, PCIe bridge, and ALSA controls
sbx-diagnose            # or: sbx-kde-diagnose (if only KDE package installed)

# 2. Get sound working immediately (headphone or speakers)
sbx-fix-sound headphone # or: sbx-kde-fix-sound headphone

# 3. (Optional) Install extended ca0132 controls via DKMS
sudo sbx-install-dkms   # or: sudo sbx-kde-install-dkms

# 4. Launch UI (or preview specific cards offline with --demo-model)
sbx-command-kde         # KDE Plasma 6 (Qt 6)
sbx-command             # GTK4
sbx-command-kde --demo-model ae5   # Simulate AE-5 Plus + RGB LED Strip
sbx-command-kde --demo-model sbz   # Simulate Sound Blaster Z / Z SE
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
./kde/build/sbx-command-kde --demo
```

---

<a name="-русский"></a>
## 🇷🇺 Русский

### Описание
Десктопные PCIe-карты семейства **Creative CA0132** (**Sound Blaster AE-7**, **Sound BlasterX AE-5 / AE-5 Plus / Pure Edition**, **Sound Blaster Z / Z SE / ZxR**) уже поддерживаются штатным ядром Linux через `snd_hda_intel` + `snd-hda-codec-ca0132`. Вместо написания PCIe-драйвера с нуля этот проект:
1. **Быстро решает проблему «нет звука на Ubuntu/Linux»** (отключение проблемного автодетекта джека, выбор `Output Select`, правило PipeWire/WirePlumber от сброса настроек при логине, корректировка громкости `Master >= 80%`, проверка DSP-прошивки `ctefx.bin` / `ctefx-desktop.bin` и диагностика PCIe-мостов ASMedia `1b21:1080` / Tundra `10e3:8111`).
2. **Повторяет функционал Windows Sound Blaster Command** с автоматическим определением модели карты и двумя нативными интерфейсами поверх общего Rust ALSA/DSP-ядра (`sbx_core`):
   - **GTK4 (`sbx-command`)** для GNOME и классических DE
   - **KDE Plasma 6 / Qt 6 (`sbx-command-kde`)** с нативным стилем Breeze, отслеживанием системной темы Plasma 6 (`Системная` / `Тёмная` / `Светлая`), графиком АЧХ на `QPainter` и без зависимостей от GTK
   Оба варианта работают в паре с опциональным **DKMS-расширением модуля ядра** (`patch_ca0132.c` / `ca0132.c`).

### Поддерживаемые карты (автодетект PCI Subsystem + ALSA)
| Модель | PCI Subsystem | Адаптивные возможности в UI и ядре |
| :--- | :--- | :--- |
| **Sound Blaster AE-7** | `1102:0081` | Полный SBX DSP, 10-полосный EQ + преамп, усиление наушников Xamp, фильтры ESS SABRE, 2 входа (`Микрофон (тыл)`, `Line In`) |
| **Sound BlasterX AE-5 / AE-5 Plus / Pure Edition** | `1102:0051` / `1102:0191` | Полный SBX DSP, EQ + преамп, Xamp, фильтры SABRE, **3 входа (`+ Передний микрофон`)**, **RGB-лента (`AE-5 LED Strip`)** |
| **Sound Blaster Z / Z SE / ZxR** | `1102:0010` / `0023` / `0027` / `0033` | Полный SBX DSP, EQ + преамп, Direct Mode, **3 входа (`+ Передний микрофон`)**; отсутствующие Xamp/SABRE аккуратно отключаются |

> Для офлайн-тестирования интерфейсов разных карт используйте `--demo-model ae7`, `--demo-model ae5` или `--demo-model sbz`.

### Основные возможности
- **Обновлённый адаптивный интерфейс**:
  - **Переключатель тем**: `Системная` (по умолчанию подстраивается под тему ОС), `Тёмная` и `Светлая` (включая живой график АЧХ эквалайзера).
  - **Поддержка русского и английского языков**: мгновенное переключение `RU / EN` прямо в заголовке окна с сохранением в `~/.config/sbx-command/settings.json`.
  - **RGB-подсветка AE-5 / AE-5 Plus**: блок управления лентой (`1..=100` светодиодов, R/G/B, пресеты) через ALSA-контролы `AE-5 LED Strip` и `AE-5 LED Strip Count`.
- **SBX Acoustic Engine**: общий тумблер `Enable OutFX`, `Surround`, `Crystalizer`, `X-Bass` (с кроссовером 10–1000 Гц), `Smart Volume` (`Обычный` / `Громкий` / `Ночной`), `Dialog+` и профили (`Музыка`, `Кино`, `Игры`, `FPS (Шаги)`, `Ночной`, `Чистый / Ровный` + сохранение своих пресетов).
- **10-полосный аппаратный эквалайзер**: `31 Гц – 16 кГц` (`-24..+24 дБ`), пресеты, `Преамп` и живой график АЧХ.
- **Воспроизведение и ЦАП**: переключение `Динамики / Наушники`, **Direct Mode** (обход DSP), усиление наушников (`16–31`, `32–149`, `150–600 Ом`, AE-5/AE-7), цифровые фильтры ЦАП (AE-5/AE-7), конфигурация `2.0–5.1`, `Bass Redirection`, поканальная калибровка громкости и задержек.
- **Запись и CrystalVoice**: `Микрофон (тыл)` / `Line In` (+ `Передний микрофон` на AE-5/Z SE), `Mic Boost (0–30 дБ)`, шумоподавление `Noise Reduction`, `Mic Smart Volume`, `Voice Focus` (`20°–180°`) и `VoiceFX` (14 эффектов голоса).
- **Расширение ядра (`kernel/patches/0001-ca0132-ae7-sbc-controls.patch`)**:
  - Исправляет 6 багов возврата `0` вместо `1` в ALSA `.put`-обработчиках `ca0132`.
  - Добавляет контролы `EQ Preamp Playback Volume`, `Direct Mode Playback Switch`, `FX: Noise Reduction Capture Volume`, `Bass Redirection Sub Gain Playback Volume` и `Speaker Cal ...` для AE-7, AE-5 Plus и Z / Z SE.

### Быстрая установка (готовые пакеты из Releases или локальная сборка)
Скачайте готовые пакеты для **Ubuntu 26.04**, **Debian 13 (`trixie`)**, **Fedora 45**, **openSUSE (Tumbleweed / Leap 16.0)** и **Arch Linux** со страницы [GitHub Releases](https://github.com/termitll/soundblaster-ae7-command/releases/latest) — доступны сборки **KDE Plasma 6 (`sbx-command-kde`)** и **GTK4 (`sbx-command`)**:

```bash
# --- KDE Plasma 6 (Qt 6, без GTK-зависимостей) ---
# Ubuntu 26.04 LTS / Debian 13 Trixie (amd64)
sudo apt install ./sbx-command-kde_0.2.0-1+ubuntu26.04_amd64.deb
sudo apt install ./sbx-command-kde_0.2.0-1+debian13_amd64.deb

# Fedora 45 (x86_64)
sudo dnf install ./sbx-command-kde-0.2.0-1.fc45.x86_64.rpm

# openSUSE Tumbleweed / Leap 16.0 (x86_64)
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.2.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-kde-0.2.0-1.opensuse_leap16.0.x86_64.rpm

# Arch Linux (x86_64)
sudo pacman -U ./sbx-command-kde-0.2.0-1-x86_64.pkg.tar.zst

# --- GTK4-версия (sbx-command) ---
sudo apt install ./sbx-command_0.2.0-1+ubuntu26.04_amd64.deb       # Ubuntu 26.04
sudo apt install ./sbx-command_0.2.0-1+debian13_amd64.deb          # Debian 13
sudo dnf install ./sbx-command-0.2.0-1.fc45.x86_64.rpm             # Fedora 45
sudo zypper --no-gpg-checks install ./sbx-command-0.2.0-1.opensuse_tumbleweed.x86_64.rpm
sudo zypper --no-gpg-checks install ./sbx-command-0.2.0-1.opensuse_leap16.0.x86_64.rpm
sudo pacman -U ./sbx-command-0.2.0-1-x86_64.pkg.tar.zst            # Arch Linux
```

После установки:
```bash
# 1. Проверить карту, прошивку, мост PCIe и контролы ALSA
sbx-diagnose            # или: sbx-kde-diagnose

# 2. Включить звук прямо сейчас (наушники или динамики)
sbx-fix-sound headphone # или: sbx-kde-fix-sound headphone

# 3. (Опционально) Установить патч ядра ca0132 через DKMS
sudo sbx-install-dkms   # или: sudo sbx-kde-install-dkms

# 4. Запустить GUI-приложение (или симуляцию карты с --demo-model)
sbx-command-kde                  # KDE Plasma 6 (Qt 6)
sbx-command                      # GTK4
sbx-command-kde --demo-model ae5 # Симулятор AE-5 Plus + RGB LED Strip
sbx-command-kde --demo-model sbz # Симулятор Sound Blaster Z / Z SE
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
./kde/build/sbx-command-kde --demo
```

---

## Repository Structure / Структура репозитория
- `app/` — Rust (`sbx_core` library + C FFI + `gtk4` UI) source & unit tests
- `kde/` — KDE Plasma 6 / Qt 6 (`Widgets`) frontend (`sbx-command-kde`) linking `libsbx_core.a`
- `kernel/patches/` — `0001-ca0132-ae7-sbc-controls.patch` for `ca0132.c` / `patch_ca0132.c`
- `kernel/dkms/` — DKMS build & installer (`install-ae7-dkms.sh`)
- `scripts/` — `diagnose-ae7.sh` and `fix-sound-now.sh`
- `configs/` — WirePlumber (`51-ae7.conf`) and optional `modprobe.d` rules
- `packaging/` — shared tree stager (`stage-tree.sh`), `.deb` (`build-deb.sh`), `.rpm` (`rpm/sbx-command*.spec`, `build-rpm.sh`), Arch (`arch/`, `arch-kde/`, `build-arch.sh`), Docker multi-distro builder (`build-distros-docker.sh`), desktop entries, and SVG icon

## License
GPL-2.0-or-later
