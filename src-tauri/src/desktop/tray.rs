//! System-Tray mit Menü (Öffnen/Ausblenden, Schnell erfassen, Beenden).

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use super::{platform, windows};
use crate::core::settings::Locale;
use crate::core::AppCore;

const TRAY_ID: &str = "taskdock";
const ID_TOGGLE: &str = "toggle";
const ID_QUICK_CAPTURE: &str = "quick_capture";
const ID_QUIT: &str = "quit";

struct Labels {
    toggle: &'static str,
    quick_capture: &'static str,
    quit: &'static str,
}

fn labels(locale: Locale) -> Labels {
    match locale {
        Locale::De => Labels {
            toggle: "Öffnen / Ausblenden",
            quick_capture: "Schnell erfassen",
            quit: "Beenden",
        },
        Locale::En => Labels {
            toggle: "Open / Hide",
            quick_capture: "Quick capture",
            quit: "Quit",
        },
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let locale = app
        .try_state::<AppCore>()
        .and_then(|core| core.get_settings().ok())
        .map(|s| s.locale)
        .unwrap_or_default();
    let l = labels(locale);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, ID_TOGGLE, l.toggle, true, None::<&str>)?,
            &MenuItem::with_id(app, ID_QUICK_CAPTURE, l.quick_capture, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, ID_QUIT, l.quit, true, None::<&str>)?,
        ],
    )
}

/// Legt das Tray-Symbol an. `false`, wenn kein Tray-Host läuft oder die Erstellung scheitert;
/// dann beendet das Schließen des Hauptfensters die App regulär.
pub fn setup(app: &AppHandle) -> bool {
    if !platform::tray_host_available() {
        tracing::warn!("Kein Tray-Host (StatusNotifierWatcher) gefunden – Tray deaktiviert");
        return false;
    }
    let result = (|| -> tauri::Result<()> {
        let mut builder = TrayIconBuilder::with_id(TRAY_ID)
            .tooltip("TaskDock")
            .menu(&build_menu(app)?)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id().as_ref() {
                ID_TOGGLE => windows::toggle_main(app, false),
                ID_QUICK_CAPTURE => windows::open_quick_capture(app),
                ID_QUIT => windows::quit_app(app),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    windows::toggle_main(tray.app_handle(), false);
                }
            });
        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }
        builder.build(app)?;
        Ok(())
    })();
    match result {
        Ok(()) => true,
        Err(err) => {
            tracing::warn!(%err, "Tray konnte nicht erstellt werden");
            false
        }
    }
}

/// Aktualisiert die Menütexte, z. B. nach einem Sprachwechsel.
pub fn refresh_labels(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}
