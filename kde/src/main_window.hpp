// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

/**
 * @file main_window.hpp
 * @brief Primary Qt 6 / KDE Plasma 6 control center window for Sound Blaster hardware.
 */

#pragma once

#include <QCheckBox>
#include <QComboBox>
#include <QFrame>
#include <QGridLayout>
#include <QJsonArray>
#include <QJsonObject>
#include <QJsonValue>
#include <QLabel>
#include <QLineEdit>
#include <QMainWindow>
#include <QPalette>
#include <QPlainTextEdit>
#include <QPointer>
#include <QPushButton>
#include <QSlider>
#include <QStackedWidget>
#include <QThread>
#include <QTimer>
#include <QVBoxLayout>
#include <array>
#include <functional>

#include "core_bridge.hpp"
#include "eq_curve_widget.hpp"

/**
 * Main KDE/Qt6 application window providing SBX Acoustic Engine, 10-band EQ,
 * Playback routing, Recording/CrystalVoice, Mixer/Diagnostics, and About/Logs views.
 */
class MainWindow : public QMainWindow {
    Q_OBJECT

public:
    /** Constructs the window, loads persistent settings, probes ALSA/demo card state, and themes the UI. */
    MainWindow(const QString& preferredCard,
               bool forceDemo,
               const QString& demoModel,
               const QString& forcedLang,
               QWidget* parent = nullptr);
    /** Ensures any in-flight background log collector worker thread finishes cleanly before destruction. */
    ~MainWindow() override;

private:
    /** Widget handles grouped for an SBX or CrystalVoice effect card row. */
    struct FxCardRefs {
        QFrame* card = nullptr;
        QLabel* title = nullptr;
        QLabel* desc = nullptr;
        QCheckBox* toggle = nullptr;
        QSlider* slider = nullptr;
        QLabel* value = nullptr;
        QVBoxLayout* bodyLayout = nullptr;
    };

    /** Widget handles grouped for a single analog channel mixer fader row. */
    struct MixerRowRefs {
        QWidget* rowWidget = nullptr;
        QLabel* label = nullptr;
        QSlider* slider = nullptr;
        QLabel* value = nullptr;
        QCheckBox* unmute = nullptr;
    };

    /** Assembles header, navigation sidebar, stacked tab pages, and Master footer. */
    void buildUi();
    /** Builds the top bar containing title, status badge, theme combo, and language combo. */
    QWidget* buildHeader();
    /** Builds the left sidebar navigation list and hardware/capability badges. */
    QWidget* buildSidebar();
    /** Builds the persistent output quick-switch, Direct Mode, Master slider, and Sync footer. */
    QWidget* buildFooter();
    /** Builds page 0: SBX Acoustic Engine master switch, profile chips, and effect sliders. */
    QWidget* buildSbxTab();
    /** Builds page 1: 10-band hardware graphic equalizer, presets, preamp, and curve plot. */
    QWidget* buildEqTab();
    /** Builds page 2: Output routing, DAC/HP gain, AE-5 LED strip, speaker config & calibration. */
    QWidget* buildPlaybackTab();
    /** Builds page 3: Input source, mic boost, capture gain, and CrystalVoice DSP controls. */
    QWidget* buildRecordingTab();
    /** Builds page 4: Analog mixer faders, health diagnostics, and raw ALSA kcontrol inspector. */
    QWidget* buildMixerTab();
    /** Builds page 5: Application version/repo metadata and async redacted log collector. */
    QWidget* buildAboutTab();

    /** Constructs a standardized toggle+slider effect card appended to `parent`. */
    FxCardRefs createFxCard(QVBoxLayout* parent,
                            int minVal,
                            int maxVal,
                            const QString& suffix,
                            const std::function<void(bool)>& onToggle,
                            const std::function<void(int)>& onSlide);
    /** Constructs a horizontal channel mixer row wired to `muteOp` and `volOp`. */
    MixerRowRefs createMixerRow(QVBoxLayout* parent,
                                const QString& muteOp,
                                const QString& volOp);
    /** Attaches a labeled `QComboBox` row inside `grid` wired to single-arg `opName`. */
    QLabel* addFormCombo(QGridLayout* grid,
                         int row,
                         QComboBox* combo,
                         const QString& opName);
    /** Attaches a labeled `QCheckBox` row inside `grid` wired to boolean `opName`. */
    QLabel* addFormToggle(QGridLayout* grid,
                          int row,
                          QCheckBox* check,
                          const QString& opName);

