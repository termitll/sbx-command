#pragma once

#include <QJsonArray>
#include <QJsonObject>
#include <QJsonValue>
#include <QString>

#include "sbx_core.h"

struct OpOutcome {
    bool ok = false;
    QString error;
};

// Non-copyable RAII Qt wrapper around the opaque Rust `SbxCoreHandle`.
// All methods marshal UTF-8 JSON across the C ABI on the GUI thread.
class CoreBridge {
public:
    CoreBridge(
        const QString& preferredCard,
        bool forceDemo,
        const QString& demoModel = QStringLiteral("ae7"));
    ~CoreBridge();

    CoreBridge(const CoreBridge&) = delete;
    CoreBridge& operator=(const CoreBridge&) = delete;

    void rescan();

    QJsonObject statePayload() const;
    QJsonArray diagnostics(const QString& lang) const;
    QJsonArray rawControls() const;
    QJsonArray profiles(const QString& lang) const;
    QJsonObject i18n(const QString& lang) const;

    OpOutcome applyOp(const QString& opName, const QJsonValue& value);
    OpOutcome applyOpPair(const QString& opName, int index, qint64 value);
    OpOutcome applyLedRgb(int r, int g, int b);
    OpOutcome applyProfile(const QJsonObject& profile);
    OpOutcome saveProfile(const QString& name) const;

    static QJsonObject loadSettings();
    static bool saveSettings(const QString& theme, const QString& lang);
    static QJsonArray supportedLanguages();
    static QString normalizeLangCode(const QString& input);
    static QString resolveLangCode(const QString& pref);

private:
    static QString takeCString(char* ptr);
    static QJsonObject parseObject(const QString& raw);
    static QJsonArray parseArray(const QString& raw);
    static OpOutcome parseOutcome(const QString& raw);

    SbxCoreHandle* handle_ = nullptr;
};
