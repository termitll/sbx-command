// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

/**
 * @file sbx_core.h
 * @brief C ABI bridge to the Rust `sbx_core` library (`app/src/ffi.rs`).
 *
 * Memory ownership contract:
 * - `SbxCoreHandle*` from `sbx_core_new*()` must be released via `sbx_core_free()`.
 * - Every non-null `char*` returned by `sbx_core_*()` is heap-allocated by Rust and
 *   must be freed by the caller via `sbx_core_string_free()`.
 */

#pragma once

#include <stdbool.h>

// C ABI bridge to the Rust `sbx_core` library (`app/src/ffi.rs`).
// Memory ownership contract:
// - `SbxCoreHandle*` from `sbx_core_new*` must be freed via `sbx_core_free()`.
// - Every `char*` returned by `sbx_core_*` is heap-allocated by Rust and must be
//   released by the caller via `sbx_core_string_free()`.

#ifdef __cplusplus
extern "C" {
#endif

/** Opaque thread-safe handle to a Rust backend session (`sbx_core::ffi::SbxCoreHandle`). */
typedef struct SbxCoreHandle SbxCoreHandle;

/** Creates a backend session for `preferred_card` (or auto-detects) using the AE-7 demo model fallback. */
SbxCoreHandle* sbx_core_new(const char* preferred_card, bool force_demo);
/** Creates a backend session with explicit `--demo-model` selection (`ae7`, `ae5`, `ae9`, `sbz`, `fxv2`, `fxpro`). */
SbxCoreHandle* sbx_core_new_with_model(
    const char* preferred_card, bool force_demo, const char* demo_model);
/** Destroys a handle previously returned by `sbx_core_new*()` (null-safe). */
void sbx_core_free(SbxCoreHandle* handle);
/** Re-scans ALSA hardware cards (or resets the simulator) for `handle`. */
void sbx_core_rescan(SbxCoreHandle* handle);

/** Serializes the full `Ae7State`, derived `master_percent`, and static UI labels as JSON. */
char* sbx_core_state_json(const SbxCoreHandle* handle);
/** Deserializes a `ControlOp` JSON object/string and applies it to `handle`, returning `{ok, error}` JSON. */
char* sbx_core_apply_op_json(SbxCoreHandle* handle, const char* op_json);
/** Returns localized system diagnostic items as a JSON array. */
char* sbx_core_diagnostics_json(const SbxCoreHandle* handle, const char* lang);
/** Enumerates all active raw ALSA kcontrols (or simulated controls) as a JSON array. */
char* sbx_core_raw_controls_json(const SbxCoreHandle* handle);
/** Returns built-in + custom SBX profiles with localized display names as a JSON array. */
char* sbx_core_profiles_json(const char* lang);
/** Applies an entire `SbxProfile` JSON object to `handle`, returning `{ok, error}` JSON. */
char* sbx_core_apply_profile_json(SbxCoreHandle* handle, const char* profile_json);
/** Saves the current SBX + EQ state of `handle` into `profiles.json` under `name`. */
char* sbx_core_save_profile_json(const SbxCoreHandle* handle, const char* name);
/** Loads persisted `AppSettings` (`theme`, `lang`) from disk as JSON. */
char* sbx_core_load_settings_json(void);
/** Deserializes and saves `AppSettings` JSON atomically to disk, returning `true` on success. */
bool sbx_core_save_settings_json(const char* settings_json);
/** Returns the full localized `i18n::Text` dictionary for `lang` as JSON. */
char* sbx_core_i18n_json(const char* lang);
/** Returns `{version, repo_url}` package metadata as JSON. */
char* sbx_core_app_info_json(void);
/** Collects a full redacted diagnostic log bundle for `frontend`, returning `{ok, suggested_filename, report, error}` JSON. */
char* sbx_core_collect_logs_json(
    const SbxCoreHandle* handle, const char* lang, const char* frontend);
/** Atomically writes `content` to `path` with private `0600` Unix permissions, returning `{ok, error}` JSON. */
char* sbx_core_save_log_file_json(const char* path, const char* content);
/** Returns the ordered array of language dropdown entries (`"System"` at index 0 followed by 13 languages). */
char* sbx_core_languages_json(void);
/** Normalizes a CLI/locale language string into a `LangPreference` serde code (or empty string if invalid). */
char* sbx_core_parse_lang(const char* lang);
/** Resolves `"System"` or a locale preference into a concrete `Lang` serde code. */
char* sbx_core_resolve_lang(const char* pref);
/** Frees any heap-allocated `char*` returned by `sbx_core_*()` functions (null-safe). */
void sbx_core_string_free(char* ptr);

#ifdef __cplusplus
}
#endif
