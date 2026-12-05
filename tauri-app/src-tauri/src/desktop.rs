//! SYS7 desktop integration: tray icon, close-to-tray and OS autostart.
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, Runtime};

static MINIMIZE_TO_TRAY: AtomicBool = AtomicBool::new(false);

/// Test recorders, keyed by the app's data root because IPC tests run in parallel.
#[cfg(test)]
static TRAY_CALLS: std::sync::Mutex<Vec<(std::path::PathBuf, bool)>> =
    std::sync::Mutex::new(Vec::new());
#[cfg(test)]
static AUTOSTART_CALLS: std::sync::Mutex<Vec<(std::path::PathBuf, bool)>> =
    std::sync::Mutex::new(Vec::new());

#[cfg(test)]
pub fn recorded_minimize_to_tray(scope: &Path) -> Option<bool> {
    let calls = TRAY_CALLS.lock().unwrap();
    calls.iter().rev().find(|(root, _)| root == scope).map(|(_, on)| *on)
}

#[cfg(test)]
pub fn recorded_autostart(scope: &Path) -> Vec<bool> {
    let calls = AUTOSTART_CALLS.lock().unwrap();
    calls.iter().filter(|(root, _)| root == scope).map(|(_, on)| *on).collect()
}

/// `scope` is the data root of the calling app instance (only used by test recording).
pub fn set_minimize_to_tray(scope: &Path, enabled: bool) {
    #[cfg(test)]
    TRAY_CALLS.lock().unwrap().push((scope.to_path_buf(), enabled));
    let _ = scope;
    MINIMIZE_TO_TRAY.store(enabled, Ordering::SeqCst);
}

pub fn minimize_to_tray() -> bool {
    MINIMIZE_TO_TRAY.load(Ordering::SeqCst)
}

/// Registers or removes the OS autostart entry. Tests record the call instead.
pub fn apply_autostart(scope: &Path, enabled: bool) -> Result<(), String> {
    #[cfg(test)]
    {
        AUTOSTART_CALLS.lock().unwrap().push((scope.to_path_buf(), enabled));
        Ok(())
    }
    #[cfg(not(test))]
    {
        let _ = scope;
        ccs_core::autostart::set_enabled(enabled)
    }
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Tray icon with "Öffnen" and "Beenden"; left click restores the window.
pub fn install_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let open = MenuItem::with_id(app, "tray-open", "CastingCouch öffnen", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", "Beenden", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("CastingCouch")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-open" => show_main_window(app),
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
