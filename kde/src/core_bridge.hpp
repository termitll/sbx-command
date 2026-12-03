// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

/**
 * @file core_bridge.hpp
 * @brief Qt 6 RAII wrapper around the Rust `sbx_core` C FFI bridge.
 */

#pragma once

#include <QJsonArray>
#include <QJsonObject>
#include <QJsonValue>
#include <QString>

#include "sbx_core.h"

/** Result of a mutating backend operation returned across FFI. */
struct OpOutcome {
    /** `true` when the ALSA/simulator operation succeeded. */
    bool ok = false;
    /** Human-readable error explanation when `ok` is `false`. */
    QString error;
};

// Non-copyable RAII Qt wrapper around the opaque Rust `SbxCoreHandle`.
// All methods marshal UTF-8 JSON across the C ABI on the GUI thread.
/** Non-copyable RAII wrapper owning an `SbxCoreHandle*` and marshaling Qt JSON payloads. */
class CoreBridge {
public:
    /** Connects to `preferredCard` or launches demo simulator with `demoModel`. */
    CoreBridge(
        const QString& preferredCard,
        bool forceDemo,
        const QString& demoModel = QStringLiteral("ae7"));
    /** Releases the underlying Rust `SbxCoreHandle*` via `sbx_core_free()`. */
    ~CoreBridge();

    CoreBridge(const CoreBridge&) = delete;
    CoreBridge& operator=(const CoreBridge&) = delete;

    /** Re-scans ALSA hardware or resets simulated device state. */
    void rescan();

    /** Returns the full card state, capability matrix, and static UI option lists. */
    QJsonObject statePayload() const;
    /** Returns localized system diagnostic check entries for `lang`. */
    QJsonArray diagnostics(const QString& lang) const;
    /** Returns all raw ALSA kcontrol rows exposed by the active backend. */
    QJsonArray rawControls() const;
    /** Returns built-in + custom SBX profiles paired with localized display names. */
    QJsonArray profiles(const QString& lang) const;
    /** Returns the static UI localization dictionary for `lang`. */
    QJsonObject i18n(const QString& lang) const;

    /** Dispatches a single-argument `ControlOp` (for example `{"MasterVol": 90}`). */
    OpOutcome applyOp(const QString& opName, const QJsonValue& value);
    /** Dispatches a unit `ControlOp` variant (for example `"EqResetFlat"`). */
    OpOutcome applyUnitOp(const QString& opName);
    /** Dispatches a two-element `ControlOp` tuple (for example `{"EqBandDb": [idx, db]}`). */
    OpOutcome applyOpPair(const QString& opName, int index, qint64 value);
    /** Clamps RGB channels `[0..255]` and dispatches `ControlOp::LedStripColor`. */
    OpOutcome applyLedRgb(int r, int g, int b);
    /** Applies every SBX and EQ field from `profile`. */
    OpOutcome applyProfile(const QJsonObject& profile);
    /** Saves the active SBX + EQ state into `profiles.json` under `name`. */
    OpOutcome saveProfile(const QString& name) const;
    /** Collects a redacted diagnostic report bundle (safe to run off the UI thread when serialized carefully). */
    QJsonObject collectLogs(const QString& lang, const QString& frontend) const;
    /** Atomically writes `content` to `path` with `0600` permissions via `sbx_core`. */
    static OpOutcome saveLogFile(const QString& path, const QString& content);
    /** Returns `{version, repo_url}` from `sbx_core`. */
    static QJsonObject appInfo();

    /** Loads persisted `AppSettings` JSON (`theme`, `lang`). */
    static QJsonObject loadSettings();
    /** Saves `theme` and `lang` preferences atomically into `settings.json`. */
    static bool saveSettings(const QString& theme, const QString& lang);
    /** Returns supported UI language descriptors starting with `"System"` at index 0. */
    static QJsonArray supportedLanguages();
    /** Normalizes a CLI/locale language code into its `LangPreference` serde token. */
    static QString normalizeLangCode(const QString& input);
    /** Resolves `"System"` or a locale token into a concrete `Lang` serde code. */
    static QString resolveLangCode(const QString& pref);

private:
    /** Copies a Rust-allocated C string into a `QString` and immediately frees `ptr`. */
    static QString takeCString(char* ptr);
    /** Parses raw UTF-8 JSON expecting a root JSON object. */
    static QJsonObject parseObject(const QString& raw);
    /** Parses raw UTF-8 JSON expecting a root JSON array. */
    static QJsonArray parseArray(const QString& raw);
    /** Parses `{ok, error}` operation responses into [`OpOutcome`]. */
    static OpOutcome parseOutcome(const QString& raw);

    SbxCoreHandle* handle_ = nullptr;
};
