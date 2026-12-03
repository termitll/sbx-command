// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2026 termitll

//! C ABI bridge between the Rust `sbx_core` backend and the KDE Plasma 6 / Qt 6 frontend (`kde/src/sbx_core.h`).
//!
//! Ownership contract:
//! - Every `*mut c_char` returned by `sbx_core_*` is heap-allocated via `CString::into_raw` and MUST be released by the caller with `sbx_core_string_free`.
//! - `SbxCoreHandle*` returned by `sbx_core_new*` MUST be released with `sbx_core_free`.

use std::ffi::{CStr, CString, c_char};
use std::sync::Mutex;

use serde::Serialize;

use crate::alsa_backend::{AudioBackend, ControlOp, create_backend_with_demo_model};
use crate::diagnostics::collect_diagnostics;
use crate::i18n::{localize_profile_name, text};
use crate::logs::{collect_log_report, save_log_report, suggested_log_filename};
use crate::model::{
    Ae7State, CardModel, EQ_BAND_LABELS, MIC_BOOST_STEPS, SPEAKER_CONFIGS, SbxProfile,
    VOICEFX_PRESETS, master_percent,
};
use crate::profiles::{load_all_profiles, save_custom_profile};
use crate::settings::{AppSettings, Lang, LangPreference, load_settings, save_settings};
use crate::{APP_REPO_URL, APP_VERSION};

/// Mutable backend session state wrapped by [`SbxCoreHandle`].
struct CoreInner {
    backend: Box<dyn AudioBackend>,
    preferred_card: Option<String>,
    force_demo: bool,
    demo_model: CardModel,
}

/// Thread-safe opaque backend handle owned by the KDE/Qt6 frontend via C FFI.
pub struct SbxCoreHandle {
    inner: Mutex<CoreInner>,
}

/// JSON payload returned by [`sbx_core_state_json`].
#[derive(Serialize)]
struct StatePayload<'a> {
    state: &'a Ae7State,
    master_percent: i64,
    eq_band_labels: [&'static str; 10],
    speaker_configs: [&'static str; 5],
    mic_boost_steps: [&'static str; 4],
    voicefx_presets: [&'static str; 14],
}

/// Generic JSON success/error envelope returned by mutating FFI calls.
#[derive(Serialize)]
struct OpResult {
    ok: bool,
    error: Option<String>,
}

/// Profile entry pairing a localized UI display name with its underlying [`SbxProfile`].
#[derive(Serialize)]
struct LocalizedProfile {
    localized_name: String,
    profile: SbxProfile,
}

/// Application version and repository URL payload returned by [`sbx_core_app_info_json`].
#[derive(Serialize)]
struct AppInfoPayload {
    version: &'static str,
    repo_url: &'static str,
}

/// Log collector result payload returned by [`sbx_core_collect_logs_json`].
#[derive(Serialize)]
struct LogBundlePayload {
    ok: bool,
    suggested_filename: String,
    report: String,
    error: Option<String>,
}

/// Converts a nullable C string into a trimmed non-empty `String`.
/// Caller must guarantee `ptr` (when non-null) points to a valid NUL-terminated UTF-8 string.
fn cstr_opt(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees valid NUL-terminated C string for the duration of this call.
    let s = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Resolves an explicit FFI language tag or falls back to the saved `settings.json` locale.
fn parse_lang(ptr: *const c_char) -> Lang {
    cstr_opt(ptr)
        .and_then(|s| LangPreference::parse(&s))
        .unwrap_or_else(|| load_settings().lang)
        .resolve()
}

/// Language dropdown option metadata serialized inside [`sbx_core_languages_json`].
#[derive(Serialize)]
struct LangOption {
    code: &'static str,
    cli: &'static str,
    label: &'static str,
}

/// Returns the language selector list with `"System"` fixed at index 0, followed by `Lang::ALL`.
/// Keeping index 0 as `"System"` mirrors `LangPreference` so Qt combo indices stay 1:1.
///
/// The returned JSON string must be freed by the caller via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_languages_json() -> *mut c_char {
    let mut items = Vec::with_capacity(Lang::ALL.len() + 1);
    items.push(LangOption {
        code: "System",
        cli: "system",
        label: "System",
    });
    items.extend(Lang::ALL.iter().map(|l| LangOption {
        code: l.serde_code(),
        cli: l.cli_code(),
        label: l.display_name(),
    }));
    into_c_json(&items)
}

/// Normalizes a C string language code (`"en"`, `"ru"`, `"system"`, etc.) into its serde key
/// (or empty string if unrecognized).
///
/// # Safety
/// If non-null, `lang` must point to a valid NUL-terminated C string.
/// The returned `*mut c_char` must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_parse_lang(lang: *const c_char) -> *mut c_char {
    let code = cstr_opt(lang)
        .and_then(|s| LangPreference::parse(&s))
        .map(|p| p.serde_code())
        .unwrap_or("");
    CString::new(code)
        .unwrap_or_else(|_| CString::new("").expect("static CString"))
        .into_raw()
}

/// Resolves `"System"`, null, or an explicit locale preference to a concrete [`Lang`] serde code.
///
/// # Safety
/// If non-null, `pref` must point to a valid NUL-terminated C string.
/// The returned `*mut c_char` must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_resolve_lang(pref: *const c_char) -> *mut c_char {
    let resolved = parse_lang(pref).serde_code();
    CString::new(resolved)
        .unwrap_or_else(|_| CString::new("En").expect("static CString"))
        .into_raw()
}

/// Serializes `value` into a heap-allocated NUL-terminated JSON C string.
fn into_c_json<T: Serialize>(value: &T) -> *mut c_char {
    let serialized = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string());
    CString::new(serialized)
        .unwrap_or_else(|_| CString::new("{}").expect("static CString"))
        .into_raw()
}

