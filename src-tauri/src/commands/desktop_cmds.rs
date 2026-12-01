//! Desktop-Integration: Status, Monitore, Fenstersteuerung, Autostart, Kürzel-Prüfung.

use tauri::AppHandle;

use super::CmdResult;
use crate::core::desktop::geometry::MonitorGeom;
use crate::core::desktop::shortcuts::{self, ShortcutBinding, ShortcutIssue};
use crate::core::desktop::status::{DesktopStatus, WindowRole};
use crate::desktop;
use crate::error::{ErrorCode, IpcError};

#[tauri::command]
#[specta::specta]
pub async fn get_desktop_status(app: AppHandle) -> CmdResult<DesktopStatus> {
    Ok(desktop::status(&app))
}

#[tauri::command]
#[specta::specta]
pub async fn list_monitors(app: AppHandle) -> CmdResult<Vec<MonitorGeom>> {
    Ok(desktop::monitors(&app))
}

/// Prüft eine geplante Belegung auf Ungültiges, Reserviertes und Doppelbelegungen,
/// ohne etwas zu speichern (Live-Feedback der Einstellungsseite).
#[tauri::command]
#[specta::specta]
pub async fn check_shortcuts(bindings: Vec<ShortcutBinding>) -> CmdResult<Vec<ShortcutIssue>> {
    Ok(shortcuts::validate(&bindings))
}

#[tauri::command]
#[specta::specta]
pub async fn toggle_window(app: AppHandle, target: WindowRole) -> CmdResult<()> {
    match target {
        WindowRole::Main => desktop::toggle_main(&app, false),
        WindowRole::QuickCapture => desktop::open_quick_capture(&app),
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn hide_quick_capture(app: AppHandle) -> CmdResult<()> {
    desktop::hide_quick_capture(&app);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_quick_capture_height(app: AppHandle, height: f64) -> CmdResult<()> {
    desktop::set_quick_capture_height(&app, height);
    Ok(())
}

/// `None`, wenn sich der Zustand auf diesem System nicht ermitteln lässt.
#[tauri::command]
#[specta::specta]
pub async fn get_autostart(app: AppHandle) -> CmdResult<Option<bool>> {
    Ok(desktop::autostart_enabled(&app))
}

#[tauri::command]
#[specta::specta]
pub async fn set_autostart(app: AppHandle, enabled: bool) -> CmdResult<Option<bool>> {
    desktop::set_autostart(&app, enabled).map_err(|message| IpcError {
        code: ErrorCode::PlatformUnsupported,
        message,
        field: None,
    })?;
    Ok(desktop::autostart_enabled(&app))
}
