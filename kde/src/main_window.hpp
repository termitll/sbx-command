#pragma once

#include <QCheckBox>
#include <QComboBox>
#include <QFrame>
#include <QGridLayout>
#include <QJsonArray>
#include <QJsonObject>
#include <QLabel>
#include <QLineEdit>
#include <QMainWindow>
#include <QPalette>
#include <QPushButton>
#include <QSlider>
#include <QStackedWidget>
#include <QVBoxLayout>
#include <array>
#include <functional>

#include "core_bridge.hpp"
#include "eq_curve_widget.hpp"

class MainWindow : public QMainWindow {
    Q_OBJECT

public:
    MainWindow(const QString& preferredCard,
               bool forceDemo,
               const QString& demoModel,
               const QString& forcedLang,
               QWidget* parent = nullptr);

private:
    struct FxCardRefs {
        QFrame* card = nullptr;
        QLabel* title = nullptr;
        QLabel* desc = nullptr;
        QCheckBox* toggle = nullptr;
        QSlider* slider = nullptr;
        QLabel* value = nullptr;
        QVBoxLayout* bodyLayout = nullptr;
    };

    struct MixerRowRefs {
        QWidget* rowWidget = nullptr;
        QLabel* label = nullptr;
        QSlider* slider = nullptr;
        QLabel* value = nullptr;
        QCheckBox* unmute = nullptr;
    };

    void buildUi();
    QWidget* buildHeader();
    QWidget* buildSidebar();
    QWidget* buildFooter();
    QWidget* buildSbxTab();
    QWidget* buildEqTab();
    QWidget* buildPlaybackTab();
    QWidget* buildRecordingTab();
    QWidget* buildMixerTab();

    FxCardRefs createFxCard(QVBoxLayout* parent,
                            int minVal,
                            int maxVal,
                            const QString& suffix,
                            const std::function<void(bool)>& onToggle,
                            const std::function<void(int)>& onSlide);
    MixerRowRefs createMixerRow(QVBoxLayout* parent,
                                const QString& muteOp,
                                const QString& volOp);
    QLabel* addFormCombo(QGridLayout* grid,
                         int row,
                         QComboBox* combo,
                         const QString& opName);
    QLabel* addFormToggle(QGridLayout* grid,
                          int row,
                          QCheckBox* check,
                          const QString& opName);

    void dispatchOp(const QString& opName, const QJsonValue& value);
    void dispatchPair(const QString& opName, int index, qint64 value);
    QSlider* makeLedRgbSlider(QGridLayout* grid, int row, const QString& channelLabel);
    void sendLedColor();
    void rescanHardware();
    void applyLang(const QString& langCode);
    void applyTheme(const QString& themePref);
    bool detectSystemDark() const;
    void refreshProfiles();
    void refreshDiagnosticsAndRaw(const QJsonObject& stateObj);
    void syncUi();
    void redrawEqCurve();

    QString tStr(const char* key) const;
    QStringList tList(const char* key) const;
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
    std::array<QPushButton*, 5> navButtons_{};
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
    QComboBox* eqPresetCombo_ = nullptr;
    QPushButton* eqResetBtn_ = nullptr;
    QCheckBox* eqMasterSw_ = nullptr;
    EqCurveWidget* eqCurve_ = nullptr;
    QLabel* eqPreampHint_ = nullptr;
    QLabel* eqPreampVal_ = nullptr;
    QSlider* eqPreampSlider_ = nullptr;
    QLabel* eqPreampLbl_ = nullptr;
    std::array<QLabel*, 10> eqBandVals_{};
    std::array<QSlider*, 10> eqBandSliders_{};
    std::array<QLabel*, 10> eqBandLabels_{};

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
};
