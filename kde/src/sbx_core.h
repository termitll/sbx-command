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

typedef struct SbxCoreHandle SbxCoreHandle;

SbxCoreHandle* sbx_core_new(const char* preferred_card, bool force_demo);
SbxCoreHandle* sbx_core_new_with_model(
    const char* preferred_card, bool force_demo, const char* demo_model);
void sbx_core_free(SbxCoreHandle* handle);
void sbx_core_rescan(SbxCoreHandle* handle);

char* sbx_core_state_json(const SbxCoreHandle* handle);
char* sbx_core_apply_op_json(SbxCoreHandle* handle, const char* op_json);
char* sbx_core_diagnostics_json(const SbxCoreHandle* handle, const char* lang);
char* sbx_core_raw_controls_json(const SbxCoreHandle* handle);
char* sbx_core_profiles_json(const char* lang);
char* sbx_core_apply_profile_json(SbxCoreHandle* handle, const char* profile_json);
char* sbx_core_save_profile_json(const SbxCoreHandle* handle, const char* name);
char* sbx_core_load_settings_json(void);
bool sbx_core_save_settings_json(const char* settings_json);
char* sbx_core_i18n_json(const char* lang);
char* sbx_core_languages_json(void);
char* sbx_core_parse_lang(const char* lang);
char* sbx_core_resolve_lang(const char* pref);
void sbx_core_string_free(char* ptr);

#ifdef __cplusplus
}
#endif