    /** Checks `out`, refreshes UI state via `syncUi()`, and updates the header status badge. */
    void finishDispatch(const OpOutcome& out);
    /** Dispatches a single-argument `ControlOp` unless `syncing_` is active. */
    void dispatchOp(const QString& opName, const QJsonValue& value);
    /** Dispatches a unit `ControlOp` (e.g. `"EqResetFlat"`) unless `syncing_` is active. */
    void dispatchUnitOp(const QString& opName);
    /** Dispatches an indexed tuple `ControlOp` (`[index, value]`) unless `syncing_` is active. */
    void dispatchPair(const QString& opName, int index, qint64 value);
    /** Updates the localized status label beside the About/Log Collector action buttons. */
    void updateLogStatusLabel();
    /** Spawns a `QThread` worker to collect diagnostics and kernel/ALSA logs off the GUI thread. */
    void startLogCollection();
    /** Creates a `0..255` RGB channel slider inside the AE-5 LED strip grid. */
    QSlider* makeLedRgbSlider(QGridLayout* grid, int row, const QString& channelLabel);
    /** Reads the RGB sliders, updates the hex readout, and dispatches `LedStripColor`. */
    void sendLedColor();
    /** Triggers hardware rescan (`CoreBridge::rescan`) and refreshes all tabs. */
    void rescanHardware();
    /** Resolves `langCode` (`System` or explicit locale), reloads `i18n_` JSON, and translates UI widgets. */
    void applyLang(const QString& langCode);
    /** Applies `"System"`, `"Dark"`, or `"Light"` QPalette + QSS stylesheet across the window. */
    void applyTheme(const QString& themePref);
    /** Probes Qt 6 `QStyleHints::colorScheme()`, `KDEGLOBALS`, `GTK_THEME`, or palette luminance. */
    bool detectSystemDark() const;
    /** Rebuilds the clickable grid of localized built-in + custom SBX preset buttons. */
    void refreshProfiles();
    /** Rebuilds the System Diagnostics badges and Raw ALSA Controls list from `stateObj`. */
    void refreshDiagnosticsAndRaw(const QJsonObject& stateObj);
    /** Fetches fresh state from `CoreBridge` and synchronizes every tab widget under `syncing_`. */
    void syncUi();
    /** Pushes the current slider gains, preamp, active flag, and theme into `EqCurveWidget`. */
    void redrawEqCurve();

    /** Looks up a localized scalar string in `i18n_` by key. */
    QString tStr(const char* key) const;
    /** Looks up a localized string array in `i18n_` by key. */
    QStringList tList(const char* key) const;
    /** Replaces items in `box` only when labels changed and selects `selectedIdx` with blocked signals. */
    static void setComboItems(QComboBox* box, const QStringList& items, int selectedIdx);

    CoreBridge core_;
    QString themePref_ = QStringLiteral("System");
    QString langPref_ = QStringLiteral("System");
    QString langCode_ = QStringLiteral("En");
    bool isDark_ = true;
    bool syncing_ = false;
    QPalette systemPalette_;

    QJsonObject i18n_;
    QJsonObject lastPayload_;

    // Header
    QLabel* hdrTitle_ = nullptr;
    QLabel* hdrSubtitle_ = nullptr;
    QLabel* statusBadge_ = nullptr;
    QLabel* themeLbl_ = nullptr;
    QComboBox* themeCombo_ = nullptr;
    QLabel* langLbl_ = nullptr;
    QComboBox* langCombo_ = nullptr;
    QStringList langCodes_;

    // Sidebar
    QLabel* brandTitle_ = nullptr;
    QLabel* modeBadge_ = nullptr;
    QLabel* capBadge_ = nullptr;
    QLabel* sidebarHwLbl_ = nullptr;
    std::array<QPushButton*, 6> navButtons_{};
    QStackedWidget* stack_ = nullptr;

