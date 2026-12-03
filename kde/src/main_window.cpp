// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

/**
 * @file main_window.cpp
 * @brief Qt 6 / KDE Plasma 6 UI implementation, theming, localization, and sync logic.
 */

#include "main_window.hpp"

#include <QApplication>
#include <QButtonGroup>
#include <QClipboard>
#include <QFileDialog>
#include <QFont>
#include <QGuiApplication>
#include <QHBoxLayout>
#include <QIcon>
#include <QMetaObject>
#include <QProcess>
#include <QScrollArea>
#include <QSignalBlocker>
#include <QStyle>
#include <QStyleHints>
#include <QtGlobal>

namespace {

/** Creates a styled container card frame (`sbxHeroCard` when `hero` is true, else `sbxCard`). */
QFrame* makeCard(bool hero = false) {
    auto* frame = new QFrame();
    frame->setObjectName(hero ? QStringLiteral("sbxHeroCard") : QStringLiteral("sbxCard"));
    frame->setFrameShape(QFrame::StyledPanel);
    return frame;
}

/** Wraps `content` inside a frameless vertical `QScrollArea`. */
QScrollArea* wrapScrollPage(QWidget* content) {
    auto* area = new QScrollArea();
    area->setWidgetResizable(true);
    area->setFrameShape(QFrame::NoFrame);
    area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    area->setWidget(content);
    return area;
}

/** Recursively schedules child widgets for deletion and removes all items from `layout`. */
void clearLayout(QLayout* layout) {
    while (QLayoutItem* item = layout->takeAt(0)) {
        if (QWidget* w = item->widget()) {
            w->deleteLater();
        }
        if (QLayout* child = item->layout()) {
            clearLayout(child);
        }
        delete item;
    }
}

/** Formats signed EQ/preamp decibel offsets with an explicit `+` prefix when positive. */
QString formatSignedDb(int db) {
    return db > 0 ? QStringLiteral("+%1 dB").arg(db) : QStringLiteral("%1 dB").arg(db);
}

/** Builds a dark or light Fusion `QPalette` matching Creative Sound Blaster Command colors. */
QPalette buildThemePalette(bool dark) {
    QPalette p;
    if (dark) {
        p.setColor(QPalette::Window, QColor(20, 24, 32));
        p.setColor(QPalette::WindowText, QColor(232, 236, 245));
        p.setColor(QPalette::Base, QColor(15, 18, 26));
        p.setColor(QPalette::AlternateBase, QColor(27, 32, 44));
        p.setColor(QPalette::ToolTipBase, QColor(28, 33, 46));
        p.setColor(QPalette::ToolTipText, QColor(238, 242, 250));
        p.setColor(QPalette::Text, QColor(232, 236, 245));
        p.setColor(QPalette::Button, QColor(31, 37, 51));
        p.setColor(QPalette::ButtonText, QColor(232, 236, 245));
        p.setColor(QPalette::BrightText, Qt::white);
        p.setColor(QPalette::Highlight, QColor(227, 34, 43));
        p.setColor(QPalette::HighlightedText, Qt::white);
        p.setColor(QPalette::PlaceholderText, QColor(142, 152, 178));
    } else {
        p.setColor(QPalette::Window, QColor(244, 246, 250));
        p.setColor(QPalette::WindowText, QColor(26, 32, 44));
        p.setColor(QPalette::Base, QColor(255, 255, 255));
        p.setColor(QPalette::AlternateBase, QColor(236, 240, 247));
        p.setColor(QPalette::ToolTipBase, QColor(255, 255, 255));
        p.setColor(QPalette::ToolTipText, QColor(26, 32, 44));
        p.setColor(QPalette::Text, QColor(26, 32, 44));
        p.setColor(QPalette::Button, QColor(234, 238, 246));
        p.setColor(QPalette::ButtonText, QColor(26, 32, 44));
        p.setColor(QPalette::BrightText, Qt::white);
        p.setColor(QPalette::Highlight, QColor(214, 28, 38));
        p.setColor(QPalette::HighlightedText, Qt::white);
        p.setColor(QPalette::PlaceholderText, QColor(110, 122, 145));
    }
    return p;
}

/** QSS stylesheet framing sidebar buttons, sliders, cards, checkboxes, and log views. */
QString buildWindowStyleSheet(bool dark) {
    const QString bg = dark ? QStringLiteral("#121620") : QStringLiteral("#f5f7fb");
    const QString panel = dark ? QStringLiteral("#171c29") : QStringLiteral("#ffffff");
    const QString sidebar = dark ? QStringLiteral("#131824") : QStringLiteral("#eef1f7");
    const QString border = dark ? QStringLiteral("#262f42") : QStringLiteral("#d6dceb");
    const QString text = dark ? QStringLiteral("#e8ecf5") : QStringLiteral("#1a202c");
    const QString muted = dark ? QStringLiteral("#95a0ba") : QStringLiteral("#5a657d");
    const QString hover = dark ? QStringLiteral("rgba(255, 255, 255, 0.06)")
                               : QStringLiteral("rgba(0, 0, 0, 0.05)");
    const QString accent = QStringLiteral("#e3222b");

    return QStringLiteral(R"(
        QFrame#sbxHeader, QFrame#sbxFooter {
            background-color: %2;
            border-bottom: 1px solid %4;
        }
        QFrame#sbxFooter {
            border-bottom: none;
            border-top: 1px solid %4;
        }
        QFrame#sbxSidebar {
            background-color: %3;
            border-right: 1px solid %4;
        }
        QFrame#sbxCard {
            background-color: %2;
            border: 1px solid %4;
            border-radius: 10px;
        }
        QFrame#sbxHeroCard {
            background-color: %2;
            border: 1px solid %4;
            border-top: 2px solid %8;
            border-radius: 10px;
        }
        QScrollArea {
            background-color: %1;
        }
        QWidget#sbxPageContent {
            background-color: %1;
        }
        QLabel#sbxSectionTitle {
            font-size: 15px;
            font-weight: 700;
            color: %5;
        }
        QLabel#sbxCardTitle {
            font-size: 13px;
            font-weight: 700;
            color: %5;
        }
        QLabel#sbxMuted {
            font-size: 11px;
            color: %6;
        }
        QLabel#sbxValue {
            font-weight: 700;
            color: #ff4d56;
        }
        QLabel#sbxValueWarn {
            font-weight: 700;
            color: #e69d1c;
        }
        QPushButton#sbxAccentBtn {
            background-color: %8;
            color: #ffffff;
            border: none;
            border-radius: 7px;
            padding: 6px 14px;
            font-weight: 700;
        }
        QPushButton#sbxAccentBtn:hover {
            background-color: #f2353e;
        }
        QPushButton[sbxNav="true"] {
            text-align: left;
            background-color: transparent;
            color: %5;
            border: none;
            border-left: 3px solid transparent;
            border-radius: 7px;
            padding: 8px 10px;
            font-weight: 600;
        }
        QPushButton[sbxNav="true"]:hover {
            background-color: %7;
        }
        QPushButton[sbxNav="true"]:checked {
            background-color: rgba(227, 34, 43, 0.16);
            border-left: 3px solid %8;
            font-weight: 700;
        }
        QPushButton[sbxSeg="true"], QPushButton[sbxChip="true"] {
            border: 1px solid %4;
            border-radius: 7px;
            padding: 5px 11px;
            font-weight: 600;
        }
        QPushButton[sbxSeg="true"]:checked, QPushButton[sbxChip="true"]:checked {
            background-color: %8;
            border-color: %8;
            color: #ffffff;
        }
        QPlainTextEdit#sbxLogView {
            background-color: %3;
            color: %5;
            border: 1px solid %4;
            border-radius: 8px;
            font-family: monospace;
            font-size: 11px;
        }
    )")
        .arg(bg, panel, sidebar, border, text, muted, hover, accent);
}

/** Returns inline stylesheet rules for diagnostic status pills (`Ok`, `Warning`, `Error`, `Info`). */
QString badgeStyle(const QString& kind, bool dark) {
    if (kind == QLatin1String("Ok")) {
        return dark ? QStringLiteral("background: rgba(46,204,113,0.18); color: #5ee694; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;")
                    : QStringLiteral("background: rgba(34,168,88,0.14); color: #157347; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;");
    }
    if (kind == QLatin1String("Warning")) {
        return dark ? QStringLiteral("background: rgba(241,196,15,0.20); color: #f8cf4e; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;")
                    : QStringLiteral("background: rgba(217,155,0,0.15); color: #996500; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;");
    }
    if (kind == QLatin1String("Error")) {
        return dark ? QStringLiteral("background: rgba(231,76,60,0.22); color: #ff7070; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;")
                    : QStringLiteral("background: rgba(220,53,69,0.14); color: #b02a37; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;");
    }
    return dark ? QStringLiteral("background: rgba(56,152,236,0.20); color: #74bef7; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;")
                : QStringLiteral("background: rgba(25,118,210,0.12); color: #0b5ed7; border-radius: 5px; padding: 2px 8px; font-size: 11px; font-weight: 700;");
}

/** Returns high-contrast warning banner stylesheet matching light or dark theme. */
QString bannerStyle(bool dark) {
    return dark
        ? QStringLiteral("background: rgba(241,196,15,0.14); border: 1px solid rgba(241,196,15,0.35); color: #f8cf4e; border-radius: 8px; padding: 9px 12px; font-size: 12px; font-weight: 600;")
        : QStringLiteral("background: rgba(217,130,0,0.12); border: 1px solid rgba(217,130,0,0.32); color: #8a4b00; border-radius: 8px; padding: 9px 12px; font-size: 12px; font-weight: 600;");
}

/** Creates an initially hidden word-wrapped warning banner label in `root`. */
QLabel* makeWarnBanner(QVBoxLayout* root) {
    auto* lbl = new QLabel();
    lbl->setWordWrap(true);
    lbl->setVisible(false);
    root->addWidget(lbl);
    return lbl;
}

/** Replaces `box` items only when item texts actually differ, avoiding popup close/flicker. */
void syncComboOptions(QComboBox* box, const QStringList& items, int selectedIdx) {
    bool same = (box->count() == items.size());
    if (same) {
        for (int i = 0; i < items.size(); ++i) {
            if (box->itemText(i) != items.at(i)) {
                same = false;
                break;
            }
        }
    }
    QSignalBlocker blocker(box);
    if (!same) {
        box->clear();
        box->addItems(items);
    }
    if (selectedIdx >= 0 && selectedIdx < box->count()) {
        box->setCurrentIndex(selectedIdx);
    }
}

}  // namespace

MainWindow::MainWindow(const QString& preferredCard,
                       bool forceDemo,
                       const QString& demoModel,
                       const QString& forcedLang,
                       QWidget* parent)
    : QMainWindow(parent),
      core_(preferredCard, forceDemo, demoModel),
      systemPalette_(qApp->palette()) {
    QJsonObject settings = CoreBridge::loadSettings();
    themePref_ = settings.value(QStringLiteral("theme")).toString(QStringLiteral("System"));
    QString rawLang = settings.value(QStringLiteral("lang")).toString(QStringLiteral("System"));
    QString parsedSaved = CoreBridge::normalizeLangCode(rawLang);
    langPref_ = parsedSaved.isEmpty() ? QStringLiteral("System") : parsedSaved;
    if (!forcedLang.isEmpty()) {
        QString parsedForced = CoreBridge::normalizeLangCode(forcedLang);
        if (!parsedForced.isEmpty()) {
            langPref_ = parsedForced;
        }
    }
    langCode_ = CoreBridge::resolveLangCode(langPref_);

    resize(1060, 720);
    setMinimumSize(880, 620);

    buildUi();
    i18n_ = core_.i18n(langCode_);
    applyTheme(themePref_);
    applyLang(langPref_);

    if (auto* hints = QGuiApplication::styleHints()) {
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
        connect(hints, &QStyleHints::colorSchemeChanged, this, [this]() {
            if (themePref_ == QLatin1String("System")) {
                applyTheme(QStringLiteral("System"));
            }
        });
#endif
    }
}

MainWindow::~MainWindow() {
    if (logThread_ && logThread_->isRunning()) {
        logThread_->wait();
    }
}

void MainWindow::buildUi() {
    auto* central = new QWidget(this);
    auto* outer = new QVBoxLayout(central);
    outer->setContentsMargins(0, 0, 0, 0);
    outer->setSpacing(0);

    outer->addWidget(buildHeader());

    auto* body = new QHBoxLayout();
    body->setContentsMargins(0, 0, 0, 0);
    body->setSpacing(0);

    stack_ = new QStackedWidget();
    stack_->addWidget(buildSbxTab());
    stack_->addWidget(buildEqTab());
    stack_->addWidget(buildPlaybackTab());
    stack_->addWidget(buildRecordingTab());
    stack_->addWidget(buildMixerTab());
    stack_->addWidget(buildAboutTab());

    body->addWidget(buildSidebar());
    body->addWidget(stack_, 1);
    outer->addLayout(body, 1);

    outer->addWidget(buildFooter());
    setCentralWidget(central);
}

