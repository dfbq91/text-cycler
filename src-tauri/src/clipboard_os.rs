use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use unicode_segmentation::UnicodeSegmentation;

use crate::cycler::AppState;

/// Deterministic timing delays calibrated for cross-platform reliability
/// (VS Code / Electron / Chrome / native editors — Sections 3.4 & 6).
const POST_COPY_DELAY_MS: u64 = 35;
const POST_COPY_RETRY_DELAY_MS: u64 = 35;
const PRE_PASTE_DELAY_MS: u64 = 40;
const POST_PASTE_DELAY_MS: u64 = 30;
const CLIPBOARD_RESTORE_DELAY_MS: u64 = 150;
const MAX_RESELECT_GRAPHEMES: usize = 500;

/// Checks macOS Accessibility trust (`AXIsProcessTrusted()`). Always `true` on Windows/Linux.
pub fn is_accessibility_trusted() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos_accessibility_client::accessibility::application_is_trusted()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Prompts macOS Accessibility permission and opens System Settings → Privacy & Security → Accessibility.
pub fn prompt_and_open_accessibility_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = macos_accessibility_client::accessibility::application_is_trusted_with_prompt();
        std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn()
            .map_err(|e| format!("No se pudo abrir Ajustes del Sistema: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(())
    }
}

fn enigo_settings() -> Settings {
    Settings {
        open_prompt_to_get_permissions: false,
        independent_of_keyboard_state: true,
        ..Settings::default()
    }
}

/// Logically releases modifier keys before synthetic injection on Windows/Linux so physically
/// held shortcut modifiers do not corrupt Copy, Paste, or re-selection (Section 6).
/// On macOS, `independent_of_keyboard_state: true` already isolates events via a Private CGEventSource.
fn release_all_modifiers(enigo: &mut Enigo) {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = enigo.key(Key::Shift, Direction::Release);
        let _ = enigo.key(Key::Control, Direction::Release);
        let _ = enigo.key(Key::Alt, Direction::Release);
        let _ = enigo.key(Key::Meta, Direction::Release);
    }
    #[cfg(target_os = "macos")]
    let _ = enigo;
}

#[cfg(target_os = "macos")]
fn primary_modifier() -> Key {
    Key::Meta
}

#[cfg(not(target_os = "macos"))]
fn primary_modifier() -> Key {
    Key::Control
}

fn simulate_copy_sync() -> Result<(), String> {
    let mut enigo =
        Enigo::new(&enigo_settings()).map_err(|e| format!("Failed to init enigo: {e}"))?;
    release_all_modifiers(&mut enigo);
    let modifier = primary_modifier();
    enigo
        .key(modifier, Direction::Press)
        .map_err(|e| format!("Copy modifier press failed: {e}"))?;
    enigo
        .key(Key::Unicode('c'), Direction::Click)
        .map_err(|e| format!("Copy key click failed: {e}"))?;
    enigo
        .key(modifier, Direction::Release)
        .map_err(|e| format!("Copy modifier release failed: {e}"))?;
    Ok(())
}

fn simulate_paste_sync() -> Result<(), String> {
    let mut enigo =
        Enigo::new(&enigo_settings()).map_err(|e| format!("Failed to init enigo: {e}"))?;
    release_all_modifiers(&mut enigo);
    let modifier = primary_modifier();
    enigo
        .key(modifier, Direction::Press)
        .map_err(|e| format!("Paste modifier press failed: {e}"))?;
    enigo
        .key(Key::Unicode('v'), Direction::Click)
        .map_err(|e| format!("Paste key click failed: {e}"))?;
    enigo
        .key(modifier, Direction::Release)
        .map_err(|e| format!("Paste modifier release failed: {e}"))?;
    Ok(())
}

/// Re-selects the just-pasted single-line text using `Shift + LeftArrow` so pressing
/// the global shortcut repeatedly cycles seamlessly without manually re-selecting.
fn simulate_reselect_sync(grapheme_count: usize) -> Result<(), String> {
    if grapheme_count == 0 || grapheme_count > MAX_RESELECT_GRAPHEMES {
        return Ok(());
    }
    let mut enigo =
        Enigo::new(&enigo_settings()).map_err(|e| format!("Failed to init enigo: {e}"))?;
    release_all_modifiers(&mut enigo);
    enigo
        .key(Key::Shift, Direction::Press)
        .map_err(|e| format!("Reselect shift press failed: {e}"))?;
    for _ in 0..grapheme_count {
        enigo
            .key(Key::LeftArrow, Direction::Click)
            .map_err(|e| format!("Reselect left arrow failed: {e}"))?;
    }
    enigo
        .key(Key::Shift, Direction::Release)
        .map_err(|e| format!("Reselect shift release failed: {e}"))?;
    Ok(())
}

/// Dispatches a short, non-blocking keyboard synthesis closure onto Tauri's main thread.
/// Required on macOS because `enigo` queries HIToolbox input sources which assert main-thread execution.
async fn run_on_main_thread_async<F>(app: &AppHandle, action: F) -> Result<(), String>
where
    F: FnOnce() -> Result<(), String> + Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(action());
    })
    .map_err(|e| format!("Failed to schedule main thread task: {e}"))?;

    rx.await
        .map_err(|_| "Main thread keyboard task was cancelled".to_string())?
}

