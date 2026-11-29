use std::collections::HashMap;
use std::str::FromStr;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};
use tauri_plugin_store::StoreExt;

use crate::clipboard_os::{is_accessibility_trusted, prompt_and_open_accessibility_settings};
use crate::cycler::{default_shortcut, AppConfig, AppState};
use crate::transformer::{apply_transform, TransformId};
use crate::tray::refresh_tray_toggle_label;

pub const SETTINGS_STORE_FILE: &str = "settings.json";
pub const CONFIG_STORE_KEY: &str = "config";

const SHORTCUT_CONFLICT_MSG: &str =
    "Este atajo ya está en uso por otra aplicación o por el sistema operativo. Elige otra combinación.";

#[derive(Debug, Clone, Serialize)]
pub struct PlatformInfo {
    pub os: String,
    pub default_shortcut: String,
    pub accessibility_trusted: bool,
}

/// Validates structural and OS-safety constraints for a user-supplied shortcut (Section 4.2).
pub fn parse_and_validate_shortcut(raw: &str) -> Result<Shortcut, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("El atajo no puede estar vacío.".to_string());
    }

    let shortcut = Shortcut::from_str(trimmed).map_err(|_| {
        "Combinación de teclas no válida. Usa al menos un modificador y una tecla principal."
            .to_string()
    })?;

    let mods = shortcut.mods;
    let code = shortcut.key;

    if mods.is_empty() {
        return Err(
            "El atajo debe incluir al menos un modificador (Ctrl/Cmd, Alt/Option o Shift) más una tecla principal."
                .to_string(),
        );
    }

    let is_function_key = matches!(
        code,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
    );

    let is_letter_or_digit = matches!(
        code,
        Code::KeyA
            | Code::KeyB
            | Code::KeyC
            | Code::KeyD
            | Code::KeyE
            | Code::KeyF
            | Code::KeyG
            | Code::KeyH
            | Code::KeyI
            | Code::KeyJ
            | Code::KeyK
            | Code::KeyL
            | Code::KeyM
            | Code::KeyN
            | Code::KeyO
            | Code::KeyP
            | Code::KeyQ
            | Code::KeyR
            | Code::KeyS
            | Code::KeyT
            | Code::KeyU
            | Code::KeyV
            | Code::KeyW
            | Code::KeyX
            | Code::KeyY
            | Code::KeyZ
            | Code::Digit0
            | Code::Digit1
            | Code::Digit2
            | Code::Digit3
            | Code::Digit4
            | Code::Digit5
            | Code::Digit6
            | Code::Digit7
            | Code::Digit8
            | Code::Digit9
    );

    if !is_letter_or_digit && !is_function_key {
        return Err(
            "La tecla principal debe ser una letra, un número o una tecla de función (F1–F12)."
                .to_string(),
        );
    }

    // Shift alone + letter/digit breaks normal uppercase typing.
    if mods == Modifiers::SHIFT && !is_function_key {
        return Err(
            "Agrega Ctrl/Cmd o Alt/Option junto con Shift para no interferir al escribir texto."
                .to_string(),
        );
    }

    // Reject critical OS shortcuts and Copy/Paste/Cut/Undo bindings that conflict with cycling.
    let has_only_super = mods == Modifiers::SUPER || mods == Modifiers::META;
    let has_only_ctrl = mods == Modifiers::CONTROL;
    let has_only_alt = mods == Modifiers::ALT;

    let is_reserved_os = (has_only_super
        && matches!(
            code,
            Code::KeyQ | Code::KeyW | Code::KeyH | Code::KeyM | Code::KeyC | Code::KeyV | Code::KeyX | Code::KeyZ
        ))
        || (has_only_ctrl
            && matches!(code, Code::KeyC | Code::KeyV | Code::KeyX | Code::KeyZ))
        || (has_only_alt && matches!(code, Code::F4))
        || (mods == (Modifiers::CONTROL | Modifiers::ALT) && matches!(code, Code::Delete));

    if is_reserved_os {
        return Err(
            "Esta combinación está reservada por el sistema operativo o entra en conflicto con Copiar/Pegar."
                .to_string(),
        );
    }

    Ok(shortcut)
}

