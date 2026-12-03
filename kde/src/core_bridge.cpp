// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

/**
 * @file core_bridge.cpp
 * @brief Implementation of the Qt 6 JSON/FFI wrapper (`CoreBridge`).
 */

#include "core_bridge.hpp"

#include <QByteArray>
#include <QJsonDocument>

CoreBridge::CoreBridge(const QString& preferredCard, bool forceDemo, const QString& demoModel) {
    QByteArray cardUtf8 = preferredCard.toUtf8();
    QByteArray modelUtf8 = demoModel.toUtf8();
    const char* cardPtr = preferredCard.isEmpty() ? nullptr : cardUtf8.constData();
    const char* modelPtr = demoModel.isEmpty() ? nullptr : modelUtf8.constData();
    handle_ = sbx_core_new_with_model(cardPtr, forceDemo, modelPtr);
}

CoreBridge::~CoreBridge() {
    sbx_core_free(handle_);
    handle_ = nullptr;
}

void CoreBridge::rescan() {
    sbx_core_rescan(handle_);
}

// Transfers ownership of a Rust-allocated UTF-8 C string into QString and frees the C buffer immediately.
QString CoreBridge::takeCString(char* ptr) {
    if (!ptr) {
        return {};
    }
    QString out = QString::fromUtf8(ptr);
    sbx_core_string_free(ptr);
    return out;
}

QJsonObject CoreBridge::parseObject(const QString& raw) {
    QJsonDocument doc = QJsonDocument::fromJson(raw.toUtf8());
    return doc.isObject() ? doc.object() : QJsonObject{};
}

QJsonArray CoreBridge::parseArray(const QString& raw) {
    QJsonDocument doc = QJsonDocument::fromJson(raw.toUtf8());
    return doc.isArray() ? doc.array() : QJsonArray{};
}

OpOutcome CoreBridge::parseOutcome(const QString& raw) {
    QJsonObject obj = parseObject(raw);
    return OpOutcome{
        obj.value(QStringLiteral("ok")).toBool(false),
        obj.value(QStringLiteral("error")).toString(),
    };
}

QJsonObject CoreBridge::statePayload() const {
    return parseObject(takeCString(sbx_core_state_json(handle_)));
}

QJsonArray CoreBridge::diagnostics(const QString& lang) const {
    QByteArray langUtf8 = lang.toUtf8();
    return parseArray(takeCString(sbx_core_diagnostics_json(handle_, langUtf8.constData())));
}

QJsonArray CoreBridge::rawControls() const {
    return parseArray(takeCString(sbx_core_raw_controls_json(handle_)));
}

QJsonArray CoreBridge::profiles(const QString& lang) const {
    QByteArray langUtf8 = lang.toUtf8();
    return parseArray(takeCString(sbx_core_profiles_json(langUtf8.constData())));
}

QJsonObject CoreBridge::i18n(const QString& lang) const {
    QByteArray langUtf8 = lang.toUtf8();
    return parseObject(takeCString(sbx_core_i18n_json(langUtf8.constData())));
}

OpOutcome CoreBridge::applyOp(const QString& opName, const QJsonValue& value) {
    QJsonObject payload;
    payload.insert(opName, value);
    QByteArray json = QJsonDocument(payload).toJson(QJsonDocument::Compact);
    return parseOutcome(takeCString(sbx_core_apply_op_json(handle_, json.constData())));
}

OpOutcome CoreBridge::applyUnitOp(const QString& opName) {
    // Serde deserializes unit ControlOp variants from a plain JSON string literal.
    const QByteArray wrapped = QJsonDocument(QJsonArray{opName}).toJson(QJsonDocument::Compact);
    const QByteArray json = wrapped.mid(1, wrapped.size() - 2);
    return parseOutcome(takeCString(sbx_core_apply_op_json(handle_, json.constData())));
}

OpOutcome CoreBridge::applyOpPair(const QString& opName, int index, qint64 value) {
    QJsonArray arr;
    arr.append(index);
    arr.append(value);
    return applyOp(opName, arr);
}

OpOutcome CoreBridge::applyLedRgb(int r, int g, int b) {
    QJsonArray arr;
    arr.append(qBound(0, r, 255));
    arr.append(qBound(0, g, 255));
    arr.append(qBound(0, b, 255));
    return applyOp(QStringLiteral("LedStripColor"), arr);
}

OpOutcome CoreBridge::applyProfile(const QJsonObject& profile) {
    QByteArray json = QJsonDocument(profile).toJson(QJsonDocument::Compact);
    return parseOutcome(takeCString(sbx_core_apply_profile_json(handle_, json.constData())));
}

OpOutcome CoreBridge::saveProfile(const QString& name) const {
    QByteArray nameUtf8 = name.toUtf8();
    return parseOutcome(takeCString(sbx_core_save_profile_json(handle_, nameUtf8.constData())));
}

QJsonObject CoreBridge::collectLogs(const QString& lang, const QString& frontend) const {
    QByteArray langUtf8 = lang.toUtf8();
    QByteArray feUtf8 = frontend.toUtf8();
    return parseObject(takeCString(
        sbx_core_collect_logs_json(handle_, langUtf8.constData(), feUtf8.constData())));
}

OpOutcome CoreBridge::saveLogFile(const QString& path, const QString& content) {
    QByteArray pathUtf8 = path.toUtf8();
    QByteArray contentUtf8 = content.toUtf8();
    return parseOutcome(takeCString(
        sbx_core_save_log_file_json(pathUtf8.constData(), contentUtf8.constData())));
}

QJsonObject CoreBridge::appInfo() {
    return parseObject(takeCString(sbx_core_app_info_json()));
}

QJsonObject CoreBridge::loadSettings() {
    return parseObject(takeCString(sbx_core_load_settings_json()));
}

bool CoreBridge::saveSettings(const QString& theme, const QString& lang) {
    QJsonObject obj;
    obj.insert(QStringLiteral("theme"), theme);
    obj.insert(QStringLiteral("lang"), lang);
    QByteArray json = QJsonDocument(obj).toJson(QJsonDocument::Compact);
    return sbx_core_save_settings_json(json.constData());
}

QJsonArray CoreBridge::supportedLanguages() {
    return parseArray(takeCString(sbx_core_languages_json()));
}

QString CoreBridge::normalizeLangCode(const QString& input) {
    QByteArray utf8 = input.toUtf8();
    return takeCString(sbx_core_parse_lang(utf8.constData()));
}

QString CoreBridge::resolveLangCode(const QString& pref) {
    QByteArray utf8 = pref.toUtf8();
    return takeCString(sbx_core_resolve_lang(utf8.constData()));
}