QWidget* MainWindow::buildHeader() {
    auto* frame = new QFrame();
    frame->setObjectName(QStringLiteral("sbxHeader"));
    auto* row = new QHBoxLayout(frame);
    row->setContentsMargins(16, 10, 16, 10);
    row->setSpacing(12);

    auto* iconLbl = new QLabel();
    iconLbl->setPixmap(
        QIcon::fromTheme(QStringLiteral("sbx-command-kde"),
                         QIcon::fromTheme(QStringLiteral("audio-card")))
            .pixmap(26, 26));
    row->addWidget(iconLbl);

    auto* titleCol = new QVBoxLayout();
    titleCol->setSpacing(1);
    hdrTitle_ = new QLabel();
    hdrTitle_->setObjectName(QStringLiteral("sbxCardTitle"));
    hdrSubtitle_ = new QLabel();
    hdrSubtitle_->setObjectName(QStringLiteral("sbxMuted"));
    titleCol->addWidget(hdrTitle_);
    titleCol->addWidget(hdrSubtitle_);
    row->addLayout(titleCol);
    row->addStretch(1);

    statusBadge_ = new QLabel();
    statusBadge_->setTextFormat(Qt::PlainText);
    row->addWidget(statusBadge_);

    themeLbl_ = new QLabel();
    themeLbl_->setObjectName(QStringLiteral("sbxMuted"));
    themeCombo_ = new QComboBox();
    themeCombo_->addItems({QStringLiteral("System"), QStringLiteral("Dark"), QStringLiteral("Light")});
    connect(themeCombo_, &QComboBox::currentIndexChanged, this, [this](int idx) {
        if (syncing_) return;
        QString next = QStringLiteral("System");
        if (idx == 1) next = QStringLiteral("Dark");
        else if (idx == 2) next = QStringLiteral("Light");
        themePref_ = next;
        CoreBridge::saveSettings(themePref_, langPref_);
        applyTheme(themePref_);
    });
    row->addWidget(themeLbl_);
    row->addWidget(themeCombo_);

    langLbl_ = new QLabel();
    langLbl_->setObjectName(QStringLiteral("sbxMuted"));
    langCombo_ = new QComboBox();
    const QJsonArray langs = CoreBridge::supportedLanguages();
    for (const QJsonValue& val : langs) {
        const QJsonObject obj = val.toObject();
        langCodes_.append(obj.value(QStringLiteral("code")).toString());
        langCombo_->addItem(obj.value(QStringLiteral("label")).toString());
    }
    connect(langCombo_, &QComboBox::currentIndexChanged, this, [this](int idx) {
        if (syncing_ || idx < 0 || idx >= langCodes_.size()) return;
        langPref_ = langCodes_.at(idx);
        CoreBridge::saveSettings(themePref_, langPref_);
        applyLang(langPref_);
    });

    row->addWidget(langLbl_);
    row->addWidget(langCombo_);
    return frame;
}

QWidget* MainWindow::buildSidebar() {
    auto* frame = new QFrame();
    frame->setObjectName(QStringLiteral("sbxSidebar"));
    frame->setFixedWidth(238);
    auto* col = new QVBoxLayout(frame);
    col->setContentsMargins(12, 12, 12, 12);
    col->setSpacing(8);

    auto* brand = makeCard(false);
    auto* brandCol = new QVBoxLayout(brand);
    brandCol->setContentsMargins(10, 10, 10, 10);
    brandCol->setSpacing(6);
    brandTitle_ = new QLabel(QStringLiteral("SOUND BLASTER"));
    brandTitle_->setTextFormat(Qt::PlainText);
    brandTitle_->setObjectName(QStringLiteral("sbxCardTitle"));
    brandTitle_->setWordWrap(true);
    modeBadge_ = new QLabel();
    modeBadge_->setSizePolicy(QSizePolicy::Maximum, QSizePolicy::Preferred);
    capBadge_ = new QLabel();
    capBadge_->setObjectName(QStringLiteral("sbxMuted"));
    brandCol->addWidget(brandTitle_);
    brandCol->addWidget(modeBadge_);
    brandCol->addWidget(capBadge_);
    col->addWidget(brand);

    const std::array<const char*, 6> icons = {
        "audio-speakers",
        "view-media-equalizer",
        "audio-headphones",
        "audio-input-microphone",
        "utilities-system-monitor",
        "help-about",
    };
    auto* navGroup = new QButtonGroup(this);
    navGroup->setExclusive(true);
    for (int i = 0; i < 6; ++i) {
        auto* btn = new QPushButton();
        btn->setCheckable(true);
        btn->setProperty("sbxNav", true);
        btn->setIcon(QIcon::fromTheme(QString::fromLatin1(icons[i])));
        navGroup->addButton(btn, i);
        connect(btn, &QPushButton::clicked, this, [this, i]() {
            stack_->setCurrentIndex(i);
        });
        navButtons_[i] = btn;
        col->addWidget(btn);
    }
    navButtons_[0]->setChecked(true);

    col->addStretch(1);

    sidebarHwLbl_ = new QLabel();
    sidebarHwLbl_->setTextFormat(Qt::PlainText);
    sidebarHwLbl_->setObjectName(QStringLiteral("sbxMuted"));
    sidebarHwLbl_->setWordWrap(true);
    col->addWidget(sidebarHwLbl_);
    return frame;
}

QWidget* MainWindow::buildFooter() {
    auto* frame = new QFrame();
    frame->setObjectName(QStringLiteral("sbxFooter"));
    auto* row = new QHBoxLayout(frame);
    row->setContentsMargins(14, 9, 14, 9);
    row->setSpacing(10);

    spkQuickBtn_ = new QPushButton();
    hpQuickBtn_ = new QPushButton();
    spkQuickBtn_->setCheckable(true);
    hpQuickBtn_->setCheckable(true);
    spkQuickBtn_->setProperty("sbxChip", true);
    hpQuickBtn_->setProperty("sbxChip", true);
    auto* outGroup = new QButtonGroup(this);
    outGroup->addButton(spkQuickBtn_, 0);
    outGroup->addButton(hpQuickBtn_, 1);
    connect(spkQuickBtn_, &QPushButton::clicked, this, [this]() {
        if (!syncing_) dispatchOp(QStringLiteral("OutputTarget"), 0);
    });
    connect(hpQuickBtn_, &QPushButton::clicked, this, [this]() {
        if (!syncing_) dispatchOp(QStringLiteral("OutputTarget"), 1);
    });

    footerDirectLbl_ = new QLabel();
    footerDirectSw_ = new QCheckBox();
    connect(footerDirectSw_, &QCheckBox::toggled, this, [this](bool on) {
        if (!syncing_) dispatchOp(QStringLiteral("DirectMode"), on);
    });

    footerMasterLbl_ = new QLabel();
    footerMasterSw_ = new QCheckBox();
    connect(footerMasterSw_, &QCheckBox::toggled, this, [this](bool on) {
        if (!syncing_) dispatchOp(QStringLiteral("MasterMute"), on);
    });

    footerMasterSlider_ = new QSlider(Qt::Horizontal);
    footerMasterSlider_->setRange(0, 99);
    connect(footerMasterSlider_, &QSlider::valueChanged, this, [this](int val) {
        if (!syncing_) dispatchOp(QStringLiteral("MasterVol"), val);
    });
    footerMasterVal_ = new QLabel(QStringLiteral("90%"));
    footerMasterVal_->setMinimumWidth(46);

    syncBtn_ = new QPushButton();
    syncBtn_->setProperty("sbxChip", true);
    connect(syncBtn_, &QPushButton::clicked, this, [this]() { rescanHardware(); });

    row->addWidget(spkQuickBtn_);
    row->addWidget(hpQuickBtn_);
    row->addSpacing(8);
    row->addWidget(footerDirectLbl_);
    row->addWidget(footerDirectSw_);
    row->addSpacing(8);
    row->addWidget(footerMasterLbl_);
    row->addWidget(footerMasterSw_);
    row->addWidget(footerMasterSlider_, 1);
    row->addWidget(footerMasterVal_);
    row->addWidget(syncBtn_);
    return frame;
}

MainWindow::FxCardRefs MainWindow::createFxCard(
    QVBoxLayout* parent,
    int minVal,
    int maxVal,
    const QString& suffix,
    const std::function<void(bool)>& onToggle,
    const std::function<void(int)>& onSlide) {
    FxCardRefs refs;
    refs.card = makeCard(false);
    refs.bodyLayout = new QVBoxLayout(refs.card);
    refs.bodyLayout->setContentsMargins(14, 12, 14, 12);
    refs.bodyLayout->setSpacing(8);

    auto* top = new QHBoxLayout();
    auto* textCol = new QVBoxLayout();
    textCol->setSpacing(2);
    refs.title = new QLabel();
    refs.title->setObjectName(QStringLiteral("sbxCardTitle"));
    refs.desc = new QLabel();
    refs.desc->setObjectName(QStringLiteral("sbxMuted"));
    refs.desc->setWordWrap(true);
    textCol->addWidget(refs.title);
    textCol->addWidget(refs.desc);

    refs.value = new QLabel();
    refs.value->setObjectName(QStringLiteral("sbxValue"));
    refs.value->setMinimumWidth(68);
    refs.value->setAlignment(Qt::AlignRight | Qt::AlignVCenter);

    refs.toggle = new QCheckBox();
    connect(refs.toggle, &QCheckBox::toggled, this, [this, onToggle](bool on) {
        if (!syncing_) onToggle(on);
    });

    top->addLayout(textCol, 1);
    top->addWidget(refs.value);
    top->addWidget(refs.toggle);
    refs.bodyLayout->addLayout(top);

    refs.slider = new QSlider(Qt::Horizontal);
    refs.slider->setRange(minVal, maxVal);
    QLabel* valLbl = refs.value;
    connect(refs.slider, &QSlider::valueChanged, this, [this, valLbl, suffix, onSlide](int v) {
        valLbl->setText(QStringLiteral("%1 %2").arg(v).arg(suffix).trimmed());
        if (!syncing_) onSlide(v);
    });
    refs.bodyLayout->addWidget(refs.slider);

    parent->addWidget(refs.card);
    return refs;
}