/// Wraps a `Result<(), String>` into an `OpResult` JSON C string (`{"ok":...,"error":...}`).
fn op_result_ptr(res: Result<(), String>) -> *mut c_char {
    let payload = match res {
        Ok(()) => OpResult {
            ok: true,
            error: None,
        },
        Err(err) => OpResult {
            ok: false,
            error: Some(err),
        },
    };
    into_c_json(&payload)
}

/// Parses an optional `--demo-model` string, defaulting to [`CardModel::Ae7`].
fn parse_demo_model(ptr: *const c_char) -> CardModel {
    cstr_opt(ptr)
        .and_then(|s| CardModel::from_cli_str(&s))
        .unwrap_or(CardModel::Ae7)
}

/// Allocates and connects a new [`SbxCoreHandle`] with explicit card and demo-model selection.
///
/// # Safety
/// Non-null `preferred_card` and `demo_model` pointers must be valid NUL-terminated C strings.
/// The returned handle must eventually be freed once with [`sbx_core_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_new_with_model(
    preferred_card: *const c_char,
    force_demo: bool,
    demo_model: *const c_char,
) -> *mut SbxCoreHandle {
    let pref = cstr_opt(preferred_card);
    let model = parse_demo_model(demo_model);
    let backend = create_backend_with_demo_model(pref.as_deref(), force_demo, model);
    Box::into_raw(Box::new(SbxCoreHandle {
        inner: Mutex::new(CoreInner {
            backend,
            preferred_card: pref,
            force_demo,
            demo_model: model,
        }),
    }))
}

/// Convenience constructor calling [`sbx_core_new_with_model`] with default `Ae7` demo model.
///
/// # Safety
/// Non-null `preferred_card` must be a valid NUL-terminated C string.
/// The returned handle must be freed once with [`sbx_core_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_new(preferred_card: *const c_char, force_demo: bool) -> *mut SbxCoreHandle {
    sbx_core_new_with_model(preferred_card, force_demo, std::ptr::null())
}

/// Releases an [`SbxCoreHandle`] previously allocated by [`sbx_core_new`] or [`sbx_core_new_with_model`].
///
/// # Safety
/// `handle` may be null (no-op), or must be a valid pointer returned once by `sbx_core_new*`
/// and not accessed concurrently or freed twice.
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_free(handle: *mut SbxCoreHandle) {
    if !handle.is_null() {
        // SAFETY: `handle` was allocated by `Box::into_raw` in `sbx_core_new_with_model` and is freed at most once.
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}

/// Re-probes ALSA hardware (or resets the simulator) inside `handle` using the initial card filter.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`]. Thread-safe via internal mutex.
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_rescan(handle: *mut SbxCoreHandle) {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle` prevents concurrent `&mut` aliasing across threads.
    if let Some(h) = unsafe { (handle as *const SbxCoreHandle).as_ref() } {
        if let Ok(mut guard) = h.inner.lock() {
            guard.backend = create_backend_with_demo_model(
                guard.preferred_card.as_deref(),
                guard.force_demo,
                guard.demo_model,
            );
        }
    }
}

/// Serializes the active [`Ae7State`], derived `master_percent`, and static UI labels as JSON.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`].
/// The returned JSON string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_state_json(handle: *const SbxCoreHandle) -> *mut c_char {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle`.
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return into_c_json(&OpResult {
            ok: false,
            error: Some("Null core handle".to_string()),
        });
    };
    let Ok(guard) = h.inner.lock() else {
        return into_c_json(&OpResult {
            ok: false,
            error: Some("Core lock poisoned".to_string()),
        });
    };
    let state = guard.backend.state();
    let payload = StatePayload {
        state,
        master_percent: master_percent(state.master_vol, state.master_vol_max),
        eq_band_labels: EQ_BAND_LABELS,
        speaker_configs: SPEAKER_CONFIGS,
        mic_boost_steps: MIC_BOOST_STEPS,
        voicefx_presets: VOICEFX_PRESETS,
    };
    into_c_json(&payload)
}

