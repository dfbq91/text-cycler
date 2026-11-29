mod clipboard_os;
mod commands;
mod cycler;
mod transformer;
mod tray;

use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::ShortcutState;

use crate::clipboard_os::handle_cycle_trigger;
use crate::commands::{
    get_config, get_platform_info, load_persisted_config, open_accessibility_settings,
    preview_transforms, reset_default_shortcut, resume_shortcut, save_config, suspend_shortcut,
    sync_global_shortcut, update_shortcut,
};
use crate::cycler::AppState;
use crate::tray::{setup_tray, show_main_window, TrayMenuState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            handle_cycle_trigger(app_handle).await;
                        });
                    }
                })
                .build(),
        )
        .manage(TrayMenuState::default())
        .setup(|app| {
            // Hide the app from the macOS Dock and app switcher so it lives in the menu bar only.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle();
            let mut config = load_persisted_config(handle);
            if let Ok(os_autostart) = handle.autolaunch().is_enabled() {
                config.autostart = os_autostart;
            }
            let initial_enabled = config.enabled;

            app.manage(AppState::new(config.clone()));

            // Build native System Tray (Section 5.2).
            setup_tray(handle, initial_enabled)?;

            // Register saved global shortcut if active.
            let state = app.state::<AppState>();
            if let Err(err) = sync_global_shortcut(handle, &state, &config) {
                eprintln!("[text-cycler] Warning: initial shortcut registration failed: {err}");
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Keep app running in background via System Tray instead of quitting (Section 5.2).
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            update_shortcut,
            reset_default_shortcut,
            suspend_shortcut,
            resume_shortcut,
            get_platform_info,
            open_accessibility_settings,
            preview_transforms,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Text Cycler Tauri application");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } = event
        {
            show_main_window(app_handle);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}