QWidget* MainWindow::buildSbxTab() {
    auto* page = new QWidget();
    page->setObjectName(QStringLiteral("sbxPageContent"));
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(16, 16, 16, 18);
    root->setSpacing(12);

    auto* hero = makeCard(true);
    auto* heroRow = new QHBoxLayout(hero);
    heroRow->setContentsMargins(14, 12, 14, 12);
    auto* hText = new QVBoxLayout();
    sbxTitle_ = new QLabel();
    sbxTitle_->setObjectName(QStringLiteral("sbxSectionTitle"));
    sbxDesc_ = new QLabel();
    sbxDesc_->setObjectName(QStringLiteral("sbxMuted"));
    sbxDesc_->setWordWrap(true);
    hText->addWidget(sbxTitle_);
    hText->addWidget(sbxDesc_);
    sbxMasterSw_ = new QCheckBox();
    connect(sbxMasterSw_, &QCheckBox::toggled, this, [this](bool on) {
        if (!syncing_) dispatchOp(QStringLiteral("OutFxEnable"), on);
    });
    heroRow->addLayout(hText, 1);
    heroRow->addWidget(sbxMasterSw_);
    root->addWidget(hero);

    sbxBanner_ = makeWarnBanner(root);

    sbxProfCard_ = makeCard(false);
    auto* profLayout = new QVBoxLayout(sbxProfCard_);
    profLayout->setContentsMargins(14, 12, 14, 12);
    profLayout->setSpacing(10);
    profHdr_ = new QLabel();
    profHdr_->setObjectName(QStringLiteral("sbxCardTitle"));
    profLayout->addWidget(profHdr_);

    profGridHost_ = new QWidget();
    profGrid_ = new QGridLayout(profGridHost_);
    profGrid_->setContentsMargins(0, 0, 0, 0);
    profGrid_->setSpacing(8);
    profLayout->addWidget(profGridHost_);

    auto* saveRow = new QHBoxLayout();
    profNameEdit_ = new QLineEdit();
    profSaveBtn_ = new QPushButton();
    profSaveBtn_->setObjectName(QStringLiteral("sbxAccentBtn"));
    connect(profSaveBtn_, &QPushButton::clicked, this, [this]() {
        const QString name = profNameEdit_->text().trimmed();
        if (name.isEmpty()) return;
        OpOutcome out = core_.saveProfile(name);
        if (out.ok) {
            profNameEdit_->clear();
            refreshProfiles();
            statusBadge_->setText(tStr("sbx_profile_active"));
        } else {
            statusBadge_->setText(QStringLiteral("Error: ") + out.error);
        }
    });
    saveRow->addWidget(profNameEdit_, 1);
    saveRow->addWidget(profSaveBtn_);
    profLayout->addLayout(saveRow);
    root->addWidget(sbxProfCard_);

    sbxSurround_ = createFxCard(
        root, 0, 100, QStringLiteral("%"),
        [this](bool on) { dispatchOp(QStringLiteral("SurroundOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("SurroundLevel"), v); });
    sbxCrystalizer_ = createFxCard(
        root, 0, 100, QStringLiteral("%"),
        [this](bool on) { dispatchOp(QStringLiteral("CrystalizerOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("CrystalizerLevel"), v); });

    sbxXBass_ = createFxCard(
        root, 0, 100, QStringLiteral("%"),
        [this](bool on) { dispatchOp(QStringLiteral("XBassOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("XBassLevel"), v); });
    auto* xoverRow = new QHBoxLayout();
    xoverLbl_ = new QLabel();
    xoverLbl_->setObjectName(QStringLiteral("sbxMuted"));
    xoverSlider_ = new QSlider(Qt::Horizontal);
    xoverSlider_->setRange(1, 100);
    xoverVal_ = new QLabel(QStringLiteral("80 Hz"));
    xoverVal_->setObjectName(QStringLiteral("sbxValue"));
    xoverVal_->setMinimumWidth(68);
    xoverVal_->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    connect(xoverSlider_, &QSlider::valueChanged, this, [this](int step) {
        xoverVal_->setText(QStringLiteral("%1 Hz").arg(step * 10));
        if (!syncing_) dispatchOp(QStringLiteral("XBassXover"), step);
    });
    xoverRow->addWidget(xoverLbl_);
    xoverRow->addWidget(xoverSlider_, 1);
    xoverRow->addWidget(xoverVal_);
    sbxXBass_.bodyLayout->addLayout(xoverRow);

    sbxSmartVol_ = createFxCard(
        root, 0, 100, QStringLiteral("%"),
        [this](bool on) { dispatchOp(QStringLiteral("SmartVolOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("SmartVolLevel"), v); });
    auto* modeRow = new QHBoxLayout();
    smartModeLbl_ = new QLabel();
    smartModeLbl_->setObjectName(QStringLiteral("sbxMuted"));
    smartModeCombo_ = new QComboBox();
    connect(smartModeCombo_, &QComboBox::currentIndexChanged, this, [this](int idx) {
        if (!syncing_ && idx >= 0) dispatchOp(QStringLiteral("SmartVolMode"), idx);
    });
    modeRow->addWidget(smartModeLbl_);
    modeRow->addWidget(smartModeCombo_);
    modeRow->addStretch(1);
    sbxSmartVol_.bodyLayout->addLayout(modeRow);

    sbxDialog_ = createFxCard(
        root, 0, 100, QStringLiteral("%"),
        [this](bool on) { dispatchOp(QStringLiteral("DialogPlusOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("DialogPlusLevel"), v); });

    root->addStretch(1);
    return wrapScrollPage(page);
}

QWidget* MainWindow::buildEqTab() {
    auto* page = new QWidget();
    page->setObjectName(QStringLiteral("sbxPageContent"));
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(16, 16, 16, 18);
    root->setSpacing(12);

    auto* hero = makeCard(true);
    auto* hRow = new QHBoxLayout(hero);
    hRow->setContentsMargins(14, 12, 14, 12);
    auto* tCol = new QVBoxLayout();
    eqTitle_ = new QLabel();
    eqTitle_->setObjectName(QStringLiteral("sbxSectionTitle"));
    eqDesc_ = new QLabel();
    eqDesc_->setObjectName(QStringLiteral("sbxMuted"));
    eqDesc_->setWordWrap(true);
    tCol->addWidget(eqTitle_);
    tCol->addWidget(eqDesc_);

    eqPresetCombo_ = new QComboBox();
    connect(eqPresetCombo_, &QComboBox::currentIndexChanged, this, [this](int idx) {
        if (!syncing_ && idx >= 0) dispatchOp(QStringLiteral("EqPreset"), idx);
    });
    eqResetBtn_ = new QPushButton();
    eqResetBtn_->setProperty("sbxChip", true);
    connect(eqResetBtn_, &QPushButton::clicked, this, [this]() {
        dispatchUnitOp(QStringLiteral("EqResetFlat"));
    });
    eqMasterSw_ = new QCheckBox();
    connect(eqMasterSw_, &QCheckBox::toggled, this, [this](bool on) {
        if (!syncing_) dispatchOp(QStringLiteral("EqOn"), on);
    });

    hRow->addLayout(tCol, 1);
    hRow->addWidget(eqPresetCombo_);
    hRow->addWidget(eqResetBtn_);
    hRow->addWidget(eqMasterSw_);
    root->addWidget(hero);

    eqBanner_ = makeWarnBanner(root);
    eqBandsBanner_ = makeWarnBanner(root);

    auto* curveCard = makeCard(false);
    auto* curveLayout = new QVBoxLayout(curveCard);
    curveLayout->setContentsMargins(12, 12, 12, 12);
    eqCurve_ = new EqCurveWidget();
    curveLayout->addWidget(eqCurve_);
    root->addWidget(curveCard);

    auto* slidersCard = makeCard(false);
    auto* sLayout = new QVBoxLayout(slidersCard);
    sLayout->setContentsMargins(14, 12, 14, 12);
    sLayout->setSpacing(10);

    eqPreampHint_ = new QLabel();
    eqPreampHint_->setObjectName(QStringLiteral("sbxMuted"));
    eqPreampHint_->setWordWrap(true);
    sLayout->addWidget(eqPreampHint_);

    auto* bandsRow = new QHBoxLayout();
    bandsRow->setSpacing(8);

    auto makeSliderCol = [this](QLabel*& valLbl, QSlider*& slider, QLabel*& nameLbl) {
        auto* col = new QVBoxLayout();
        col->setSpacing(4);
        valLbl = new QLabel(QStringLiteral("0 dB"));
        valLbl->setObjectName(QStringLiteral("sbxValue"));
        valLbl->setAlignment(Qt::AlignHCenter);
        slider = new QSlider(Qt::Vertical);
        slider->setRange(-24, 24);
        slider->setMinimumHeight(210);
        slider->setTickPosition(QSlider::TicksBothSides);
        slider->setTickInterval(12);
        nameLbl = new QLabel();
        nameLbl->setObjectName(QStringLiteral("sbxMuted"));
        nameLbl->setAlignment(Qt::AlignHCenter);
        col->addWidget(valLbl);
        col->addWidget(slider, 1, Qt::AlignHCenter);
        col->addWidget(nameLbl);
        return col;
    };

    bandsRow->addLayout(makeSliderCol(eqPreampVal_, eqPreampSlider_, eqPreampLbl_), 1);
    eqPreampTimer_ = new QTimer(this);
    eqPreampTimer_->setSingleShot(true);
    eqPreampTimer_->setInterval(45);
    connect(eqPreampTimer_, &QTimer::timeout, this, [this]() {
        if (eqPreampSlider_) dispatchOp(QStringLiteral("EqPreampDb"), eqPreampSlider_->value());
    });
    connect(eqPreampSlider_, &QSlider::valueChanged, this, [this](int db) {
        eqPreampVal_->setText(formatSignedDb(db));
        if (!syncing_) eqPreampTimer_->start();
        redrawEqCurve();
    });

    for (int i = 0; i < 10; ++i) {
        bandsRow->addLayout(makeSliderCol(eqBandVals_[i], eqBandSliders_[i], eqBandLabels_[i]), 1);
        eqBandTimers_[i] = new QTimer(this);
        eqBandTimers_[i]->setSingleShot(true);
        eqBandTimers_[i]->setInterval(45);
        connect(eqBandTimers_[i], &QTimer::timeout, this, [this, i]() {
            if (eqBandSliders_[i]) dispatchPair(QStringLiteral("EqBandDb"), i, eqBandSliders_[i]->value());
        });
        connect(eqBandSliders_[i], &QSlider::valueChanged, this, [this, i](int db) {
            eqBandVals_[i]->setText(formatSignedDb(db));
            if (!syncing_) eqBandTimers_[i]->start();
            redrawEqCurve();
        });
    }

    sLayout->addLayout(bandsRow);
    root->addWidget(slidersCard);
    root->addStretch(1);
    return wrapScrollPage(page);
}

QLabel* MainWindow::addFormCombo(QGridLayout* grid, int row, QComboBox* combo, const QString& opName) {
    auto* lbl = new QLabel();
    grid->addWidget(lbl, row, 0);
    grid->addWidget(combo, row, 1);
    connect(combo, &QComboBox::currentIndexChanged, this, [this, opName](int idx) {
        if (!syncing_ && idx >= 0) dispatchOp(opName, idx);
    });
    return lbl;
}

QLabel* MainWindow::addFormToggle(QGridLayout* grid, int row, QCheckBox* check, const QString& opName) {
    auto* lbl = new QLabel();
    grid->addWidget(lbl, row, 0);
    grid->addWidget(check, row, 1, Qt::AlignLeft);
    connect(check, &QCheckBox::toggled, this, [this, opName](bool on) {
        if (!syncing_) dispatchOp(opName, on);
    });
    return lbl;
}

QWidget* MainWindow::buildPlaybackTab() {
    auto* page = new QWidget();
    page->setObjectName(QStringLiteral("sbxPageContent"));
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(16, 16, 16, 18);
    root->setSpacing(12);

    auto* routeCard = makeCard(true);
    auto* routeLayout = new QVBoxLayout(routeCard);
    routeLayout->setContentsMargins(14, 12, 14, 12);
    routeLayout->setSpacing(10);
    pbHdr_ = new QLabel();
    pbHdr_->setObjectName(QStringLiteral("sbxSectionTitle"));
    routeLayout->addWidget(pbHdr_);

    auto* rGrid = new QGridLayout();
    rGrid->setColumnStretch(0, 1);
    pbOutputCombo_ = new QComboBox();
    pbAutoDetectSw_ = new QCheckBox();
    pbDirectSw_ = new QCheckBox();
    pbHpGainCombo_ = new QComboBox();
    pbFilterCombo_ = new QComboBox();
    pbLblOutput_ = addFormCombo(rGrid, 0, pbOutputCombo_, QStringLiteral("OutputTarget"));
    pbLblAutoDetect_ = addFormToggle(rGrid, 1, pbAutoDetectSw_, QStringLiteral("HpAutoDetect"));
    pbLblDirect_ = addFormToggle(rGrid, 2, pbDirectSw_, QStringLiteral("DirectMode"));
    pbLblHpGain_ = addFormCombo(rGrid, 3, pbHpGainCombo_, QStringLiteral("HeadphoneGain"));
    pbLblFilter_ = addFormCombo(rGrid, 4, pbFilterCombo_, QStringLiteral("SoundFilter"));
    routeLayout->addLayout(rGrid);

    pbDacHint_ = new QLabel();
    pbDacHint_->setObjectName(QStringLiteral("sbxMuted"));
    pbDacHint_->setWordWrap(true);
    routeLayout->addWidget(pbDacHint_);

    auto* testRow = new QHBoxLayout();
    pbTestBtn_ = new QPushButton();
    pbTestBtn_->setObjectName(QStringLiteral("sbxAccentBtn"));
    pbTestStatus_ = new QLabel();
    pbTestStatus_->setObjectName(QStringLiteral("sbxMuted"));
    connect(pbTestBtn_, &QPushButton::clicked, this, [this]() {
        QJsonObject stateObj = lastPayload_.value(QStringLiteral("state")).toObject();
        if (stateObj.value(QStringLiteral("is_demo")).toBool()) {
            pbTestStatus_->setText(tStr("pb_test_demo"));
            return;
        }
        int cardIdx = stateObj.value(QStringLiteral("card_index")).toInt(0);
        QString dev = QStringLiteral("plughw:%1,0").arg(cardIdx);
        bool started = QProcess::startDetached(
            QStringLiteral("speaker-test"),
            {QStringLiteral("-D"), dev, QStringLiteral("-c"), QStringLiteral("2"),
             QStringLiteral("-l"), QStringLiteral("1"), QStringLiteral("-t"), QStringLiteral("wav")});
        pbTestStatus_->setText(
            started ? QStringLiteral("%1 %2...").arg(tStr("pb_test_playing"), dev)
                    : QStringLiteral("speaker-test failed to start"));
    });
    testRow->addWidget(pbTestBtn_);
    testRow->addWidget(pbTestStatus_, 1);
    routeLayout->addLayout(testRow);
    root->addWidget(routeCard);

    // AE-5 / AE-5 Plus RGB LED Strip (shown dynamically when card exposes LED Strip kcontrols)
    pbLedCard_ = makeCard(false);
    auto* ledLayout = new QVBoxLayout(pbLedCard_);
    ledLayout->setContentsMargins(14, 12, 14, 12);
    ledLayout->setSpacing(10);
    pbLedHdr_ = new QLabel();
    pbLedHdr_->setObjectName(QStringLiteral("sbxCardTitle"));
    pbLedHint_ = new QLabel();
    pbLedHint_->setObjectName(QStringLiteral("sbxMuted"));
    pbLedHint_->setWordWrap(true);
    ledLayout->addWidget(pbLedHdr_);
    ledLayout->addWidget(pbLedHint_);

    static const std::array<std::array<int, 3>, 6> kLedPresets = {{
        {255, 30, 38},
        {0, 229, 255},
        {0, 220, 120},
        {255, 170, 0},
        {255, 255, 255},
        {0, 0, 0},
    }};
    auto* presetGrid = new QGridLayout();
    presetGrid->setSpacing(6);
    for (int i = 0; i < 6; ++i) {
        auto* btn = new QPushButton();
        btn->setProperty("sbxChip", true);
        const auto c = kLedPresets[static_cast<size_t>(i)];
        connect(btn, &QPushButton::clicked, this, [this, c]() {
            QJsonArray arr;
            arr.append(c[0]);
            arr.append(c[1]);
            arr.append(c[2]);
            dispatchOp(QStringLiteral("LedStripColor"), arr);
        });
        pbLedPresetBtns_[static_cast<size_t>(i)] = btn;
        presetGrid->addWidget(btn, i / 3, i % 3);
    }
    ledLayout->addLayout(presetGrid);

    auto* countRow = new QHBoxLayout();
    pbLedCountLbl_ = new QLabel();
    pbLedCountSlider_ = new QSlider(Qt::Horizontal);
    pbLedCountSlider_->setRange(1, 100);
    pbLedCountVal_ = new QLabel(QStringLiteral("20/100"));
    pbLedCountVal_->setObjectName(QStringLiteral("sbxValue"));
    pbLedCountVal_->setMinimumWidth(64);
    pbLedCountVal_->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    connect(pbLedCountSlider_, &QSlider::valueChanged, this, [this](int val) {
        pbLedCountVal_->setText(QStringLiteral("%1/100").arg(val));
        if (!syncing_) dispatchOp(QStringLiteral("LedStripCount"), val);
    });
    countRow->addWidget(pbLedCountLbl_);
    countRow->addWidget(pbLedCountSlider_, 1);
    countRow->addWidget(pbLedCountVal_);
    ledLayout->addLayout(countRow);

    auto* colorHdrRow = new QHBoxLayout();
    pbLedColorLbl_ = new QLabel();
    pbLedHexVal_ = new QLabel(QStringLiteral("#FF1E26"));
    pbLedHexVal_->setObjectName(QStringLiteral("sbxValue"));
    pbLedHexVal_->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    colorHdrRow->addWidget(pbLedColorLbl_, 1);
    colorHdrRow->addWidget(pbLedHexVal_);
    ledLayout->addLayout(colorHdrRow);

    auto* rgbGrid = new QGridLayout();
    rgbGrid->setColumnStretch(1, 1);
    pbLedRSlider_ = makeLedRgbSlider(rgbGrid, 0, QStringLiteral("R"));
    pbLedGSlider_ = makeLedRgbSlider(rgbGrid, 1, QStringLiteral("G"));
    pbLedBSlider_ = makeLedRgbSlider(rgbGrid, 2, QStringLiteral("B"));
    ledLayout->addLayout(rgbGrid);
    root->addWidget(pbLedCard_);

    auto* spkCard = makeCard(false);
    auto* spkLayout = new QVBoxLayout(spkCard);
    spkLayout->setContentsMargins(14, 12, 14, 12);
    spkLayout->setSpacing(10);
    pbSpkHdr_ = new QLabel();
    pbSpkHdr_->setObjectName(QStringLiteral("sbxCardTitle"));
    spkLayout->addWidget(pbSpkHdr_);

    auto* spkGrid = new QGridLayout();
    spkGrid->setColumnStretch(0, 1);
    pbSpkCfgCombo_ = new QComboBox();
    pbFullFrontSw_ = new QCheckBox();
    pbFullRearSw_ = new QCheckBox();
    pbBassRedirSw_ = new QCheckBox();
    pbLblSpkCfg_ = addFormCombo(spkGrid, 0, pbSpkCfgCombo_, QStringLiteral("SpeakerCfg"));
    pbLblFullFront_ = addFormToggle(spkGrid, 1, pbFullFrontSw_, QStringLiteral("FullRangeFront"));
    pbLblFullRear_ = addFormToggle(spkGrid, 2, pbFullRearSw_, QStringLiteral("FullRangeRear"));
    pbLblBassRedir_ = addFormToggle(spkGrid, 3, pbBassRedirSw_, QStringLiteral("BassRedirection"));
    spkLayout->addLayout(spkGrid);

    auto* bxRow = new QHBoxLayout();
    pbBassXoverLbl_ = new QLabel();
    pbBassXoverLbl_->setMinimumWidth(190);
    pbBassXoverSlider_ = new QSlider(Qt::Horizontal);
    pbBassXoverSlider_->setRange(1, 100);
    pbBassXoverVal_ = new QLabel(QStringLiteral("80 Hz"));
    pbBassXoverVal_->setObjectName(QStringLiteral("sbxValue"));
    pbBassXoverVal_->setMinimumWidth(68);
    pbBassXoverVal_->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    connect(pbBassXoverSlider_, &QSlider::valueChanged, this, [this](int step) {
        pbBassXoverVal_->setText(QStringLiteral("%1 Hz").arg(step * 10));
        if (!syncing_) dispatchOp(QStringLiteral("BassRedirectionXover"), step);
    });
    bxRow->addWidget(pbBassXoverLbl_);
    bxRow->addWidget(pbBassXoverSlider_, 1);
    bxRow->addWidget(pbBassXoverVal_);
    spkLayout->addLayout(bxRow);

    auto* sgRow = new QHBoxLayout();
    pbSubGainLbl_ = new QLabel();
    pbSubGainLbl_->setMinimumWidth(190);
    pbSubGainSlider_ = new QSlider(Qt::Horizontal);
    pbSubGainSlider_->setRange(-24, 24);
    pbSubGainVal_ = new QLabel(QStringLiteral("0 dB"));
    pbSubGainVal_->setObjectName(QStringLiteral("sbxValue"));
    pbSubGainVal_->setMinimumWidth(68);
    pbSubGainVal_->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    connect(pbSubGainSlider_, &QSlider::valueChanged, this, [this](int db) {
        pbSubGainVal_->setText(formatSignedDb(db));
        if (!syncing_) dispatchOp(QStringLiteral("BassRedirectionSubGainDb"), db);
    });
    sgRow->addWidget(pbSubGainLbl_);
    sgRow->addWidget(pbSubGainSlider_, 1);
    sgRow->addWidget(pbSubGainVal_);
    spkLayout->addLayout(sgRow);
    root->addWidget(spkCard);

    auto* calCard = makeCard(false);
    auto* calLayout = new QVBoxLayout(calCard);
    calLayout->setContentsMargins(14, 12, 14, 12);
    calLayout->setSpacing(8);
    pbCalHdr_ = new QLabel();
    pbCalHdr_->setObjectName(QStringLiteral("sbxCardTitle"));
    pbCalHint_ = new QLabel();
    pbCalHint_->setObjectName(QStringLiteral("sbxMuted"));
    pbCalHint_->setWordWrap(true);
    calLayout->addWidget(pbCalHdr_);
    calLayout->addWidget(pbCalHint_);

    auto* calGrid = new QGridLayout();
    calGrid->setColumnStretch(1, 1);
    calGrid->setColumnStretch(3, 1);
    pbCalColCh_ = new QLabel();
    pbCalColCh_->setObjectName(QStringLiteral("sbxMuted"));
    pbCalColGain_ = new QLabel();
    pbCalColGain_->setObjectName(QStringLiteral("sbxMuted"));
    pbCalColDelay_ = new QLabel();
    pbCalColDelay_->setObjectName(QStringLiteral("sbxMuted"));
    calGrid->addWidget(pbCalColCh_, 0, 0);
    calGrid->addWidget(pbCalColGain_, 0, 1, 1, 2);
    calGrid->addWidget(pbCalColDelay_, 0, 3, 1, 2);

    for (int i = 0; i < 6; ++i) {
        pbCalChLabels_[i] = new QLabel();
        pbCalGainSliders_[i] = new QSlider(Qt::Horizontal);
        pbCalGainSliders_[i]->setRange(-24, 24);
        pbCalGainVals_[i] = new QLabel(QStringLiteral("0 dB"));
        pbCalGainVals_[i]->setObjectName(QStringLiteral("sbxValue"));
        pbCalGainVals_[i]->setMinimumWidth(52);
        connect(pbCalGainSliders_[i], &QSlider::valueChanged, this, [this, i](int db) {
            pbCalGainVals_[i]->setText(formatSignedDb(db));
            if (!syncing_) dispatchPair(QStringLiteral("SpkCalVolDb"), i, db);
        });

        pbCalDelaySliders_[i] = new QSlider(Qt::Horizontal);
        pbCalDelaySliders_[i]->setRange(0, 25);
        pbCalDelayVals_[i] = new QLabel(QStringLiteral("0 ms"));
        pbCalDelayVals_[i]->setObjectName(QStringLiteral("sbxValue"));
        pbCalDelayVals_[i]->setMinimumWidth(48);
        connect(pbCalDelaySliders_[i], &QSlider::valueChanged, this, [this, i](int ms) {
            pbCalDelayVals_[i]->setText(QStringLiteral("%1 ms").arg(ms));
            if (!syncing_) dispatchPair(QStringLiteral("SpkCalDelayMs"), i, ms);
        });

        calGrid->addWidget(pbCalChLabels_[i], i + 1, 0);
        calGrid->addWidget(pbCalGainSliders_[i], i + 1, 1);
        calGrid->addWidget(pbCalGainVals_[i], i + 1, 2);
        calGrid->addWidget(pbCalDelaySliders_[i], i + 1, 3);
        calGrid->addWidget(pbCalDelayVals_[i], i + 1, 4);
    }
    calLayout->addLayout(calGrid);
    root->addWidget(calCard);
    root->addStretch(1);
    return wrapScrollPage(page);
}

QWidget* MainWindow::buildRecordingTab() {
    auto* page = new QWidget();
    page->setObjectName(QStringLiteral("sbxPageContent"));
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(16, 16, 16, 18);
    root->setSpacing(12);

    auto* hero = makeCard(true);
    auto* hRow = new QHBoxLayout(hero);
    hRow->setContentsMargins(14, 12, 14, 12);
    auto* tCol = new QVBoxLayout();
    recTitle_ = new QLabel();
    recTitle_->setObjectName(QStringLiteral("sbxSectionTitle"));
    recDesc_ = new QLabel();
    recDesc_->setObjectName(QStringLiteral("sbxMuted"));
    recDesc_->setWordWrap(true);
    tCol->addWidget(recTitle_);
    tCol->addWidget(recDesc_);
    recMasterSw_ = new QCheckBox();
    connect(recMasterSw_, &QCheckBox::toggled, this, [this](bool on) {
        if (!syncing_) dispatchOp(QStringLiteral("InFxEnable"), on);
    });
    hRow->addLayout(tCol, 1);
    hRow->addWidget(recMasterSw_);
    root->addWidget(hero);

    recBanner_ = makeWarnBanner(root);

    auto* micCard = makeCard(false);
    auto* micLayout = new QVBoxLayout(micCard);
    micLayout->setContentsMargins(14, 12, 14, 12);
    micLayout->setSpacing(10);
    auto* mGrid = new QGridLayout();
    mGrid->setColumnStretch(0, 1);
    recSrcCombo_ = new QComboBox();
    recBoostCombo_ = new QComboBox();
    recCapSw_ = new QCheckBox();
    recLblSrc_ = addFormCombo(mGrid, 0, recSrcCombo_, QStringLiteral("InputSource"));
    recLblBoost_ = addFormCombo(mGrid, 1, recBoostCombo_, QStringLiteral("MicBoost"));
    recLblCapEn_ = addFormToggle(mGrid, 2, recCapSw_, QStringLiteral("CaptureMute"));
    micLayout->addLayout(mGrid);

    auto* vRow = new QHBoxLayout();
    recCapVolLbl_ = new QLabel();
    recCapVolLbl_->setMinimumWidth(160);
    recCapVolSlider_ = new QSlider(Qt::Horizontal);
    recCapVolSlider_->setRange(0, 99);
    recCapVolVal_ = new QLabel(QStringLiteral("80"));
    recCapVolVal_->setObjectName(QStringLiteral("sbxValue"));
    recCapVolVal_->setMinimumWidth(48);
    recCapVolVal_->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    connect(recCapVolSlider_, &QSlider::valueChanged, this, [this](int v) {
        recCapVolVal_->setText(QString::number(v));
        if (!syncing_) dispatchOp(QStringLiteral("CaptureVol"), v);
    });
    vRow->addWidget(recCapVolLbl_);
    vRow->addWidget(recCapVolSlider_, 1);
    vRow->addWidget(recCapVolVal_);
    micLayout->addLayout(vRow);
    root->addWidget(micCard);

    recNr_ = createFxCard(
        root, 0, 100, QStringLiteral("%"),
        [this](bool on) { dispatchOp(QStringLiteral("NrOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("NrLevel"), v); });
    recSvm_ = createFxCard(
        root, 0, 100, QStringLiteral("%"),
        [this](bool on) { dispatchOp(QStringLiteral("MicSvmOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("MicSvmLevel"), v); });
    recVf_ = createFxCard(
        root, 20, 180, QStringLiteral("deg"),
        [this](bool on) { dispatchOp(QStringLiteral("VoiceFocusOn"), on); },
        [this](int v) { dispatchOp(QStringLiteral("VoiceFocusAngle"), v); });

    auto* vfxCard = makeCard(false);
    auto* vfxLayout = new QVBoxLayout(vfxCard);
    vfxLayout->setContentsMargins(14, 12, 14, 12);
    vfxLayout->setSpacing(10);

    auto* aecRow = new QHBoxLayout();
    auto* aecCol = new QVBoxLayout();
    recAecLbl_ = new QLabel();
    recAecLbl_->setObjectName(QStringLiteral("sbxCardTitle"));
    recAecHint_ = new QLabel();
    recAecHint_->setObjectName(QStringLiteral("sbxMuted"));
    recAecHint_->setWordWrap(true);
    aecCol->addWidget(recAecLbl_);
    aecCol->addWidget(recAecHint_);
    recAecSw_ = new QCheckBox();
    connect(recAecSw_, &QCheckBox::toggled, this, [this](bool on) {
        if (!syncing_) dispatchOp(QStringLiteral("EchoCancelOn"), on);
    });
    aecRow->addLayout(aecCol, 1);
    aecRow->addWidget(recAecSw_);
    vfxLayout->addLayout(aecRow);

    auto* morphRow = new QHBoxLayout();
    recVoiceFxLbl_ = new QLabel();
    recVoiceFxLbl_->setObjectName(QStringLiteral("sbxCardTitle"));
    recVoiceFxCombo_ = new QComboBox();
    connect(recVoiceFxCombo_, &QComboBox::currentIndexChanged, this, [this](int idx) {
        if (!syncing_ && idx >= 0) dispatchOp(QStringLiteral("VoiceFxPreset"), idx);
    });
    morphRow->addWidget(recVoiceFxLbl_, 1);
    morphRow->addWidget(recVoiceFxCombo_);
    vfxLayout->addLayout(morphRow);

    root->addWidget(vfxCard);
    root->addStretch(1);
    return wrapScrollPage(page);
}

MainWindow::MixerRowRefs MainWindow::createMixerRow(
    QVBoxLayout* parent,
    const QString& muteOp,
    const QString& volOp) {
    MixerRowRefs r;
    r.rowWidget = new QWidget();
    auto* row = new QHBoxLayout(r.rowWidget);
    row->setContentsMargins(0, 0, 0, 0);
    row->setSpacing(10);
    r.label = new QLabel();
    r.label->setMinimumWidth(185);
    r.slider = new QSlider(Qt::Horizontal);
    r.slider->setRange(0, 99);
    r.value = new QLabel(QStringLiteral("90"));
    r.value->setObjectName(QStringLiteral("sbxValue"));
    r.value->setMinimumWidth(36);
    r.value->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
    r.unmute = new QCheckBox();

    connect(r.slider, &QSlider::valueChanged, this, [this, r, volOp](int v) {
        r.value->setText(QString::number(v));
        if (!syncing_) dispatchOp(volOp, v);
    });
    connect(r.unmute, &QCheckBox::toggled, this, [this, muteOp](bool on) {
        if (!syncing_) dispatchOp(muteOp, on);
    });

    row->addWidget(r.label);
    row->addWidget(r.slider, 1);
    row->addWidget(r.value);
    row->addWidget(r.unmute);
    parent->addWidget(r.rowWidget);
    return r;
}

QWidget* MainWindow::buildMixerTab() {
    auto* page = new QWidget();
    page->setObjectName(QStringLiteral("sbxPageContent"));
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(16, 16, 16, 18);
    root->setSpacing(12);

    auto* mixCard = makeCard(true);
    auto* mixLayout = new QVBoxLayout(mixCard);
    mixLayout->setContentsMargins(14, 12, 14, 12);
    mixLayout->setSpacing(8);
    mixHdr_ = new QLabel();
    mixHdr_->setObjectName(QStringLiteral("sbxSectionTitle"));
    mixLayout->addWidget(mixHdr_);

    mixFront_ = createMixerRow(mixLayout, QStringLiteral("FrontMute"), QStringLiteral("FrontVol"));
    mixSurround_ = createMixerRow(mixLayout, QStringLiteral("SurroundChMute"), QStringLiteral("SurroundChVol"));
    mixSide_ = createMixerRow(mixLayout, QStringLiteral("SideMute"), QStringLiteral("SideVol"));
    mixCenter_ = createMixerRow(mixLayout, QStringLiteral("CenterMute"), QStringLiteral("CenterVol"));
    mixLfe_ = createMixerRow(mixLayout, QStringLiteral("LfeMute"), QStringLiteral("LfeVol"));
    mixWuh_ = createMixerRow(mixLayout, QStringLiteral("WuhMute"), QStringLiteral("WuhVol"));
    root->addWidget(mixCard);

    auto* diagCard = makeCard(false);
    auto* diagLayout = new QVBoxLayout(diagCard);
    diagLayout->setContentsMargins(14, 12, 14, 12);
    diagLayout->setSpacing(8);
    auto* dTop = new QHBoxLayout();
    diagHdr_ = new QLabel();
    diagHdr_->setObjectName(QStringLiteral("sbxCardTitle"));
    diagRescanBtn_ = new QPushButton();
    diagRescanBtn_->setProperty("sbxChip", true);
    connect(diagRescanBtn_, &QPushButton::clicked, this, [this]() { rescanHardware(); });
    dTop->addWidget(diagHdr_, 1);
    dTop->addWidget(diagRescanBtn_);
    diagLayout->addLayout(dTop);

    diagListHost_ = new QWidget();
    diagListLayout_ = new QVBoxLayout(diagListHost_);
    diagListLayout_->setContentsMargins(0, 0, 0, 0);
    diagListLayout_->setSpacing(8);
    diagLayout->addWidget(diagListHost_);
    root->addWidget(diagCard);

    auto* rawCard = makeCard(false);
    auto* rawLayout = new QVBoxLayout(rawCard);
    rawLayout->setContentsMargins(14, 12, 14, 12);
    rawLayout->setSpacing(8);
    auto* rTop = new QHBoxLayout();
    rawHdr_ = new QLabel();
    rawHdr_->setObjectName(QStringLiteral("sbxCardTitle"));
    rawReloadBtn_ = new QPushButton();
    rawReloadBtn_->setProperty("sbxChip", true);
    connect(rawReloadBtn_, &QPushButton::clicked, this, [this]() {
        refreshDiagnosticsAndRaw(lastPayload_.value(QStringLiteral("state")).toObject());
    });
    rTop->addWidget(rawHdr_, 1);
    rTop->addWidget(rawReloadBtn_);
    rawLayout->addLayout(rTop);

    rawListHost_ = new QWidget();
    rawListLayout_ = new QVBoxLayout(rawListHost_);
    rawListLayout_->setContentsMargins(0, 0, 0, 0);
    rawListLayout_->setSpacing(4);
    rawLayout->addWidget(rawListHost_);
    root->addWidget(rawCard);

    root->addStretch(1);
    return wrapScrollPage(page);
}

QWidget* MainWindow::buildAboutTab() {
    auto* page = new QWidget();
    page->setObjectName(QStringLiteral("sbxPageContent"));
    auto* root = new QVBoxLayout(page);
    root->setContentsMargins(16, 16, 16, 18);
    root->setSpacing(12);

    const QJsonObject appInfo = CoreBridge::appInfo();
    const QString version = appInfo.value(QStringLiteral("version")).toString(QStringLiteral("0.6.1"));
    const QString repoUrl = appInfo.value(QStringLiteral("repo_url"))
                                .toString(QStringLiteral("https://github.com/termitll/sbx-command"));

    auto* aboutCard = makeCard(true);
    auto* aboutLayout = new QVBoxLayout(aboutCard);
    aboutLayout->setContentsMargins(16, 14, 16, 14);
    aboutLayout->setSpacing(8);
    aboutTitle_ = new QLabel();
    aboutTitle_->setObjectName(QStringLiteral("sbxSectionTitle"));
    aboutDesc_ = new QLabel();
    aboutDesc_->setObjectName(QStringLiteral("sbxMuted"));
    aboutDesc_->setWordWrap(true);
    aboutLayout->addWidget(aboutTitle_);
    aboutLayout->addWidget(aboutDesc_);

    auto* grid = new QGridLayout();
    grid->setHorizontalSpacing(20);
    grid->setVerticalSpacing(6);
    grid->setColumnStretch(1, 1);

    aboutVerKey_ = new QLabel();
    aboutVerVal_ = new QLabel(QStringLiteral("v%1").arg(version));
    aboutVerVal_->setSizePolicy(QSizePolicy::Maximum, QSizePolicy::Preferred);
    aboutFeKey_ = new QLabel();
    aboutFeVal_ = new QLabel(QStringLiteral("KDE Plasma 6 / Qt 6 (sbx-command-kde)"));
    aboutFeVal_->setObjectName(QStringLiteral("sbxMuted"));
    aboutLicKey_ = new QLabel();
    aboutLicVal_ = new QLabel(QStringLiteral("GPL-2.0-or-later"));
    aboutLicVal_->setObjectName(QStringLiteral("sbxMuted"));
    aboutRepoKey_ = new QLabel();
    aboutRepoLink_ = new QLabel(
        QStringLiteral("<a href=\"%1\">%1</a>").arg(repoUrl.toHtmlEscaped()));
    aboutRepoLink_->setTextFormat(Qt::RichText);
    aboutRepoLink_->setTextInteractionFlags(Qt::TextBrowserInteraction);
    aboutRepoLink_->setOpenExternalLinks(true);

    grid->addWidget(aboutVerKey_, 0, 0);
    grid->addWidget(aboutVerVal_, 0, 1, Qt::AlignLeft);
    grid->addWidget(aboutFeKey_, 1, 0);
    grid->addWidget(aboutFeVal_, 1, 1);
    grid->addWidget(aboutLicKey_, 2, 0);
    grid->addWidget(aboutLicVal_, 2, 1);
    grid->addWidget(aboutRepoKey_, 3, 0);
    grid->addWidget(aboutRepoLink_, 3, 1);
    aboutLayout->addLayout(grid);
    root->addWidget(aboutCard);

    auto* logsCard = makeCard(false);
    auto* logsLayout = new QVBoxLayout(logsCard);
    logsLayout->setContentsMargins(16, 14, 16, 14);
    logsLayout->setSpacing(10);
    logsTitle_ = new QLabel();
    logsTitle_->setObjectName(QStringLiteral("sbxCardTitle"));
    logsDesc_ = new QLabel();
    logsDesc_->setObjectName(QStringLiteral("sbxMuted"));
    logsDesc_->setWordWrap(true);
    logsLayout->addWidget(logsTitle_);
    logsLayout->addWidget(logsDesc_);

    auto* btnRow = new QHBoxLayout();
    btnRow->setSpacing(8);
    logsCollectBtn_ = new QPushButton();
    logsCollectBtn_->setObjectName(QStringLiteral("sbxAccentBtn"));
    logsSaveBtn_ = new QPushButton();
    logsSaveBtn_->setProperty("sbxChip", true);
    logsSaveBtn_->setEnabled(false);
    logsCopyBtn_ = new QPushButton();
    logsCopyBtn_->setProperty("sbxChip", true);
    logsCopyBtn_->setEnabled(false);
    btnRow->addWidget(logsCollectBtn_);
    btnRow->addWidget(logsSaveBtn_);
    btnRow->addWidget(logsCopyBtn_);
    btnRow->addStretch(1);
    logsLayout->addLayout(btnRow);

    logsStatusLbl_ = new QLabel();
    logsStatusLbl_->setObjectName(QStringLiteral("sbxMuted"));
    logsStatusLbl_->setWordWrap(true);
    logsLayout->addWidget(logsStatusLbl_);

    logsView_ = new QPlainTextEdit();
    logsView_->setObjectName(QStringLiteral("sbxLogView"));
    logsView_->setReadOnly(true);
    logsView_->setMinimumHeight(280);
    logsLayout->addWidget(logsView_, 1);

    connect(logsCollectBtn_, &QPushButton::clicked, this, [this]() {
        startLogCollection();
    });
    connect(logsCopyBtn_, &QPushButton::clicked, this, [this]() {
        if (logsReport_.isEmpty()) return;
        if (QClipboard* cb = QGuiApplication::clipboard()) {
            cb->setText(logsReport_);
            logStatusKind_ = QStringLiteral("copied");
            updateLogStatusLabel();
        }
    });
    connect(logsSaveBtn_, &QPushButton::clicked, this, [this]() {
        if (logsReport_.isEmpty()) return;
        const QString defName = logsSuggestedName_.isEmpty()
                                    ? QStringLiteral("sbx-command-logs.txt")
                                    : logsSuggestedName_;
        const QString path = QFileDialog::getSaveFileName(
            this,
            tStr("logs_save_btn"),
            defName,
            QStringLiteral("Text Logs (*.txt *.log);;All Files (*)"));
        if (path.isEmpty()) return;
        const OpOutcome out = CoreBridge::saveLogFile(path, logsReport_);
        if (out.ok) {
            logStatusKind_ = QStringLiteral("saved");
            logStatusErr_.clear();
        } else {
            logStatusKind_ = QStringLiteral("failed");
            logStatusErr_ = out.error;
        }
        updateLogStatusLabel();
    });

    root->addWidget(logsCard, 1);
    return wrapScrollPage(page);
}

QString MainWindow::tStr(const char* key) const {
    return i18n_.value(QString::fromLatin1(key)).toString();
}

QStringList MainWindow::tList(const char* key) const {
    QStringList list;
    const QJsonArray arr = i18n_.value(QString::fromLatin1(key)).toArray();
    for (const QJsonValue& v : arr) {
        list.append(v.toString());
    }
    return list;
}

void MainWindow::setComboItems(QComboBox* box, const QStringList& items, int selectedIdx) {
    // Prevent `clear()` / `addItems()` from emitting `currentIndexChanged` back into ALSA.
    QSignalBlocker blocker(box);
    box->clear();
    box->addItems(items);
    if (selectedIdx >= 0 && selectedIdx < items.size()) {
        box->setCurrentIndex(selectedIdx);
    }
}

void MainWindow::finishDispatch(const OpOutcome& out) {
    statusBadge_->setText(out.ok ? tStr("status_applied")
                                 : QStringLiteral("Error: ") + out.error);
    syncUi();
}

void MainWindow::dispatchOp(const QString& opName, const QJsonValue& value) {
    finishDispatch(core_.applyOp(opName, value));
}

void MainWindow::dispatchUnitOp(const QString& opName) {
    finishDispatch(core_.applyUnitOp(opName));
}

void MainWindow::dispatchPair(const QString& opName, int index, qint64 value) {
    finishDispatch(core_.applyOpPair(opName, index, value));
}

void MainWindow::updateLogStatusLabel() {
    if (!logsStatusLbl_) return;
    if (logStatusKind_ == QLatin1String("collecting")) {
        logsStatusLbl_->setText(tStr("logs_status_collecting"));
    } else if (logStatusKind_ == QLatin1String("ready")) {
        logsStatusLbl_->setText(tStr("logs_status_ready"));
    } else if (logStatusKind_ == QLatin1String("copied")) {
        logsStatusLbl_->setText(tStr("logs_status_copied"));
    } else if (logStatusKind_ == QLatin1String("saved")) {
        logsStatusLbl_->setText(tStr("logs_status_saved"));
    } else if (logStatusKind_ == QLatin1String("failed")) {
        logsStatusLbl_->setText(QStringLiteral("Error: ") + logStatusErr_);
    } else {
        logsStatusLbl_->setText(tStr("logs_status_empty"));
    }
}

void MainWindow::startLogCollection() {
    if (logThread_ && logThread_->isRunning()) {
        return;
    }
    logStatusKind_ = QStringLiteral("collecting");
    logStatusErr_.clear();
    updateLogStatusLabel();
    if (logsCollectBtn_) logsCollectBtn_->setEnabled(false);

    const QString lang = langCode_;
    QPointer<MainWindow> self(this);
    logThread_ = QThread::create([this, self, lang]() {
        const QJsonObject payload =
            core_.collectLogs(lang, QStringLiteral("KDE Plasma 6 / Qt 6 (sbx-command-kde)"));
        QMetaObject::invokeMethod(
            qApp,
            [self, payload]() {
                if (!self) return;
                if (payload.value(QStringLiteral("ok")).toBool(false)) {
                    self->logsReport_ = payload.value(QStringLiteral("report")).toString();
                    self->logsSuggestedName_ =
                        payload.value(QStringLiteral("suggested_filename")).toString();
                    if (self->logsView_) {
                        self->logsView_->setPlainText(self->logsReport_);
                    }
                    self->logStatusKind_ = QStringLiteral("ready");
                    self->logStatusErr_.clear();
                    if (self->logsSaveBtn_) self->logsSaveBtn_->setEnabled(true);
                    if (self->logsCopyBtn_) self->logsCopyBtn_->setEnabled(true);
                } else {
                    self->logStatusKind_ = QStringLiteral("failed");
                    self->logStatusErr_ = payload.value(QStringLiteral("error")).toString();
                }
                if (self->logsCollectBtn_) self->logsCollectBtn_->setEnabled(true);
                self->updateLogStatusLabel();
            },
            Qt::QueuedConnection);
    });
    connect(logThread_, &QThread::finished, logThread_, &QObject::deleteLater);
    logThread_->start();
}

QSlider* MainWindow::makeLedRgbSlider(
    QGridLayout* grid, int row, const QString& channelLabel) {
    auto* lbl = new QLabel(channelLabel);
    lbl->setMinimumWidth(24);
    auto* slider = new QSlider(Qt::Horizontal);
    slider->setRange(0, 255);
    grid->addWidget(lbl, row, 0);
    grid->addWidget(slider, row, 1);
    connect(slider, &QSlider::valueChanged, this, [this]() {
        if (pbLedRSlider_ && pbLedGSlider_ && pbLedBSlider_ && pbLedHexVal_) {
            pbLedHexVal_->setText(
                QStringLiteral("#%1%2%3")
                    .arg(pbLedRSlider_->value(), 2, 16, QLatin1Char('0'))
                    .arg(pbLedGSlider_->value(), 2, 16, QLatin1Char('0'))
                    .arg(pbLedBSlider_->value(), 2, 16, QLatin1Char('0'))
                    .toUpper());
        }
        if (!syncing_) {
            sendLedColor();
        }
    });
    return slider;
}

void MainWindow::sendLedColor() {
    if (!pbLedRSlider_ || !pbLedGSlider_ || !pbLedBSlider_) {
        return;
    }
    QJsonArray arr;
    arr.append(pbLedRSlider_->value());
    arr.append(pbLedGSlider_->value());
    arr.append(pbLedBSlider_->value());
    dispatchOp(QStringLiteral("LedStripColor"), arr);
}

void MainWindow::rescanHardware() {
    core_.rescan();
    statusBadge_->setText(tStr("status_rescanned"));
    syncUi();
}

bool MainWindow::detectSystemDark() const {
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    if (const auto* hints = QGuiApplication::styleHints()) {
        if (hints->colorScheme() == Qt::ColorScheme::Dark) return true;
        if (hints->colorScheme() == Qt::ColorScheme::Light) return false;
    }
#endif
    return systemPalette_.color(QPalette::Window).lightness() < 128;
}

void MainWindow::applyTheme(const QString& themePref) {
    themePref_ = themePref;
    if (themePref_ == QLatin1String("Dark")) {
        isDark_ = true;
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
        if (auto* hints = QGuiApplication::styleHints()) hints->setColorScheme(Qt::ColorScheme::Dark);
#endif
        qApp->setPalette(buildThemePalette(true));
    } else if (themePref_ == QLatin1String("Light")) {
        isDark_ = false;
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
        if (auto* hints = QGuiApplication::styleHints()) hints->setColorScheme(Qt::ColorScheme::Light);
#endif
        qApp->setPalette(buildThemePalette(false));
    } else {
        // Restore the initial Plasma/Desktop palette so "System" tracks KDE Breeze theme switches.
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
        if (auto* hints = QGuiApplication::styleHints()) hints->unsetColorScheme();
#endif
        qApp->setPalette(systemPalette_);
        isDark_ = detectSystemDark();
    }

    setStyleSheet(buildWindowStyleSheet(isDark_));
    syncUi();
}

void MainWindow::applyLang(const QString& langPref) {
    // Keep user preference (`"System"` or explicit code) separate from the resolved runtime locale `langCode_`.
    QString normalized = CoreBridge::normalizeLangCode(langPref);
    langPref_ = normalized.isEmpty() ? QStringLiteral("System") : normalized;
    langCode_ = CoreBridge::resolveLangCode(langPref_);
    i18n_ = core_.i18n(langCode_);
    lastPayload_ = core_.statePayload();
    const QJsonObject s = lastPayload_.value(QStringLiteral("state")).toObject();

    {
        QSignalBlocker bLang(langCombo_);
        if (langCombo_->count() > 0 && !langCodes_.isEmpty() &&
            langCodes_.at(0) == QLatin1String("System")) {
            langCombo_->setItemText(0, tStr("lang_system"));
        }
        const int langIdx = langCodes_.indexOf(langPref_);
        if (langIdx >= 0) {
            langCombo_->setCurrentIndex(langIdx);
        }
    }

    const QString modelTitle =
        s.value(QStringLiteral("model_title")).toString(QStringLiteral("Sound Blaster"));
    setWindowTitle(QStringLiteral("%1 — %2 (KDE Plasma 6)").arg(tStr("app_title"), modelTitle));
    hdrTitle_->setText(tStr("app_title"));
    hdrSubtitle_->setText(tStr("app_subtitle"));
    statusBadge_->setText(tStr("status_ready"));
    statusBadge_->setStyleSheet(badgeStyle(QStringLiteral("Info"), isDark_));

    themeLbl_->setText(tStr("theme_label"));
    int tIdx = (themePref_ == QLatin1String("Dark")) ? 1 : (themePref_ == QLatin1String("Light") ? 2 : 0);
    setComboItems(themeCombo_, {tStr("theme_system"), tStr("theme_dark"), tStr("theme_light")}, tIdx);
    langLbl_->setText(tStr("lang_label"));

    const std::array<const char*, 6> navKeys = {
        "nav_sbx", "nav_eq", "nav_playback", "nav_recording", "nav_mixer", "nav_about"};
    for (int i = 0; i < 6; ++i) {
        navButtons_[i]->setText(QStringLiteral("  ") + tStr(navKeys[i]));
    }

    spkQuickBtn_->setText(tStr("footer_speakers"));
    hpQuickBtn_->setText(tStr("footer_headphones"));
    footerDirectLbl_->setText(tStr("footer_direct_mode"));
    footerMasterLbl_->setText(tStr("footer_master"));
    syncBtn_->setText(tStr("footer_sync"));

    // SBX tab
    sbxTitle_->setText(tStr("sbx_title"));
    sbxDesc_->setText(tStr("sbx_desc"));
    sbxMasterSw_->setText(tStr("sbx_engine_toggle"));
    sbxBanner_->setText(tStr("sbx_no_hw_banner"));
    profHdr_->setText(tStr("sbx_profiles"));
    profNameEdit_->setPlaceholderText(tStr("sbx_profile_placeholder"));
    profSaveBtn_->setText(tStr("sbx_save_profile"));
    sbxSurround_.title->setText(tStr("fx_surround"));
    sbxSurround_.desc->setText(tStr("fx_surround_desc"));
    sbxCrystalizer_.title->setText(tStr("fx_crystalizer"));
    sbxCrystalizer_.desc->setText(tStr("fx_crystalizer_desc"));
    sbxXBass_.title->setText(tStr("fx_xbass"));
    sbxXBass_.desc->setText(tStr("fx_xbass_desc"));
    xoverLbl_->setText(tStr("fx_xbass_xover"));
    sbxSmartVol_.title->setText(tStr("fx_smart_vol"));
    sbxSmartVol_.desc->setText(tStr("fx_smart_vol_desc"));
    smartModeLbl_->setText(tStr("fx_smart_vol_mode"));
    setComboItems(smartModeCombo_, tList("smart_vol_modes"), s.value(QStringLiteral("smart_vol_mode")).toInt());
    sbxDialog_.title->setText(tStr("fx_dialog_plus"));
    sbxDialog_.desc->setText(tStr("fx_dialog_plus_desc"));
    refreshProfiles();

    // EQ tab
    eqTitle_->setText(tStr("eq_title"));
    eqDesc_->setText(tStr("eq_desc"));
    eqBanner_->setText(tStr("eq_no_hw_banner"));
    eqResetBtn_->setText(tStr("eq_reset_flat"));
    eqPreampLbl_->setText(tStr("eq_preamp"));
    setComboItems(eqPresetCombo_, tList("eq_presets"), s.value(QStringLiteral("eq_preset")).toInt());

    // Playback tab
    pbHdr_->setText(tStr("pb_title"));
    pbLblOutput_->setText(tStr("pb_active_output"));
    pbLblAutoDetect_->setText(tStr("pb_auto_detect"));
    pbLblDirect_->setText(tStr("pb_direct_mode"));
    pbLblHpGain_->setText(tStr("pb_hp_gain"));
    pbLblFilter_->setText(tStr("pb_dac_filter"));
    pbDacHint_->setText(tStr("pb_dac_missing"));
    pbTestBtn_->setText(tStr("pb_test_btn"));

    pbLedHdr_->setText(tStr("pb_led_title"));
    pbLedHint_->setText(tStr("pb_led_hint"));
    pbLedCountLbl_->setText(tStr("pb_led_count"));
    pbLedColorLbl_->setText(tStr("pb_led_color"));
    const QStringList ledPresets = tList("pb_led_presets");
    for (int i = 0; i < 6 && i < ledPresets.size(); ++i) {
        if (pbLedPresetBtns_[static_cast<size_t>(i)]) {
            pbLedPresetBtns_[static_cast<size_t>(i)]->setText(ledPresets.at(i));
        }
    }
    setComboItems(pbOutputCombo_, tList("output_targets"), s.value(QStringLiteral("output_target")).toInt());
    setComboItems(pbHpGainCombo_, tList("hp_gains"), s.value(QStringLiteral("headphone_gain")).toInt());
    setComboItems(pbFilterCombo_, tList("dac_filters"), s.value(QStringLiteral("sound_filter")).toInt());

    QStringList spkCfgs;
    for (const QJsonValue& v : lastPayload_.value(QStringLiteral("speaker_configs")).toArray()) {
        spkCfgs.append(v.toString());
    }
    setComboItems(pbSpkCfgCombo_, spkCfgs, s.value(QStringLiteral("speaker_cfg")).toInt());

    pbSpkHdr_->setText(tStr("pb_spk_title"));
    pbLblSpkCfg_->setText(tStr("pb_spk_cfg"));
    pbLblFullFront_->setText(tStr("pb_full_front"));
    pbLblFullRear_->setText(tStr("pb_full_rear"));
    pbLblBassRedir_->setText(tStr("pb_bass_redir"));
    pbBassXoverLbl_->setText(tStr("pb_bass_xover"));
    pbSubGainLbl_->setText(tStr("pb_sub_gain"));
    pbCalHdr_->setText(tStr("pb_cal_title"));
    pbCalColCh_->setText(tStr("pb_cal_ch"));
    pbCalColGain_->setText(tStr("pb_cal_gain"));
    pbCalColDelay_->setText(tStr("pb_cal_delay"));
    const QStringList chNames = tList("pb_cal_channels");
    for (int i = 0; i < 6 && i < chNames.size(); ++i) {
        pbCalChLabels_[i]->setText(chNames.at(i));
    }

    // Recording tab
    recTitle_->setText(tStr("rec_title"));
    recDesc_->setText(tStr("rec_desc"));
    recMasterSw_->setText(tStr("rec_crystalvoice"));
    recLblSrc_->setText(tStr("rec_input_src"));
    recLblBoost_->setText(tStr("rec_mic_boost"));
    recLblCapEn_->setText(tStr("rec_capture_en"));
    recCapVolLbl_->setText(tStr("rec_capture_vol"));
    const QJsonObject recCaps = s.value(QStringLiteral("caps")).toObject();
    const int inputCount = recCaps.value(QStringLiteral("has_front_mic")).toBool() ? 3 : 2;
    const QStringList activeInputs = tList("input_sources").mid(0, inputCount);
    const int curInput =
        std::min(s.value(QStringLiteral("input_source")).toInt(), std::max(0, static_cast<int>(activeInputs.size()) - 1));
    setComboItems(recSrcCombo_, activeInputs, curInput);

    QStringList boostItems;
    for (const QJsonValue& v : lastPayload_.value(QStringLiteral("mic_boost_steps")).toArray()) {
        boostItems.append(v.toString());
    }
    setComboItems(recBoostCombo_, boostItems, s.value(QStringLiteral("mic_boost")).toInt());

    recNr_.title->setText(tStr("rec_nr"));
    recNr_.desc->setText(tStr("rec_nr_desc"));
    recSvm_.title->setText(tStr("rec_svm"));
    recSvm_.desc->setText(tStr("rec_svm_desc"));
    recVf_.title->setText(tStr("rec_vf"));
    recVf_.desc->setText(tStr("rec_vf_desc"));
    recAecLbl_->setText(tStr("rec_aec"));

    QStringList vfxItems;
    for (const QJsonValue& v : lastPayload_.value(QStringLiteral("voicefx_presets")).toArray()) {
        vfxItems.append(v.toString());
    }
    setComboItems(recVoiceFxCombo_, vfxItems, s.value(QStringLiteral("voicefx_preset")).toInt());
    recVoiceFxLbl_->setText(tStr("rec_voicefx"));

    // Mixer tab
    mixHdr_->setText(tStr("mix_title"));
    mixFront_.label->setText(tStr("mix_front"));
    mixSurround_.label->setText(tStr("mix_surround"));
    mixSide_.label->setText(tStr("mix_side"));
    mixCenter_.label->setText(tStr("mix_center"));
    mixLfe_.label->setText(tStr("mix_lfe"));
    mixWuh_.label->setText(tStr("mix_wuh"));
    diagHdr_->setText(tStr("diag_title"));
    diagRescanBtn_->setText(tStr("diag_rescan"));
    rawHdr_->setText(tStr("raw_title"));
    rawReloadBtn_->setText(tStr("raw_reload"));

    // About & Log Collector tab
    aboutTitle_->setText(tStr("about_title"));
    aboutDesc_->setText(tStr("about_desc"));
    aboutVerKey_->setText(tStr("about_version"));
    aboutFeKey_->setText(tStr("about_frontend"));
    aboutLicKey_->setText(tStr("about_license"));
    aboutRepoKey_->setText(tStr("about_repo"));
    logsTitle_->setText(tStr("logs_title"));
    logsDesc_->setText(tStr("logs_desc"));
    logsCollectBtn_->setText(tStr("logs_collect_btn"));
    logsSaveBtn_->setText(tStr("logs_save_btn"));
    logsCopyBtn_->setText(tStr("logs_copy_btn"));
    updateLogStatusLabel();

    syncUi();
}

void MainWindow::refreshProfiles() {
    clearLayout(profGrid_);
    const QJsonArray arr = core_.profiles(langCode_);
    int idx = 0;
    for (const QJsonValue& v : arr) {
        QJsonObject entry = v.toObject();
        QString label = entry.value(QStringLiteral("localized_name")).toString();
        QJsonObject profObj = entry.value(QStringLiteral("profile")).toObject();
        auto* btn = new QPushButton(label);
        btn->setProperty("sbxChip", true);
        connect(btn, &QPushButton::clicked, this, [this, profObj, label]() {
            OpOutcome out = core_.applyProfile(profObj);
            statusBadge_->setText(out.ok ? QStringLiteral("%1: %2").arg(tStr("sbx_profile_active"), label)
                                         : QStringLiteral("Error: ") + out.error);
            syncUi();
        });
        profGrid_->addWidget(btn, idx / 3, idx % 3);
        ++idx;
    }
}

void MainWindow::refreshDiagnosticsAndRaw(const QJsonObject&) {
    clearLayout(diagListLayout_);
    const QJsonArray diags = core_.diagnostics(langCode_);
    for (const QJsonValue& v : diags) {
        QJsonObject item = v.toObject();
        QString st = item.value(QStringLiteral("status")).toString();
        QString tag = QStringLiteral("INFO");
        if (st == QLatin1String("Ok")) tag = QStringLiteral("OK");
        else if (st == QLatin1String("Warning")) tag = QStringLiteral("WARN");
        else if (st == QLatin1String("Error")) tag = QStringLiteral("ERR");

        auto* row = new QHBoxLayout();
        row->setSpacing(10);
        auto* badge = new QLabel(tag);
        badge->setMinimumWidth(52);
        badge->setAlignment(Qt::AlignCenter);
        badge->setStyleSheet(badgeStyle(st, isDark_));

        auto* col = new QVBoxLayout();
        col->setSpacing(1);
        auto* title = new QLabel(item.value(QStringLiteral("title")).toString());
        title->setTextFormat(Qt::PlainText);
        title->setObjectName(QStringLiteral("sbxCardTitle"));
        auto* detail = new QLabel(item.value(QStringLiteral("detail")).toString());
        detail->setTextFormat(Qt::PlainText);
        detail->setObjectName(QStringLiteral("sbxMuted"));
        detail->setWordWrap(true);
        col->addWidget(title);
        col->addWidget(detail);

        row->addWidget(badge, 0, Qt::AlignTop);
        row->addLayout(col, 1);
        diagListLayout_->addLayout(row);
    }

    clearLayout(rawListLayout_);
    const QJsonArray raws = core_.rawControls();
    for (const QJsonValue& v : raws) {
        QJsonObject item = v.toObject();
        auto* row = new QHBoxLayout();
        auto* name = new QLabel(item.value(QStringLiteral("name")).toString());
        name->setTextFormat(Qt::PlainText);
        auto* kind = new QLabel(item.value(QStringLiteral("kind")).toString());
        kind->setTextFormat(Qt::PlainText);
        kind->setObjectName(QStringLiteral("sbxMuted"));
        kind->setMinimumWidth(120);
        auto* val = new QLabel(item.value(QStringLiteral("summary")).toString());
        val->setTextFormat(Qt::PlainText);
        val->setObjectName(QStringLiteral("sbxValue"));
        val->setMinimumWidth(90);
        val->setAlignment(Qt::AlignRight | Qt::AlignVCenter);
        row->addWidget(name, 1);
        row->addWidget(kind);
        row->addWidget(val);
        rawListLayout_->addLayout(row);
    }
}

void MainWindow::redrawEqCurve() {
    if (!eqCurve_) return;
    std::array<int, 10> bands{};
    for (int i = 0; i < 10; ++i) {
        bands[i] = eqBandSliders_[i] ? eqBandSliders_[i]->value() : 0;
    }
    int preamp = eqPreampSlider_ ? eqPreampSlider_->value() : 0;
    bool eqOn = eqMasterSw_ && eqMasterSw_->isChecked();
    bool direct = pbDirectSw_ && pbDirectSw_->isChecked();

    QStringList labels;
    for (const QJsonValue& v : lastPayload_.value(QStringLiteral("eq_band_labels")).toArray()) {
        labels.append(v.toString());
    }
    eqCurve_->updateCurve(bands, preamp, eqOn && !direct, isDark_, labels);
}

void MainWindow::syncUi() {
    // Guard against feedback loops when updating Qt widgets from backend hardware state.
    syncing_ = true;
    lastPayload_ = core_.statePayload();
    const QJsonObject s = lastPayload_.value(QStringLiteral("state")).toObject();
    const QJsonObject caps = s.value(QStringLiteral("caps")).toObject();
    const QString driverFamily = s.value(QStringLiteral("driver_family")).toString();
    const QString cardModel = s.value(QStringLiteral("card_model")).toString();
    const QString modelTitle =
        s.value(QStringLiteral("model_title")).toString(QStringLiteral("Sound Blaster"));
    setWindowTitle(QStringLiteral("%1 — %2 (KDE Plasma 6)").arg(tStr("app_title"), modelTitle));
    brandTitle_->setText(modelTitle.toUpper());

    statusBadge_->setStyleSheet(badgeStyle(QStringLiteral("Info"), isDark_));

    aboutVerVal_->setStyleSheet(badgeStyle(QStringLiteral("Info"), isDark_));

    bool isDemo = s.value(QStringLiteral("is_demo")).toBool(true);
    if (isDemo) {
        modeBadge_->setText(tStr("badge_demo"));
        modeBadge_->setStyleSheet(badgeStyle(QStringLiteral("Info"), isDark_));
    } else {
        int cardIdx = s.value(QStringLiteral("card_index")).toInt(0);
        modeBadge_->setText(
            QStringLiteral("%1 (hw:%2)").arg(tStr("badge_live_prefix"), QString::number(cardIdx)));
        modeBadge_->setStyleSheet(badgeStyle(QStringLiteral("Ok"), isDark_));
    }
    const bool extOk = caps.value(QStringLiteral("has_eq_preamp")).toBool() &&
                       caps.value(QStringLiteral("has_direct_mode")).toBool();
    if (driverFamily == QLatin1String("RealtekHda")) {
        capBadge_->setText(tStr("cap_realtek"));
    } else if (driverFamily == QLatin1String("UsbAudio")) {
        capBadge_->setText(tStr("cap_usb"));
    } else if (cardModel == QLatin1String("Ae9") && !extOk) {
        capBadge_->setText(tStr("cap_ae9"));
    } else {
        capBadge_->setText(extOk ? tStr("cap_extended") : tStr("cap_stock"));
    }
    sidebarHwLbl_->setText(s.value(QStringLiteral("backend_label")).toString());

    const bool hasOutSel = caps.value(QStringLiteral("has_output_select")).toBool(true);
    const bool hasDirect = caps.value(QStringLiteral("has_direct_mode")).toBool();
    const bool hasSbx = caps.value(QStringLiteral("has_sbx_dsp")).toBool(true);
    const bool hasHwEq = caps.value(QStringLiteral("has_hardware_eq")).toBool(true);
    const bool hasAutoDetect = caps.value(QStringLiteral("has_hp_auto_detect")).toBool(true);
    const bool hasSpkCfg = caps.value(QStringLiteral("has_speaker_cfg")).toBool(true);
    const bool hasBassRedir = caps.value(QStringLiteral("has_bass_redirection")).toBool(true);
    const bool hasSide = caps.value(QStringLiteral("has_side_channel")).toBool(false);
    const bool hasCap = caps.value(QStringLiteral("has_capture")).toBool(true);
    const bool hasCv = caps.value(QStringLiteral("has_crystalvoice")).toBool(true);

    int outTarget = s.value(QStringLiteral("output_target")).toInt(1);
    spkQuickBtn_->setEnabled(hasOutSel);
    hpQuickBtn_->setEnabled(hasOutSel);
    spkQuickBtn_->setChecked(outTarget == 0);
    hpQuickBtn_->setChecked(outTarget != 0);
    footerDirectSw_->setEnabled(hasDirect);
    footerDirectSw_->setChecked(s.value(QStringLiteral("direct_mode")).toBool());
    bool masterUnmuted = s.value(QStringLiteral("master_unmuted")).toBool(true);
    int masterMax = std::max(1, s.value(QStringLiteral("master_vol_max")).toInt(99));
    int masterVol = s.value(QStringLiteral("master_vol")).toInt(90);
    int pct = lastPayload_.value(QStringLiteral("master_percent")).toInt(90);
    footerMasterSw_->setChecked(masterUnmuted);
    footerMasterSlider_->setRange(0, masterMax);
    footerMasterSlider_->setValue(masterVol);
    footerMasterVal_->setText(QStringLiteral("%1%").arg(pct));
    // Re-polish after toggling objectName so Qt reapplies the dynamic QSS warning rule.
    bool lowMasterWarn = !isDemo && (!masterUnmuted || pct <= 60);
    footerMasterVal_->setObjectName(lowMasterWarn ? QStringLiteral("sbxValueWarn") : QStringLiteral("sbxValue"));
    footerMasterVal_->setToolTip(lowMasterWarn ? tStr("footer_low_master_hint") : QString());
    footerMasterVal_->style()->unpolish(footerMasterVal_);
    footerMasterVal_->style()->polish(footerMasterVal_);

    // SBX tab
    sbxBanner_->setStyleSheet(bannerStyle(isDark_));
    sbxBanner_->setText(tStr("sbx_no_hw_banner"));
    sbxBanner_->setVisible(!hasSbx);
    sbxMasterSw_->setEnabled(hasSbx);
    for (QFrame* f : {sbxProfCard_, sbxSurround_.card, sbxCrystalizer_.card, sbxXBass_.card, sbxSmartVol_.card, sbxDialog_.card}) {
        if (f) f->setEnabled(hasSbx);
    }
    sbxMasterSw_->setChecked(s.value(QStringLiteral("out_fx_enabled")).toBool());
    sbxSurround_.toggle->setChecked(s.value(QStringLiteral("surround_on")).toBool());
    const int surrLvl = s.value(QStringLiteral("surround_level")).toInt();
    sbxSurround_.slider->setValue(surrLvl);
    sbxSurround_.value->setText(QStringLiteral("%1 %").arg(surrLvl));

    sbxCrystalizer_.toggle->setChecked(s.value(QStringLiteral("crystalizer_on")).toBool());
    const int crysLvl = s.value(QStringLiteral("crystalizer_level")).toInt();
    sbxCrystalizer_.slider->setValue(crysLvl);
    sbxCrystalizer_.value->setText(QStringLiteral("%1 %").arg(crysLvl));

    sbxXBass_.toggle->setChecked(s.value(QStringLiteral("xbass_on")).toBool());
    const int xbLvl = s.value(QStringLiteral("xbass_level")).toInt();
    sbxXBass_.slider->setValue(xbLvl);
    sbxXBass_.value->setText(QStringLiteral("%1 %").arg(xbLvl));
    const int xbXover = s.value(QStringLiteral("xbass_xover_step")).toInt(8);
    xoverSlider_->setValue(xbXover);
    xoverVal_->setText(QStringLiteral("%1 Hz").arg(xbXover * 10));

    sbxSmartVol_.toggle->setChecked(s.value(QStringLiteral("smart_vol_on")).toBool());
    const int smLvl = s.value(QStringLiteral("smart_vol_level")).toInt();
    sbxSmartVol_.slider->setValue(smLvl);
    sbxSmartVol_.value->setText(QStringLiteral("%1 %").arg(smLvl));
    smartModeCombo_->setCurrentIndex(s.value(QStringLiteral("smart_vol_mode")).toInt());

    sbxDialog_.toggle->setChecked(s.value(QStringLiteral("dialog_plus_on")).toBool());
    const int dlgLvl = s.value(QStringLiteral("dialog_plus_level")).toInt();
    sbxDialog_.slider->setValue(dlgLvl);
    sbxDialog_.value->setText(QStringLiteral("%1 %").arg(dlgLvl));

    // EQ tab
    const bool hasEqBands = caps.value(QStringLiteral("has_eq_bands")).toBool(hasHwEq);
    const bool hasEqPresets =
        caps.value(QStringLiteral("has_eq_preset")).toBool(hasHwEq) || hasEqBands;
    const bool eqActiveBands = hasHwEq && hasEqBands;
    eqBanner_->setStyleSheet(bannerStyle(isDark_));
    eqBanner_->setText(tStr("eq_no_hw_banner"));
    eqBanner_->setVisible(!hasHwEq);
    eqBandsBanner_->setStyleSheet(bannerStyle(isDark_));
    eqBandsBanner_->setText(tStr("eq_bands_missing"));
    eqBandsBanner_->setVisible(hasHwEq && !hasEqBands);
    eqMasterSw_->setEnabled(hasHwEq);
    eqPresetCombo_->setEnabled(hasHwEq && hasEqPresets);
    eqResetBtn_->setEnabled(hasHwEq && (hasEqPresets || hasEqBands));
    eqMasterSw_->setChecked(s.value(QStringLiteral("eq_on")).toBool());
    eqPresetCombo_->setCurrentIndex(std::clamp(s.value(QStringLiteral("eq_preset")).toInt(), 0, 9));
    bool hasPreamp = caps.value(QStringLiteral("has_eq_preamp")).toBool();
    eqPreampSlider_->setEnabled(eqActiveBands && hasPreamp);
    const int preampDb = s.value(QStringLiteral("eq_preamp_db")).toInt();
    eqPreampSlider_->setValue(preampDb);
    eqPreampVal_->setText(formatSignedDb(preampDb));
    eqPreampHint_->setVisible(eqActiveBands);
    eqPreampHint_->setText(hasPreamp ? tStr("eq_preamp_ok") : tStr("eq_preamp_missing"));

    const QJsonArray bandLabels = lastPayload_.value(QStringLiteral("eq_band_labels")).toArray();
    const QJsonArray bandsArr = s.value(QStringLiteral("eq_bands_db")).toArray();
    for (int i = 0; i < 10; ++i) {
        if (i < bandLabels.size()) eqBandLabels_[i]->setText(bandLabels.at(i).toString());
        int db = (i < bandsArr.size()) ? bandsArr.at(i).toInt() : 0;
        eqBandSliders_[i]->setEnabled(eqActiveBands);
        eqBandSliders_[i]->setValue(db);
        eqBandVals_[i]->setText(formatSignedDb(db));
    }

    // Playback tab
    pbOutputCombo_->setEnabled(hasOutSel);
    pbOutputCombo_->setCurrentIndex(outTarget);
    pbAutoDetectSw_->setEnabled(hasAutoDetect);
    pbAutoDetectSw_->setChecked(s.value(QStringLiteral("hp_auto_detect")).toBool());
    pbDirectSw_->setChecked(s.value(QStringLiteral("direct_mode")).toBool());
    pbDirectSw_->setEnabled(hasDirect);
    const bool hasHpGain = caps.value(QStringLiteral("has_hp_gain")).toBool(true);
    const bool hasSoundFilter = caps.value(QStringLiteral("has_sound_filter")).toBool(true);
    pbHpGainCombo_->setEnabled(hasHpGain);
    pbHpGainCombo_->setCurrentIndex(s.value(QStringLiteral("headphone_gain")).toInt());
    pbFilterCombo_->setEnabled(hasSoundFilter);
    pbFilterCombo_->setCurrentIndex(s.value(QStringLiteral("sound_filter")).toInt());
    pbDacHint_->setText(tStr("pb_dac_missing"));
    pbDacHint_->setVisible(hasSbx && !hasHpGain && !hasSoundFilter);

    const bool hasLed = caps.value(QStringLiteral("has_led_strip")).toBool(false);
    pbLedCard_->setVisible(hasLed);
    const int ledCount = std::clamp(s.value(QStringLiteral("led_strip_count")).toInt(20), 1, 100);
    pbLedCountSlider_->setValue(ledCount);
    pbLedCountVal_->setText(QStringLiteral("%1/100").arg(ledCount));
    const QJsonArray rgbArr = s.value(QStringLiteral("led_strip_rgb")).toArray();
    const int ledR = (rgbArr.size() >= 1) ? std::clamp(rgbArr.at(0).toInt(255), 0, 255) : 255;
    const int ledG = (rgbArr.size() >= 2) ? std::clamp(rgbArr.at(1).toInt(30), 0, 255) : 30;
    const int ledB = (rgbArr.size() >= 3) ? std::clamp(rgbArr.at(2).toInt(38), 0, 255) : 38;
    {
        QSignalBlocker bR(pbLedRSlider_), bG(pbLedGSlider_), bB(pbLedBSlider_);
        pbLedRSlider_->setValue(ledR);
        pbLedGSlider_->setValue(ledG);
        pbLedBSlider_->setValue(ledB);
    }
    pbLedHexVal_->setText(
        QStringLiteral("#%1%2%3")
            .arg(ledR, 2, 16, QLatin1Char('0'))
            .arg(ledG, 2, 16, QLatin1Char('0'))
            .arg(ledB, 2, 16, QLatin1Char('0'))
            .toUpper());

    QStringList spkOpts;
    for (const QJsonValue& v : s.value(QStringLiteral("speaker_cfg_options")).toArray()) {
        spkOpts.append(v.toString());
    }
    if (spkOpts.isEmpty()) {
        for (const QJsonValue& v : lastPayload_.value(QStringLiteral("speaker_configs")).toArray()) {
            spkOpts.append(v.toString());
        }
    }
    syncComboOptions(pbSpkCfgCombo_, spkOpts, s.value(QStringLiteral("speaker_cfg")).toInt());
    pbSpkCfgCombo_->setEnabled(hasSpkCfg && !s.value(QStringLiteral("speaker_cfg_options")).toArray().isEmpty());
    pbFullFrontSw_->setEnabled(hasBassRedir);
    pbFullFrontSw_->setChecked(s.value(QStringLiteral("full_range_front")).toBool());
    pbFullRearSw_->setEnabled(hasBassRedir);
    pbFullRearSw_->setChecked(s.value(QStringLiteral("full_range_rear")).toBool());
    pbBassRedirSw_->setEnabled(hasBassRedir);
    pbBassRedirSw_->setChecked(s.value(QStringLiteral("bass_redirection")).toBool());
    const int bxStep = s.value(QStringLiteral("bass_redirection_xover_step")).toInt(8);
    pbBassXoverSlider_->setEnabled(hasBassRedir);
    pbBassXoverSlider_->setValue(bxStep);
    pbBassXoverVal_->setText(QStringLiteral("%1 Hz").arg(bxStep * 10));
    bool hasSub = caps.value(QStringLiteral("has_sub_gain")).toBool();
    pbSubGainSlider_->setEnabled(hasSub);
    const int subDb = s.value(QStringLiteral("bass_redirection_sub_gain_db")).toInt();
    pbSubGainSlider_->setValue(subDb);
    pbSubGainVal_->setText(formatSignedDb(subDb));

    bool hasCal = caps.value(QStringLiteral("has_spk_calibration")).toBool();
    pbCalHint_->setText(hasCal ? tStr("pb_cal_ok") : tStr("pb_cal_missing"));
    const QJsonArray calVols = s.value(QStringLiteral("spk_cal_vol_db")).toArray();
    const QJsonArray calDelays = s.value(QStringLiteral("spk_cal_delay_ms")).toArray();
    for (int i = 0; i < 6; ++i) {
        pbCalGainSliders_[i]->setEnabled(hasCal);
        pbCalDelaySliders_[i]->setEnabled(hasCal);
        const int g = (i < calVols.size()) ? calVols.at(i).toInt() : 0;
        const int d = (i < calDelays.size()) ? calDelays.at(i).toInt() : 0;
        pbCalGainSliders_[i]->setValue(g);
        pbCalGainVals_[i]->setText(formatSignedDb(g));
        pbCalDelaySliders_[i]->setValue(d);
        pbCalDelayVals_[i]->setText(QStringLiteral("%1 ms").arg(d));
    }

    // Recording tab
    recBanner_->setStyleSheet(bannerStyle(isDark_));
    if (!hasCap) {
        recBanner_->setText(tStr("rec_ae9_disabled_banner"));
        recBanner_->setVisible(true);
    } else if (!hasCv) {
        recBanner_->setText(tStr("rec_no_cv_banner"));
        recBanner_->setVisible(true);
    } else {
        recBanner_->setVisible(false);
    }

    QStringList srcOpts;
    for (const QJsonValue& v : s.value(QStringLiteral("input_source_options")).toArray()) {
        srcOpts.append(v.toString());
    }
    if (srcOpts.isEmpty()) {
        const int inputCount = caps.value(QStringLiteral("has_front_mic")).toBool() ? 3 : 2;
        srcOpts = tList("input_sources").mid(0, inputCount);
    }
    const int curSrc =
        std::min(s.value(QStringLiteral("input_source")).toInt(), std::max(0, static_cast<int>(srcOpts.size()) - 1));
    syncComboOptions(recSrcCombo_, srcOpts, curSrc);
    recSrcCombo_->setEnabled(hasCap && !srcOpts.isEmpty());
    recBoostCombo_->setEnabled(hasCap && driverFamily != QLatin1String("UsbAudio"));
    recBoostCombo_->setCurrentIndex(s.value(QStringLiteral("mic_boost")).toInt());
    recCapSw_->setEnabled(hasCap);
    recCapSw_->setChecked(s.value(QStringLiteral("capture_unmuted")).toBool(true));
    recCapVolSlider_->setEnabled(hasCap);
    recCapVolSlider_->setRange(0, std::max(1, s.value(QStringLiteral("capture_vol_max")).toInt(99)));
    const int capVol = s.value(QStringLiteral("capture_vol")).toInt(80);
    recCapVolSlider_->setValue(capVol);
    recCapVolVal_->setText(QString::number(capVol));

    recMasterSw_->setEnabled(hasCv);
    recMasterSw_->setChecked(s.value(QStringLiteral("in_fx_enabled")).toBool());
    recNr_.toggle->setEnabled(hasCv);
    recNr_.toggle->setChecked(s.value(QStringLiteral("nr_on")).toBool());
    recNr_.slider->setEnabled(hasCv && caps.value(QStringLiteral("has_nr_level")).toBool());
    const int nrLvl = s.value(QStringLiteral("nr_level")).toInt(50);
    recNr_.slider->setValue(nrLvl);
    recNr_.value->setText(QStringLiteral("%1 %").arg(nrLvl));

    recSvm_.toggle->setEnabled(hasCv);
    recSvm_.toggle->setChecked(s.value(QStringLiteral("mic_svm_on")).toBool());
    recSvm_.slider->setEnabled(hasCv);
    const int svmLvl = s.value(QStringLiteral("mic_svm_level")).toInt(74);
    recSvm_.slider->setValue(svmLvl);
    recSvm_.value->setText(QStringLiteral("%1 %").arg(svmLvl));

    recVf_.toggle->setEnabled(hasCv);
    recVf_.toggle->setChecked(s.value(QStringLiteral("voice_focus_on")).toBool());
    recVf_.slider->setEnabled(hasCv);
    const int vfAng = s.value(QStringLiteral("voice_focus_angle")).toInt(30);
    recVf_.slider->setValue(vfAng);
    recVf_.value->setText(QStringLiteral("%1 deg").arg(vfAng));

    bool hasAec = caps.value(QStringLiteral("has_echo_cancel")).toBool();
    recAecSw_->setEnabled(hasCv && hasAec);
    recAecSw_->setChecked(s.value(QStringLiteral("echo_cancel_on")).toBool());
    recAecHint_->setVisible(hasCv);
    recAecHint_->setText(hasAec ? tStr("rec_aec_ok") : tStr("rec_aec_disabled"));
    recVoiceFxCombo_->setEnabled(hasCv);
    recVoiceFxCombo_->setCurrentIndex(s.value(QStringLiteral("voicefx_preset")).toInt());

    // Mixer tab
    mixSide_.rowWidget->setVisible(hasSide);
    mixWuh_.rowWidget->setVisible(driverFamily == QLatin1String("Ca0132") && hasCap);
    auto syncMix = [](const MixerRowRefs& m, bool unmuted, int vol, int volMax) {
        m.slider->setRange(0, std::max(1, volMax));
        m.unmute->setChecked(unmuted);
        m.slider->setValue(vol);
        m.value->setText(QString::number(vol));
    };
    syncMix(mixFront_, s.value(QStringLiteral("front_unmuted")).toBool(true), s.value(QStringLiteral("front_vol")).toInt(90), s.value(QStringLiteral("front_vol_max")).toInt(99));
    syncMix(mixSurround_, s.value(QStringLiteral("surround_ch_unmuted")).toBool(true), s.value(QStringLiteral("surround_ch_vol")).toInt(90), s.value(QStringLiteral("surround_ch_vol_max")).toInt(99));
    syncMix(mixSide_, s.value(QStringLiteral("side_unmuted")).toBool(true), s.value(QStringLiteral("side_vol")).toInt(90), s.value(QStringLiteral("side_vol_max")).toInt(99));
    syncMix(mixCenter_, s.value(QStringLiteral("center_unmuted")).toBool(true), s.value(QStringLiteral("center_vol")).toInt(90), s.value(QStringLiteral("center_vol_max")).toInt(99));
    syncMix(mixLfe_, s.value(QStringLiteral("lfe_unmuted")).toBool(true), s.value(QStringLiteral("lfe_vol")).toInt(90), s.value(QStringLiteral("lfe_vol_max")).toInt(99));
    syncMix(mixWuh_, s.value(QStringLiteral("wuh_unmuted")).toBool(false), s.value(QStringLiteral("wuh_vol")).toInt(0), s.value(QStringLiteral("wuh_vol_max")).toInt(99));

    refreshDiagnosticsAndRaw(s);
    syncing_ = false;
    redrawEqCurve();
}
