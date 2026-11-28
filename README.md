<div align="center">

# Sound Blaster AE-7 Control Center for Linux (`sbx-command`)

**Native Sound Blaster Command replacement & Linux `ca0132` kernel extension for Ubuntu / Linux**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![GTK4](https://img.shields.io/badge/UI-GTK4-4A86CF?logo=gnome)](https://gtk.org/)
[![ALSA](https://img.shields.io/badge/Audio-ALSA%20%2B%20CA0132-red)](https://www.alsa-project.org/)
[![License: GPL-2.0+](https://img.shields.io/badge/License-GPL--2.0--or--later-blue.svg)](#license)

[🇬🇧 English Documentation](#-english) • [🇷🇺 Русская документация](#-русский)

</div>

---

## Architecture / Архитектура

```mermaid
flowchart LR
    UI["GTK4 GUI (Dark / Light / System, EN / RU)"] --> Backend["Rust ALSA Backend (alsa::hctl::HCtl + Mixer)"]
    Backend -->|"Hardware Mode (hw:Creative)"| Kernel["snd-hda-codec-ca0132 (Stock or DKMS Patched)"]
    Backend -->|"Demo Mode (--demo)"| Sim["AE-7 Hardware Simulator"]
    Kernel --> DSP["Creative CA0132 Sound Core3D DSP + ESS SABRE DAC"]
    PipeWire["WirePlumber Rule (51-ae7.conf)"] -. "Prevents Output Select reset" .-> Kernel
```

---

<a name="-english"></a>
## 🇬🇧 English

### Overview
**Sound Blaster AE-7** is supported by the mainline Linux kernel via `snd_hda_intel` and `snd-hda-codec-ca0132` (`QUIRK_AE7`), so you don't need to rewrite a PCIe driver from scratch. This project solves two problems on Ubuntu/Linux:
1. **Fixes common "no sound" issues** immediately (jack auto-detect override, `Output Select` routing, PipeWire/WirePlumber mixer-path reset prevention, `Master >= 80%` scaling rule, `ctefx.bin` DSP firmware checks, and ASMedia/Tundra bridge diagnostics).
2. **Replicates Windows Sound Blaster Command** via a native **Rust (`alsa` crate + `GTK4`)** application paired with an optional **DKMS kernel patch** for `ca0132.c` / `patch_ca0132.c`.

### Key Features
- **Modern Adaptive UI**:
  - **Theme Switcher**: `System` (follows GNOME/GTK dark/light setting by default), `Dark`, and `Light` modes — including a theme-aware Cairo 10-band frequency response plot.
  - **Bilingual Interface**: Instant live switching between **English (`EN`)** and **Russian (`RU`)** persisted across restarts.
- **SBX Acoustic Engine**: Master `OutFX` toggle, `Surround`, `Crystalizer`, `X-Bass` (+ crossover 10–1000 Hz), `Smart Volume` (`Normal` / `Loud` / `Night`), `Dialog+`, and custom JSON profiles (`Music`, `Cinema`, `Gaming`, `FPS Footsteps`, `Night`, `Pure / Flat`, plus user profiles).
- **10-Band Hardware Equalizer**: `31 Hz – 16 kHz` (`-24..+24 dB`), hardware EQ presets, `EQ Preamp`, and live interactive response curve.
- **Playback & ESS SABRE DAC**: `Speakers` / `Headphones` switching, jack auto-detect toggle, **Direct Mode** DSP bypass, Headphone Amp Gain (`16–31 Ω`, `32–149 Ω`, `150–600 Ω`), DAC interpolation filters (`Slow Roll Off`, `Minimum Phase`, `Fast Roll Off`), surround layout (`2.0`–`5.1`), bass redirection, and per-channel calibration (`Gain` & `Delay`).
- **Recording & CrystalVoice**: `Microphone` / `Line In`, `Mic Boost (0–30 dB)`, `Noise Reduction`, `Mic Smart Volume`, `Voice Focus` (`20°–180°`), and `VoiceFX` (14 hardware morphing presets).
- **Kernel Driver Extension (`kernel/patches/0001-ca0132-ae7-sbc-controls.patch`)**:
  - Fixes 6 ALSA `kcontrol.put` return-value bugs (`0` instead of `1`) that blocked `SNDRV_CTL_EVENT_MASK_VALUE` notifications.
  - Exposes `EQ Preamp Playback Volume`, `Direct Mode Playback Switch`, `FX: Noise Reduction Capture Volume`, `Bass Redirection Sub Gain Playback Volume`, and per-channel `Speaker Cal ...` gain/delay controls.

### Quick Start (Ubuntu 26.04 `.deb` from Releases or Local Build)
Download the prebuilt `.deb` for **Ubuntu 26.04 (`amd64`)** from [GitHub Releases](https://github.com/termitll/soundblaster-ae7-command/releases/latest), or build it locally:
```bash
# Option A: Install downloaded Ubuntu 26.04 .deb
sudo apt install ./sbx-command_0.1.0-1+ubuntu26.04_amd64.deb

# Option B: Build and install locally
./packaging/build-deb.sh
sudo apt install ./dist/sbx-command_0.1.0-1+ubuntu26.04_amd64.deb

# 2. Diagnose hardware, firmware, PCIe bridge, and ALSA controls
sbx-diagnose

# 3. Get sound working immediately (headphone or speakers)
sbx-fix-sound headphone

# 4. (Optional) Install extended ca0132 controls via DKMS
sudo sbx-install-dkms

# 5. Launch Sound Blaster Command UI
sbx-command
```

### Build from Source
```bash
sudo apt install build-essential rustc cargo pkg-config libasound2-dev libgtk-4-dev alsa-utils pciutils
cd app
cargo test
cargo build --release
./target/release/sbx-command           # or --demo when no AE-7 is attached
```

---

<a name="-русский"></a>
## 🇷🇺 Русский

### Описание
Карта **Creative Sound Blaster AE-7** уже поддерживается штатным ядром Linux через связку `snd_hda_intel` + `snd-hda-codec-ca0132` (`QUIRK_AE7`). Вместо написания PCIe-драйвера с нуля этот проект:
1. **Быстро решает проблему «нет звука на Ubuntu»** (отключение проблемного автодетекта джека, выбор `Output Select`, правило PipeWire/WirePlumber от сброса настроек при логине, корректировка громкости `Master >= 80%`, проверка DSP-прошивки `ctefx.bin` и диагностика PCIe-мостов ASMedia `1b21:1080` / Tundra `10e3:8111`).
2. **Повторяет функционал Windows Sound Blaster Command** с помощью нативного приложения на **Rust (`alsa` crate + `GTK4`)** и опционального **DKMS-расширения модуля ядра** (`patch_ca0132.c` / `ca0132.c`).

### Основные возможности
- **Обновлённый адаптивный интерфейс**:
  - **Переключатель тем**: `Системная` (по умолчанию подстраивается под тему ОС), `Тёмная` и `Светлая` (включая график АЧХ эквалайзера на Cairo).
  - **Поддержка русского и английского языков**: мгновенное переключение `RU / EN` прямо в заголовке окна с сохранением в `~/.config/sbx-command/settings.json`.
- **SBX Acoustic Engine**: общий тумблер `Enable OutFX`, `Surround`, `Crystalizer`, `X-Bass` (с кроссовером 10–1000 Гц), `Smart Volume` (`Обычный` / `Громкий` / `Ночной`), `Dialog+` и профили (`Музыка`, `Кино`, `Игры`, `FPS (Шаги)`, `Ночной`, `Чистый / Ровный` + сохранение своих пресетов).
- **10-полосный аппаратный эквалайзер**: `31 Гц – 16 кГц` (`-24..+24 дБ`), пресеты, `Преамп` и живой график АЧХ.
- **Воспроизведение и ЦАП ESS SABRE**: переключение `Динамики / Наушники`, **Direct Mode** (обход DSP), усиление наушников (`16–31`, `32–149`, `150–600 Ом`), цифровые фильтры ЦАП, конфигурация `2.0–5.1`, `Bass Redirection`, поканальная калибровка громкости и задержек.
- **Запись и CrystalVoice**: `Микрофон / Line In`, `Mic Boost (0–30 дБ)`, шумоподавление `Noise Reduction`, `Mic Smart Volume`, `Voice Focus` (`20°–180°`) и `VoiceFX` (14 эффектов голоса).
- **Расширение ядра (`kernel/patches/0001-ca0132-ae7-sbc-controls.patch`)**:
  - Исправляет 6 багов возврата `0` вместо `1` в ALSA `.put`-обработчиках `ca0132`.
  - Добавляет контролы `EQ Preamp Playback Volume`, `Direct Mode Playback Switch`, `FX: Noise Reduction Capture Volume`, `Bass Redirection Sub Gain Playback Volume` и `Speaker Cal ...`.

### Быстрая установка на Ubuntu 26.04 через `.deb`
Скачайте готовый `.deb` для **Ubuntu 26.04 (`amd64`)** со страницы [GitHub Releases](https://github.com/termitll/soundblaster-ae7-command/releases/latest) или соберите локально:
```bash
# Вариант А: Установить скачанный .deb для Ubuntu 26.04
sudo apt install ./sbx-command_0.1.0-1+ubuntu26.04_amd64.deb

# Вариант Б: Собрать и установить локально
./packaging/build-deb.sh
sudo apt install ./dist/sbx-command_0.1.0-1+ubuntu26.04_amd64.deb

# 2. Проверить карту, прошивку, мост PCIe и контролы ALSA
sbx-diagnose

# 3. Включить звук прямо сейчас (наушники или динамики)
sbx-fix-sound headphone

# 4. (Опционально) Установить патч ядра ca0132 через DKMS
sudo sbx-install-dkms

# 5. Запустить GUI-приложение
sbx-command
```

### Сборка из исходников
```bash
sudo apt install build-essential rustc cargo pkg-config libasound2-dev libgtk-4-dev alsa-utils pciutils
cd app
cargo test
cargo build --release
./target/release/sbx-command           # или --demo для запуска без физической карты
```

---

## Repository Structure / Структура репозитория
- `app/` — Rust (`alsa` + `gtk4`) application source & unit tests
- `kernel/patches/` — `0001-ca0132-ae7-sbc-controls.patch` for `ca0132.c` / `patch_ca0132.c`
- `kernel/dkms/` — DKMS build & installer (`install-ae7-dkms.sh`)
- `scripts/` — `diagnose-ae7.sh` and `fix-sound-now.sh`
- `configs/` — WirePlumber (`51-ae7.conf`) and optional `modprobe.d` rules
- `packaging/` — `.deb` builder (`build-deb.sh`), desktop entry, and SVG icon

## License
GPL-2.0-or-later