fn is_sentinel(text: &str) -> bool {
    text.starts_with("__TEXT_CYCLER_SENTINEL_") && text.ends_with("__")
}

/// Restores any pending backed-up clipboard content immediately.
fn restore_backup_now(app: &AppHandle, state: &AppState) {
    let saved = state.clipboard_backup.lock().unwrap().saved_text.take();
    if let Some(prev) = saved {
        let _ = app.clipboard().write_text(prev);
    }
}

/// Full hotpath executed whenever the global shortcut is triggered (Section 2.2).
pub async fn handle_cycle_trigger(app: AppHandle) {
    let state = app.state::<AppState>();

    // Serialize concurrent rapid hotkey presses (Section 3.4).
    let _exec_guard = state.execution_lock.lock().await;

    let config = state.get_config();
    if !config.enabled {
        return;
    }

    let enabled_transforms = config.enabled_transforms();
    if enabled_transforms.is_empty() {
        return;
    }

    if !is_accessibility_trusted() {
        let _ = app.emit("accessibility-required", ());
        return;
    }

    // Step 1: Back up current clipboard only if no un-restored backup is already held.
    let current_gen = {
        let mut backup = state.clipboard_backup.lock().unwrap();
        backup.generation = backup.generation.wrapping_add(1);
        if backup.saved_text.is_none() {
            if let Ok(existing) = app.clipboard().read_text() {
                if !is_sentinel(&existing) {
                    backup.saved_text = Some(existing);
                }
            }
        }
        backup.generation
    };

    // Place a unique sentinel marker before Copy so we can reliably tell if text was selected.
    let sentinel = format!("__TEXT_CYCLER_SENTINEL_{current_gen}__");
    if app.clipboard().write_text(sentinel.clone()).is_err() {
        restore_backup_now(&app, &state);
        return;
    }

    // Step 2: Simulate Copy (Cmd+C / Ctrl+C) + deterministic wait.
    if run_on_main_thread_async(&app, simulate_copy_sync)
        .await
        .is_err()
    {
        restore_backup_now(&app, &state);
        return;
    }

    tokio::time::sleep(Duration::from_millis(POST_COPY_DELAY_MS)).await;

    // Step 3: Read captured selection (with one brief retry for slower Electron apps).
    let mut captured = app.clipboard().read_text().ok();
    if captured
        .as_deref()
        .is_none_or(|t| t.is_empty() || t == sentinel)
    {
        tokio::time::sleep(Duration::from_millis(POST_COPY_RETRY_DELAY_MS)).await;
        captured = app.clipboard().read_text().ok();
    }

    let Some(captured_text) = captured.filter(|t| !t.is_empty() && t != &sentinel) else {
        // Nothing was selected: abort cleanly and restore user's original clipboard.
        restore_backup_now(&app, &state);
        return;
    };

    // Steps 4 & 5: Evaluate cycle session and compute output from `original_text`.
    let result = {
        let mut engine = state.engine.lock().unwrap();
        engine.advance(
            &captured_text,
            &enabled_transforms,
            config.normalize_special_chars,
        )
    };

    let Some(cycle_result) = result else {
        restore_backup_now(&app, &state);
        return;
    };

    // Step 6: Write output to clipboard + deterministic pre-paste wait + Simulate Paste.
    if app
        .clipboard()
        .write_text(cycle_result.output_text.clone())
        .is_err()
    {
        restore_backup_now(&app, &state);
        return;
    }

    tokio::time::sleep(Duration::from_millis(PRE_PASTE_DELAY_MS)).await;

    if run_on_main_thread_async(&app, simulate_paste_sync)
        .await
        .is_err()
    {
        restore_backup_now(&app, &state);
        return;
    }

    // Re-select single-line pasted output so consecutive presses cycle automatically.
    if !cycle_result.output_text.contains('\n') && !cycle_result.output_text.contains('\r') {
        let grapheme_count = cycle_result.output_text.graphemes(true).count();
        if grapheme_count > 0 && grapheme_count <= MAX_RESELECT_GRAPHEMES {
            tokio::time::sleep(Duration::from_millis(POST_PASTE_DELAY_MS)).await;
            let _ = run_on_main_thread_async(&app, move || simulate_reselect_sync(grapheme_count))
                .await;
        }
    }

    // Step 7: Restore original clipboard asynchronously after a safe 150 ms delay.
    if config.restore_clipboard {
        let app_for_restore = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(CLIPBOARD_RESTORE_DELAY_MS)).await;
            let state = app_for_restore.state::<AppState>();
            let text_to_restore = {
                let mut backup = state.clipboard_backup.lock().unwrap();
                if backup.generation == current_gen {
                    backup.saved_text.take()
                } else {
                    None
                }
            };
            if let Some(prev) = text_to_restore {
                let _ = app_for_restore.clipboard().write_text(prev);
            }
        });
    } else {
        state.clipboard_backup.lock().unwrap().saved_text = None;
    }
}