/// Persists configuration to `settings.json` via `tauri-plugin-store`.
pub fn persist_config(app: &AppHandle, config: &AppConfig) -> Result<(), String> {
    let store = app
        .store(SETTINGS_STORE_FILE)
        .map_err(|e| format!("No se pudo abrir settings.json: {e}"))?;
    let val = serde_json::to_value(config)
        .map_err(|e| format!("Error al serializar configuración: {e}"))?;
    store.set(CONFIG_STORE_KEY, val);
    store
        .save()
        .map_err(|e| format!("No se pudo guardar settings.json: {e}"))?;
    Ok(())
}

/// Loads persisted configuration from `settings.json`, falling back to defaults.
pub fn load_persisted_config(app: &AppHandle) -> AppConfig {
    let loaded = app
        .store(SETTINGS_STORE_FILE)
        .ok()
        .and_then(|store| store.get(CONFIG_STORE_KEY))
        .and_then(|val| serde_json::from_value::<AppConfig>(val).ok());

    loaded.unwrap_or_default().sanitize()
}

/// Registers or unregisters the global shortcut according to `config.enabled` and suspension state.
pub fn sync_global_shortcut(
    app: &AppHandle,
    state: &AppState,
    config: &AppConfig,
) -> Result<(), String> {
    let suspended = *state.shortcut_suspended.lock().unwrap();
    let mut active = state.active_shortcut.lock().unwrap();

    // Unregister currently active shortcut if present.
    if let Some(prev_str) = active.take() {
        if let Ok(prev_sc) = Shortcut::from_str(&prev_str) {
            let _ = app.global_shortcut().unregister(prev_sc);
        }
    }

    if !config.enabled || suspended {
        return Ok(());
    }

    let parsed = parse_and_validate_shortcut(&config.shortcut)?;
    app.global_shortcut()
        .register(parsed)
        .map_err(|_| SHORTCUT_CONFLICT_MSG.to_string())?;
    *active = Some(config.shortcut.clone());
    Ok(())
}

/// Atomically switches to a new shortcut, validating OS registration and rolling back on conflict.
fn apply_shortcut_with_rollback(
    app: &AppHandle,
    state: &AppState,
    new_shortcut: &str,
) -> Result<AppConfig, String> {
    let parsed_new = parse_and_validate_shortcut(new_shortcut)?;
    let old_config = state.get_config();
    let old_shortcut_str = old_config.shortcut.clone();

    let mut active = state.active_shortcut.lock().unwrap();

    // Unregister any currently active shortcut before testing the new one.
    if let Some(prev_str) = active.take() {
        if let Ok(prev_sc) = Shortcut::from_str(&prev_str) {
            let _ = app.global_shortcut().unregister(prev_sc);
        }
    }

    // Attempt OS registration to verify availability (even if paused, we test & immediately unregister).
    if app.global_shortcut().register(parsed_new).is_err() {
        // Rollback: restore previous valid shortcut if service is enabled.
        if old_config.enabled {
            if let Ok(old_sc) = Shortcut::from_str(&old_shortcut_str) {
                if app.global_shortcut().register(old_sc).is_ok() {
                    *active = Some(old_shortcut_str);
                }
            }
        }
        *state.shortcut_suspended.lock().unwrap() = false;
        return Err(SHORTCUT_CONFLICT_MSG.to_string());
    }

    if old_config.enabled {
        *active = Some(new_shortcut.to_string());
    } else {
        let _ = app.global_shortcut().unregister(parsed_new);
    }
    drop(active);

    *state.shortcut_suspended.lock().unwrap() = false;

    let mut updated = old_config;
    updated.shortcut = new_shortcut.to_string();
    state.set_config(updated.clone());
    persist_config(app, &updated)?;
    let _ = app.emit("config-updated", &updated);
    Ok(updated)
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.get_config()
}