    // Footer
    QPushButton* spkQuickBtn_ = nullptr;
    QPushButton* hpQuickBtn_ = nullptr;
    QLabel* footerDirectLbl_ = nullptr;
    QCheckBox* footerDirectSw_ = nullptr;
    QLabel* footerMasterLbl_ = nullptr;
    QCheckBox* footerMasterSw_ = nullptr;
    QSlider* footerMasterSlider_ = nullptr;
    QLabel* footerMasterVal_ = nullptr;
    QPushButton* syncBtn_ = nullptr;

    // SBX Tab
    QLabel* sbxTitle_ = nullptr;
    QLabel* sbxDesc_ = nullptr;
    QCheckBox* sbxMasterSw_ = nullptr;
    QLabel* sbxBanner_ = nullptr;
    QFrame* sbxProfCard_ = nullptr;
    QLabel* profHdr_ = nullptr;
    QGridLayout* profGrid_ = nullptr;
    QWidget* profGridHost_ = nullptr;
    QLineEdit* profNameEdit_ = nullptr;
    QPushButton* profSaveBtn_ = nullptr;
    FxCardRefs sbxSurround_{};
    FxCardRefs sbxCrystalizer_{};
    FxCardRefs sbxXBass_{};
    QLabel* xoverLbl_ = nullptr;
    QSlider* xoverSlider_ = nullptr;
    QLabel* xoverVal_ = nullptr;
    FxCardRefs sbxSmartVol_{};
    QLabel* smartModeLbl_ = nullptr;
    QComboBox* smartModeCombo_ = nullptr;
    FxCardRefs sbxDialog_{};

    // EQ Tab
    QLabel* eqTitle_ = nullptr;
    QLabel* eqDesc_ = nullptr;
    QLabel* eqBanner_ = nullptr;
    QLabel* eqBandsBanner_ = nullptr;
    QComboBox* eqPresetCombo_ = nullptr;
    QPushButton* eqResetBtn_ = nullptr;
    QCheckBox* eqMasterSw_ = nullptr;
    EqCurveWidget* eqCurve_ = nullptr;
    QLabel* eqPreampHint_ = nullptr;
    QLabel* eqPreampVal_ = nullptr;
    QSlider* eqPreampSlider_ = nullptr;
    QLabel* eqPreampLbl_ = nullptr;
    QTimer* eqPreampTimer_ = nullptr;
    std::array<QLabel*, 10> eqBandVals_{};
    std::array<QSlider*, 10> eqBandSliders_{};
    std::array<QLabel*, 10> eqBandLabels_{};
    std::array<QTimer*, 10> eqBandTimers_{};

    // Playback Tab
    QLabel* pbHdr_ = nullptr;
    QLabel* pbLblOutput_ = nullptr;
    QLabel* pbLblAutoDetect_ = nullptr;
    QLabel* pbLblDirect_ = nullptr;
    QLabel* pbLblHpGain_ = nullptr;
    QLabel* pbLblFilter_ = nullptr;
    QComboBox* pbOutputCombo_ = nullptr;
    QCheckBox* pbAutoDetectSw_ = nullptr;
    QCheckBox* pbDirectSw_ = nullptr;
    QComboBox* pbHpGainCombo_ = nullptr;
    QComboBox* pbFilterCombo_ = nullptr;
    QLabel* pbDacHint_ = nullptr;
    QPushButton* pbTestBtn_ = nullptr;
    QLabel* pbTestStatus_ = nullptr;

    QFrame* pbLedCard_ = nullptr;
    QLabel* pbLedHdr_ = nullptr;
    QLabel* pbLedHint_ = nullptr;
    QLabel* pbLedCountLbl_ = nullptr;
    QSlider* pbLedCountSlider_ = nullptr;
    QLabel* pbLedCountVal_ = nullptr;
    QLabel* pbLedColorLbl_ = nullptr;
    QLabel* pbLedHexVal_ = nullptr;
    std::array<QPushButton*, 6> pbLedPresetBtns_{};
    QSlider* pbLedRSlider_ = nullptr;
    QSlider* pbLedGSlider_ = nullptr;
    QSlider* pbLedBSlider_ = nullptr;

