use std::ffi::{CStr, CString, c_char};

use serde::Serialize;

use crate::alsa_backend::{AudioBackend, ControlOp, create_backend};
use crate::diagnostics::collect_diagnostics;
use crate::i18n::{localize_profile_name, text};
use crate::model::{
    Ae7State, EQ_BAND_LABELS, MIC_BOOST_STEPS, SPEAKER_CONFIGS, SbxProfile, VOICEFX_PRESETS,
    master_percent,
};
use crate::profiles::{load_all_profiles, save_custom_profile};
use crate::settings::{AppSettings, Lang, load_settings, save_settings};

/// Opaque backend handle owned by the KDE/Qt6 frontend via C FFI.
pub struct SbxCoreHandle {
    backend: Box<dyn AudioBackend>,
    preferred_card: Option<String>,
    force_demo: bool,
}

#[derive(Serialize)]
struct StatePayload<'a> {
    state: &'a Ae7State,
    master_percent: i64,
    eq_band_labels: [&'static str; 10],
    speaker_configs: [&'static str; 5],
    mic_boost_steps: [&'static str; 4],
    voicefx_presets: [&'static str; 14],
}

#[derive(Serialize)]
struct OpResult {
    ok: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct LocalizedProfile {
    localized_name: String,
    profile: SbxProfile,
}

fn cstr_opt(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn parse_lang(ptr: *const c_char) -> Lang {
    match cstr_opt(ptr)
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "ru" => Lang::Ru,
        "en" => Lang::En,
        _ => load_settings().lang,
    }
}

fn into_c_json<T: Serialize>(value: &T) -> *mut c_char {
    let serialized = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string());
    CString::new(serialized)
        .unwrap_or_else(|_| CString::new("{}").expect("static CString"))
        .into_raw()
}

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

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_new(preferred_card: *const c_char, force_demo: bool) -> *mut SbxCoreHandle {
    let pref = cstr_opt(preferred_card);
    let backend = create_backend(pref.as_deref(), force_demo);
    Box::into_raw(Box::new(SbxCoreHandle {
        backend,
        preferred_card: pref,
        force_demo,
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_free(handle: *mut SbxCoreHandle) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_rescan(handle: *mut SbxCoreHandle) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.backend = create_backend(h.preferred_card.as_deref(), h.force_demo);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_state_json(handle: *const SbxCoreHandle) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return into_c_json(&OpResult {
            ok: false,
            error: Some("Null core handle".to_string()),
        });
    };
    let state = h.backend.state();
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

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_apply_op_json(
    handle: *mut SbxCoreHandle,
    op_json: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return op_result_ptr(Err("Null core handle".to_string()));
    };
    let Some(raw) = cstr_opt(op_json) else {
        return op_result_ptr(Err("Empty ControlOp JSON".to_string()));
    };
    match serde_json::from_str::<ControlOp>(&raw) {
        Ok(op) => op_result_ptr(h.backend.apply(op)),
        Err(e) => op_result_ptr(Err(format!("Invalid ControlOp JSON: {e}"))),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_diagnostics_json(
    handle: *const SbxCoreHandle,
    lang: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return into_c_json(&Vec::<()>::new());
    };
    let items = collect_diagnostics(h.backend.state(), parse_lang(lang));
    into_c_json(&items)
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_raw_controls_json(handle: *const SbxCoreHandle) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return into_c_json(&Vec::<()>::new());
    };
    let raw = h.backend.raw_controls();
    into_c_json(&raw)
}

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

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_apply_profile_json(
    handle: *mut SbxCoreHandle,
    profile_json: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return op_result_ptr(Err("Null core handle".to_string()));
    };
    let Some(raw) = cstr_opt(profile_json) else {
        return op_result_ptr(Err("Empty SbxProfile JSON".to_string()));
    };
    match serde_json::from_str::<SbxProfile>(&raw) {
        Ok(profile) => op_result_ptr(h.backend.apply_profile(&profile)),
        Err(e) => op_result_ptr(Err(format!("Invalid SbxProfile JSON: {e}"))),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_save_profile_json(
    handle: *const SbxCoreHandle,
    name: *const c_char,
) -> *mut c_char {
    let Some(h) = (unsafe { handle.as_ref() }) else {
        return op_result_ptr(Err("Null core handle".to_string()));
    };
    let Some(profile_name) = cstr_opt(name) else {
        return op_result_ptr(Err("Empty profile name".to_string()));
    };
    let prof = h.backend.state().to_profile(&profile_name);
    op_result_ptr(save_custom_profile(&prof))
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_load_settings_json() -> *mut c_char {
    into_c_json(&load_settings())
}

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

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_i18n_json(lang: *const c_char) -> *mut c_char {
    into_c_json(text(parse_lang(lang)))
}

#[unsafe(no_mangle)]
pub extern "C" fn sbx_core_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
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

        sbx_core_free(h);
    }
}