#[tauri::command]
pub fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let sanitized = config.sanitize();
    let prev = state.get_config();

    // If the shortcut string changed via save_config, validate and apply with rollback first.
    if sanitized.shortcut != prev.shortcut {
        let _ = apply_shortcut_with_rollback(&app, &state, &sanitized.shortcut)?;
    }

    // Sync autostart with the OS if toggled.
    if sanitized.autostart != prev.autostart {
        let autostart_result = if sanitized.autostart {
            app.autolaunch().enable()
        } else {
            app.autolaunch().disable()
        };
        if let Err(err) = autostart_result {
            return Err(format!(
                "No se pudo actualizar el inicio automático del sistema: {err}"
            ));
        }
    }

    // Sync enabled/paused state with OS global shortcut.
    if sanitized.enabled != prev.enabled {
        sync_global_shortcut(&app, &state, &sanitized)?;
    }

    // Reset active cycle session whenever transform order/enablement or normalization changes.
    if sanitized.transforms != prev.transforms
        || sanitized.normalize_special_chars != prev.normalize_special_chars
    {
        state.reset_cycle();
    }

    state.set_config(sanitized.clone());
    persist_config(&app, &sanitized)?;
    refresh_tray_toggle_label(&app, sanitized.enabled);
    let _ = app.emit("config-updated", &sanitized);

    Ok(sanitized)
}

#[tauri::command]
pub fn update_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    shortcut: String,
) -> Result<AppConfig, String> {
    apply_shortcut_with_rollback(&app, &state, shortcut.trim())
}

#[tauri::command]
pub fn reset_default_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppConfig, String> {
    let default = default_shortcut();
    apply_shortcut_with_rollback(&app, &state, &default)
}

#[tauri::command]
pub fn suspend_shortcut(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    *state.shortcut_suspended.lock().unwrap() = true;
    let config = state.get_config();
    sync_global_shortcut(&app, &state, &config)
}

#[tauri::command]
pub fn resume_shortcut(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    *state.shortcut_suspended.lock().unwrap() = false;
    let config = state.get_config();
    sync_global_shortcut(&app, &state, &config)
}

#[tauri::command]
pub fn get_platform_info() -> PlatformInfo {
    PlatformInfo {
        os: std::env::consts::OS.to_string(),
        default_shortcut: default_shortcut(),
        accessibility_trusted: is_accessibility_trusted(),
    }
}

#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    prompt_and_open_accessibility_settings()
}

#[tauri::command]
pub fn preview_transforms(
    sample: String,
    normalize_special_chars: bool,
) -> HashMap<TransformId, String> {
    TransformId::all_default_order()
        .into_iter()
        .map(|id| (id, apply_transform(&sample, id, normalize_special_chars)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcuts_parse_and_validate() {
        assert!(parse_and_validate_shortcut("Super+Alt+Shift+T").is_ok());
        assert!(parse_and_validate_shortcut("Ctrl+Alt+Shift+T").is_ok());
        assert!(parse_and_validate_shortcut("Control+Shift+F9").is_ok());
        assert!(parse_and_validate_shortcut("Shift+F5").is_ok());
    }

    #[test]
    fn rejects_invalid_or_reserved_shortcuts() {
        assert!(parse_and_validate_shortcut("").is_err());
        assert!(parse_and_validate_shortcut("KeyA").is_err());
        assert!(parse_and_validate_shortcut("Enter").is_err());
        assert!(parse_and_validate_shortcut("Shift+A").is_err());
        assert!(parse_and_validate_shortcut("Super+Q").is_err());
        assert!(parse_and_validate_shortcut("Alt+F4").is_err());
        assert!(parse_and_validate_shortcut("Ctrl+C").is_err());
        assert!(parse_and_validate_shortcut("Super+V").is_err());
    }
}
