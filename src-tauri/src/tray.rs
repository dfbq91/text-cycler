use std::sync::Mutex;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
#[cfg(not(target_os = "macos"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::commands::{persist_config, sync_global_shortcut};
use crate::cycler::AppState;

const MENU_OPEN_SETTINGS: &str = "open_settings";
const MENU_TOGGLE_PAUSE: &str = "toggle_pause";
const MENU_QUIT: &str = "quit";

/// Holds references to dynamic System Tray menu items so their labels stay synced with state.
pub struct TrayMenuState {
    pub toggle_item: Mutex<Option<MenuItem<Wry>>>,
}

impl Default for TrayMenuState {
    fn default() -> Self {
        Self {
            toggle_item: Mutex::new(None),
        }
    }
}

pub fn toggle_label(enabled: bool) -> &'static str {
    if enabled {
        "Pausar atajo"
    } else {
        "Reanudar atajo"
    }
}

/// Updates the System Tray pause/resume menu item label to reflect the current enabled state.
pub fn refresh_tray_toggle_label(app: &AppHandle, enabled: bool) {
    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        if let Some(item) = tray_state.toggle_item.lock().unwrap().as_ref() {
            let _ = item.set_text(toggle_label(enabled));
        }
    }
}

/// Reveals, unminimizes, and focuses the main configuration window.
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Builds the native System Tray icon and context menu (Section 5.2).
pub fn setup_tray(app: &AppHandle, initial_enabled: bool) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(
        app,
        MENU_OPEN_SETTINGS,
        "Abrir configuración",
        true,
        None::<&str>,
    )?;
    let toggle_item = MenuItem::with_id(
        app,
        MENU_TOGGLE_PAUSE,
        toggle_label(initial_enabled),
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, "Salir", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&open_item, &toggle_item, &separator, &quit_item])?;

    if let Some(tray_state) = app.try_state::<TrayMenuState>() {
        *tray_state.toggle_item.lock().unwrap() = Some(toggle_item);
    }

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("Text Cycler")
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_OPEN_SETTINGS => show_main_window(app),
            MENU_TOGGLE_PAUSE => handle_tray_toggle_pause(app),
            MENU_QUIT => {
                let _ = app.global_shortcut().unregister_all();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            #[cfg(not(target_os = "macos"))]
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
            #[cfg(target_os = "macos")]
            let _ = (tray, event);
        });

    #[cfg(target_os = "macos")]
    {
        builder = builder
            .icon_templated(tauri::include_image!("icons/tray-icon.png"))
            .show_menu_on_left_click(true);
    }

    #[cfg(not(target_os = "macos"))]
    {
        builder = builder
            .icon(tauri::include_image!("icons/32x32.png"))
            .show_menu_on_left_click(false);
    }

    builder.build(app)?;
    Ok(())
}

fn handle_tray_toggle_pause(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut updated = state.get_config();
    updated.enabled = !updated.enabled;

    if sync_global_shortcut(app, &state, &updated).is_ok() {
        state.set_config(updated.clone());
        let _ = persist_config(app, &updated);
        refresh_tray_toggle_label(app, updated.enabled);
        let _ = app.emit("config-updated", &updated);
    }
}