/// Deserializes a [`ControlOp`] JSON payload and applies it to the active audio backend.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`], and non-null `op_json` must be a
/// valid NUL-terminated UTF-8 C string. Caller must free the returned JSON via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_apply_op_json(
    handle: *mut SbxCoreHandle,
    op_json: *const c_char,
) -> *mut c_char {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle` avoids `&mut` alias UB.
    let Some(h) = (unsafe { (handle as *const SbxCoreHandle).as_ref() }) else {
        return op_result_ptr(Err("Null core handle".to_string()));
    };
    let Some(raw) = cstr_opt(op_json) else {
        return op_result_ptr(Err("Empty ControlOp JSON".to_string()));
    };
    let Ok(mut guard) = h.inner.lock() else {
        return op_result_ptr(Err("Core lock poisoned".to_string()));
    };
    match serde_json::from_str::<ControlOp>(&raw) {
        Ok(op) => op_result_ptr(guard.backend.apply(op)),
        Err(e) => op_result_ptr(Err(format!("Invalid ControlOp JSON: {e}"))),
    }
}

/// Collects localized diagnostic items for `handle` and returns them as a JSON array.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`]; non-null `lang` must be a valid
/// NUL-terminated C string. Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_diagnostics_json(
    handle: *const SbxCoreHandle,
    lang: *const c_char,
) -> *mut c_char {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle`.
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return into_c_json(&Vec::<()>::new());
    };
    let Ok(guard) = h.inner.lock() else {
        return into_c_json(&Vec::<()>::new());
    };
    let items = collect_diagnostics(guard.backend.state(), parse_lang(lang));
    into_c_json(&items)
}

/// Enumerates all raw ALSA kcontrols (or simulated controls) as a JSON array.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`].
/// Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_raw_controls_json(handle: *const SbxCoreHandle) -> *mut c_char {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle`.
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return into_c_json(&Vec::<()>::new());
    };
    let Ok(guard) = h.inner.lock() else {
        return into_c_json(&Vec::<()>::new());
    };
    let raw = guard.backend.raw_controls();
    into_c_json(&raw)
}

/// Returns built-in + custom SBX profiles paired with localized display titles in JSON.
///
/// # Safety
/// Non-null `lang` must be a valid NUL-terminated C string.
/// Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_profiles_json(lang: *const c_char) -> *mut c_char {
    let l = parse_lang(lang);
    let items: Vec<LocalizedProfile> = load_all_profiles()
        .into_iter()
        .map(|profile| LocalizedProfile {
            localized_name: localize_profile_name(l, &profile.name),
            profile,
        })
        .collect();
    into_c_json(&items)
}