    QLabel* pbSpkHdr_ = nullptr;
    QLabel* pbLblSpkCfg_ = nullptr;
    QLabel* pbLblFullFront_ = nullptr;
    QLabel* pbLblFullRear_ = nullptr;
    QLabel* pbLblBassRedir_ = nullptr;
    QComboBox* pbSpkCfgCombo_ = nullptr;
    QCheckBox* pbFullFrontSw_ = nullptr;
    QCheckBox* pbFullRearSw_ = nullptr;
    QCheckBox* pbBassRedirSw_ = nullptr;
    QLabel* pbBassXoverLbl_ = nullptr;
    QSlider* pbBassXoverSlider_ = nullptr;
    QLabel* pbBassXoverVal_ = nullptr;
    QLabel* pbSubGainLbl_ = nullptr;
    QSlider* pbSubGainSlider_ = nullptr;
    QLabel* pbSubGainVal_ = nullptr;

    QLabel* pbCalHdr_ = nullptr;
    QLabel* pbCalHint_ = nullptr;
    QLabel* pbCalColCh_ = nullptr;
    QLabel* pbCalColGain_ = nullptr;
    QLabel* pbCalColDelay_ = nullptr;
    std::array<QLabel*, 6> pbCalChLabels_{};
    std::array<QSlider*, 6> pbCalGainSliders_{};
    std::array<QLabel*, 6> pbCalGainVals_{};
    std::array<QSlider*, 6> pbCalDelaySliders_{};
    std::array<QLabel*, 6> pbCalDelayVals_{};

    // Recording Tab
    QLabel* recTitle_ = nullptr;
    QLabel* recDesc_ = nullptr;
    QCheckBox* recMasterSw_ = nullptr;
    QLabel* recBanner_ = nullptr;
    QLabel* recLblSrc_ = nullptr;
    QLabel* recLblBoost_ = nullptr;
    QLabel* recLblCapEn_ = nullptr;
    QComboBox* recSrcCombo_ = nullptr;
    QComboBox* recBoostCombo_ = nullptr;
    QCheckBox* recCapSw_ = nullptr;
    QLabel* recCapVolLbl_ = nullptr;
    QSlider* recCapVolSlider_ = nullptr;
    QLabel* recCapVolVal_ = nullptr;
    FxCardRefs recNr_{};
    FxCardRefs recSvm_{};
    FxCardRefs recVf_{};
    QLabel* recAecLbl_ = nullptr;
    QLabel* recAecHint_ = nullptr;
    QCheckBox* recAecSw_ = nullptr;
    QLabel* recVoiceFxLbl_ = nullptr;
    QComboBox* recVoiceFxCombo_ = nullptr;

    // Mixer & Diagnostics Tab
    QLabel* mixHdr_ = nullptr;
    MixerRowRefs mixFront_{};
    MixerRowRefs mixSurround_{};
    MixerRowRefs mixSide_{};
    MixerRowRefs mixCenter_{};
    MixerRowRefs mixLfe_{};
    MixerRowRefs mixWuh_{};
    QLabel* diagHdr_ = nullptr;
    QPushButton* diagRescanBtn_ = nullptr;
    QVBoxLayout* diagListLayout_ = nullptr;
    QWidget* diagListHost_ = nullptr;
    QLabel* rawHdr_ = nullptr;
    QPushButton* rawReloadBtn_ = nullptr;
    QVBoxLayout* rawListLayout_ = nullptr;
    QWidget* rawListHost_ = nullptr;

    // About & Log Collector Tab
    QLabel* aboutTitle_ = nullptr;
    QLabel* aboutDesc_ = nullptr;
    QLabel* aboutVerKey_ = nullptr;
    QLabel* aboutVerVal_ = nullptr;
    QLabel* aboutFeKey_ = nullptr;
    QLabel* aboutFeVal_ = nullptr;
    QLabel* aboutLicKey_ = nullptr;
    QLabel* aboutLicVal_ = nullptr;
    QLabel* aboutRepoKey_ = nullptr;
    QLabel* aboutRepoLink_ = nullptr;
    QLabel* logsTitle_ = nullptr;
    QLabel* logsDesc_ = nullptr;
    QPushButton* logsCollectBtn_ = nullptr;
    QPushButton* logsSaveBtn_ = nullptr;
    QPushButton* logsCopyBtn_ = nullptr;
    QLabel* logsStatusLbl_ = nullptr;
    QPlainTextEdit* logsView_ = nullptr;
    QString logsReport_;
    QString logsSuggestedName_;
    QString logStatusKind_ = QStringLiteral("empty");
    QString logStatusErr_;
    QPointer<QThread> logThread_;
};