/// Applies an entire serialized [`SbxProfile`] to the active audio backend.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`], and non-null `profile_json`
/// must be a valid NUL-terminated JSON C string. Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_apply_profile_json(
    handle: *mut SbxCoreHandle,
    profile_json: *const c_char,
) -> *mut c_char {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle`.
    let Some(h) = (unsafe { (handle as *const SbxCoreHandle).as_ref() }) else {
        return op_result_ptr(Err("Null core handle".to_string()));
    };
    let Some(raw) = cstr_opt(profile_json) else {
        return op_result_ptr(Err("Empty SbxProfile JSON".to_string()));
    };
    let Ok(mut guard) = h.inner.lock() else {
        return op_result_ptr(Err("Core lock poisoned".to_string()));
    };
    match serde_json::from_str::<SbxProfile>(&raw) {
        Ok(profile) => op_result_ptr(guard.backend.apply_profile(&profile)),
        Err(e) => op_result_ptr(Err(format!("Invalid SbxProfile JSON: {e}"))),
    }
}

/// Snapshots the current SBX + EQ state from `handle` and saves it to `profiles.json` under `name`.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`] and non-null `name` must be a valid
/// NUL-terminated C string. Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_save_profile_json(
    handle: *const SbxCoreHandle,
    name: *const c_char,
) -> *mut c_char {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle`.
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return op_result_ptr(Err("Null core handle".to_string()));
    };
    let Some(profile_name) = cstr_opt(name) else {
        return op_result_ptr(Err("Empty profile name".to_string()));
    };
    let Ok(guard) = h.inner.lock() else {
        return op_result_ptr(Err("Core lock poisoned".to_string()));
    };
    let prof = guard.backend.state().to_profile(&profile_name);
    op_result_ptr(save_custom_profile(&prof))
}

/// Loads persisted [`AppSettings`] from disk as JSON.
///
/// Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_load_settings_json() -> *mut c_char {
    into_c_json(&load_settings())
}

/// Deserializes and saves [`AppSettings`] JSON to disk, returning `true` on valid input.
///
/// # Safety
/// Non-null `settings_json` must point to a valid NUL-terminated C string.
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_save_settings_json(settings_json: *const c_char) -> bool {
    let Some(raw) = cstr_opt(settings_json) else {
        return false;
    };
    let Ok(settings) = serde_json::from_str::<AppSettings>(&raw) else {
        return false;
    };
    save_settings(&settings);
    true
}

/// Returns the full localized [`crate::i18n::Text`] string dictionary for `lang` as JSON.
///
/// # Safety
/// Non-null `lang` must be a valid NUL-terminated C string.
/// Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_i18n_json(lang: *const c_char) -> *mut c_char {
    into_c_json(text(parse_lang(lang)))
}

/// Returns application metadata (`version`, `repo_url`) as JSON.
///
/// Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_app_info_json() -> *mut c_char {
    into_c_json(&AppInfoPayload {
        version: APP_VERSION,
        repo_url: APP_REPO_URL,
    })
}

/// Collects a full redacted diagnostic log bundle for `handle` and returns `LogBundlePayload` JSON.
///
/// Note: reads `state` and `raw_controls` under the mutex, then drops the lock before running
/// slow system commands (`lspci`, `journalctl`, etc.) so UI calls never block on log collection.
///
/// # Safety
/// Non-null `handle` must point to a live [`SbxCoreHandle`]; non-null `lang` and `frontend` must
/// be valid NUL-terminated C strings. Returned string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_collect_logs_json(
    handle: *const SbxCoreHandle,
    lang: *const c_char,
    frontend: *const c_char,
) -> *mut c_char {
    // SAFETY: Shared reference into `Mutex`-protected `SbxCoreHandle`.
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return into_c_json(&LogBundlePayload {
            ok: false,
            suggested_filename: suggested_log_filename(),
            report: String::new(),
            error: Some("Null core handle".to_string()),
        });
    };
    let (state, raw) = {
        let Ok(guard) = h.inner.lock() else {
            return into_c_json(&LogBundlePayload {
                ok: false,
                suggested_filename: suggested_log_filename(),
                report: String::new(),
                error: Some("Core lock poisoned".to_string()),
            });
        };
        (guard.backend.state().clone(), guard.backend.raw_controls())
    };
    let frontend_label = cstr_opt(frontend).unwrap_or_else(|| "KDE Plasma 6 / Qt 6".to_string());
    let report = collect_log_report(&state, &raw, parse_lang(lang), &frontend_label);
    into_c_json(&LogBundlePayload {
        ok: true,
        suggested_filename: suggested_log_filename(),
        report,
        error: None,
    })
}

/// Atomically saves collected log report `content` to `path` with `0600` Unix permissions.
///
/// # Safety
/// Non-null `path` and `content` must point to valid NUL-terminated UTF-8 C strings.
/// Returned JSON string must be freed via [`sbx_core_string_free`].
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_save_log_file_json(
    path: *const c_char,
    content: *const c_char,
) -> *mut c_char {
    let Some(target) = cstr_opt(path) else {
        return op_result_ptr(Err("Empty log file path".to_string()));
    };
    if content.is_null() {
        return op_result_ptr(Err("Null log content".to_string()));
    }
    // SAFETY: Caller guarantees valid NUL-terminated UTF-8 C string.
    let body = unsafe { CStr::from_ptr(content) }.to_string_lossy();
    op_result_ptr(save_log_report(std::path::Path::new(&target), &body))
}

/// Frees any `*mut c_char` string previously allocated and returned by this crate's FFI functions.
///
/// # Safety
/// `ptr` may be null (no-op), or must have been produced by `CString::into_raw` inside `sbx_core`
/// and must not be freed more than once.
#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: `ptr` must originate from `CString::into_raw` returned by this crate and be freed once.
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

#[cfg(test)]
mod ffi_tests {
    use std::ffi::{CStr, CString};

    use super::*;

    #[test]
    fn ffi_demo_roundtrip_state_and_ops() {
        let h = sbx_core_new(std::ptr::null(), true);
        assert!(!h.is_null());

        let op_json = CString::new(r#"{"EqBandDb":[2,-6]}"#).unwrap();
        let res_ptr = sbx_core_apply_op_json(h, op_json.as_ptr());
        let res_str = unsafe { CStr::from_ptr(res_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(res_ptr);
        assert!(res_str.contains(r#""ok":true"#), "{res_str}");

        let reset_json = CString::new(r#""EqResetFlat""#).unwrap();
        let reset_ptr = sbx_core_apply_op_json(h, reset_json.as_ptr());
        let reset_str = unsafe { CStr::from_ptr(reset_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(reset_ptr);
        assert!(reset_str.contains(r#""ok":true"#), "{reset_str}");

        let state_ptr = sbx_core_state_json(h);
        let state_str = unsafe { CStr::from_ptr(state_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(state_ptr);
        assert!(state_str.contains(r#""is_demo":true"#));
        assert!(state_str.contains(r#""master_percent":91"#));

        let ru = CString::new("ru").unwrap();
        let i18n_ptr = sbx_core_i18n_json(ru.as_ptr());
        let i18n_str = unsafe { CStr::from_ptr(i18n_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(i18n_ptr);
        assert!(i18n_str.contains("Эквалайзер"));

        let langs_ptr = sbx_core_languages_json();
        let langs_str = unsafe { CStr::from_ptr(langs_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(langs_ptr);
        assert!(langs_str.contains(r#""code":"System""#));
        assert!(langs_str.contains(r#""code":"ZhTw""#));
        assert!(langs_str.contains(r#""label":"日本語""#));

        let jp = CString::new("ja-JP").unwrap();
        let parsed_ptr = sbx_core_parse_lang(jp.as_ptr());
        let parsed_str = unsafe { CStr::from_ptr(parsed_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(parsed_ptr);
        assert_eq!(parsed_str, "Ja");

        let sys = CString::new("system").unwrap();
        let parsed_sys_ptr = sbx_core_parse_lang(sys.as_ptr());
        let parsed_sys = unsafe { CStr::from_ptr(parsed_sys_ptr) }
            .to_string_lossy()
            .into_owned();
        sbx_core_string_free(parsed_sys_ptr);
        assert_eq!(parsed_sys, "System");

        let resolved_ptr = sbx_core_resolve_lang(sys.as_ptr());
        let resolved_str = unsafe { CStr::from_ptr(resolved_ptr) }
            .to_string_lossy()
            .into_owned();
        sbx_core_string_free(resolved_ptr);
        assert!(!resolved_str.is_empty());

        let info_ptr = sbx_core_app_info_json();
        let info_str = unsafe { CStr::from_ptr(info_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(info_ptr);
        assert!(info_str.contains(APP_VERSION), "{info_str}");
        assert!(info_str.contains(APP_REPO_URL), "{info_str}");

        let fe = CString::new("KDE Plasma 6 Test").unwrap();
        let logs_ptr = sbx_core_collect_logs_json(h, ru.as_ptr(), fe.as_ptr());
        let logs_str = unsafe { CStr::from_ptr(logs_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(logs_ptr);
        assert!(logs_str.contains(r#""ok":true"#), "{logs_str}");
        assert!(logs_str.contains("KDE Plasma 6 Test"), "{logs_str}");

        sbx_core_free(h);
    }

    #[test]
    fn ffi_demo_models_expose_expected_capabilities() {
        let ae5 = CString::new("ae5").unwrap();
        let h_ae5 = sbx_core_new_with_model(std::ptr::null(), true, ae5.as_ptr());
        let led_op = CString::new(r#"{"LedStripColor":[12,34,56]}"#).unwrap();
        let res_ptr = sbx_core_apply_op_json(h_ae5, led_op.as_ptr());
        let res_str = unsafe { CStr::from_ptr(res_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(res_ptr);
        assert!(res_str.contains(r#""ok":true"#), "{res_str}");

        let state_ptr = sbx_core_state_json(h_ae5);
        let state_str = unsafe { CStr::from_ptr(state_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(state_ptr);
        assert!(state_str.contains(r#""has_led_strip":true"#), "{state_str}");
        assert!(state_str.contains(r#""has_front_mic":true"#), "{state_str}");
        assert!(state_str.contains(r#""led_strip_rgb":[12,34,56]"#), "{state_str}");
        sbx_core_free(h_ae5);

        let sbz = CString::new("sbz").unwrap();
        let h_sbz = sbx_core_new_with_model(std::ptr::null(), true, sbz.as_ptr());
        let sbz_ptr = sbx_core_state_json(h_sbz);
        let sbz_str = unsafe { CStr::from_ptr(sbz_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(sbz_ptr);
        assert!(sbz_str.contains(r#""has_hp_gain":false"#), "{sbz_str}");
        assert!(sbz_str.contains(r#""has_sound_filter":false"#), "{sbz_str}");
        assert!(sbz_str.contains(r#""has_front_mic":true"#), "{sbz_str}");
        sbx_core_free(h_sbz);

        let ae9 = CString::new("ae9").unwrap();
        let h_ae9 = sbx_core_new_with_model(std::ptr::null(), true, ae9.as_ptr());
        let ae9_ptr = sbx_core_state_json(h_ae9);
        let ae9_str = unsafe { CStr::from_ptr(ae9_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(ae9_ptr);
        assert!(ae9_str.contains(r#""has_capture":false"#), "{ae9_str}");
        assert!(ae9_str.contains(r#""has_sbx_dsp":true"#), "{ae9_str}");
        sbx_core_free(h_ae9);

        let fxv2 = CString::new("fxv2").unwrap();
        let h_fxv2 = sbx_core_new_with_model(std::ptr::null(), true, fxv2.as_ptr());
        let side_op = CString::new(r#"{"SideVol":55}"#).unwrap();
        let sres_ptr = sbx_core_apply_op_json(h_fxv2, side_op.as_ptr());
        sbx_core_string_free(sres_ptr);
        let fx_ptr = sbx_core_state_json(h_fxv2);
        let fx_str = unsafe { CStr::from_ptr(fx_ptr) }.to_string_lossy().into_owned();
        sbx_core_string_free(fx_ptr);
        assert!(fx_str.contains(r#""has_sbx_dsp":false"#), "{fx_str}");
        assert!(fx_str.contains(r#""side_vol":55"#), "{fx_str}");
        sbx_core_free(h_fxv2);
    }

    #[test]
    fn ffi_enforces_ae9_capture_guard_and_thread_safety() {
        #[derive(Clone, Copy)]
        struct SendHandle(*mut SbxCoreHandle);
        impl SendHandle {
            fn get(self) -> *mut SbxCoreHandle {
                self.0
            }
        }
        unsafe impl Send for SendHandle {}
        unsafe impl Sync for SendHandle {}

        let ae9 = CString::new("ae9").unwrap();
        let h_ae9 = sbx_core_new_with_model(std::ptr::null(), true, ae9.as_ptr());
        let cap_op = CString::new(r#"{"CaptureVol":50}"#).unwrap();
        let cap_res_ptr = sbx_core_apply_op_json(h_ae9, cap_op.as_ptr());
        let cap_res = unsafe { CStr::from_ptr(cap_res_ptr) }
            .to_string_lossy()
            .into_owned();
        sbx_core_string_free(cap_res_ptr);
        assert!(cap_res.contains(r#""ok":false"#), "{cap_res}");

        let shared = SendHandle(h_ae9);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                let h = shared;
                scope.spawn(move || {
                    let ptr = h.get();
                    let s_ptr = sbx_core_state_json(ptr);
                    assert!(!s_ptr.is_null());
                    sbx_core_string_free(s_ptr);

                    let op = CString::new(r#"{"MasterVol":70}"#).unwrap();
                    let r_ptr = sbx_core_apply_op_json(ptr, op.as_ptr());
                    assert!(!r_ptr.is_null());
                    sbx_core_string_free(r_ptr);
                });
            }
        });

        sbx_core_free(h_ae9);
    }
}
