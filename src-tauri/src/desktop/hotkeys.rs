//! Globale Tastenkürzel (X11, Windows, macOS). Unter Wayland wird nichts registriert;
//! stattdessen steuern die CLI-Flags die laufende Instanz (`--toggle-sidebar`, `--quick-capture`).

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use super::{state::DesktopState, windows};
use crate::core::desktop::capabilities::FeatureSupport;
use crate::core::desktop::shortcuts::{Accelerator, ShortcutAction, ShortcutScope};
use crate::core::desktop::status::{RegistrationState, ShortcutRegistration};
use crate::core::AppCore;

fn dispatch(app: &AppHandle, action: ShortcutAction) {
    match action {
        ShortcutAction::ToggleWindow => windows::toggle_main(app, true),
        ShortcutAction::QuickCapture => windows::open_quick_capture(app),
        _ => {}
    }
}

fn registration(
    action: ShortcutAction,
    state: RegistrationState,
    error: Option<String>,
) -> ShortcutRegistration {
    ShortcutRegistration {
        action,
        state,
        error,
    }
}

/// Registriert alle globalen Kürzel neu und gibt das Ergebnis je Aktion zurück.
pub fn register_all(app: &AppHandle) -> Vec<ShortcutRegistration> {
    let state = app.state::<DesktopState>();
    let supported = state.capabilities.global_shortcuts != FeatureSupport::Unsupported;
    if supported {
        let _ = app.global_shortcut().unregister_all();
    }
    let bindings = app
        .try_state::<AppCore>()
        .and_then(|core| core.get_settings().ok())
        .map(|s| s.shortcuts)
        .unwrap_or_default();

    let result: Vec<ShortcutRegistration> = bindings
        .iter()
        .filter(|b| b.action.scope() == ShortcutScope::Global)
        .map(|binding| {
            let action = binding.action;
            let Some(accelerator) = binding.accelerator.as_deref() else {
                return registration(action, RegistrationState::Disabled, None);
            };
            if !supported {
                return registration(action, RegistrationState::Unsupported, None);
            }
            let Some(parsed) = Accelerator::parse(accelerator) else {
                return registration(action, RegistrationState::Failed, Some("ungültig".into()));
            };
            let outcome = app.global_shortcut().on_shortcut(
                parsed.to_plugin_string().as_str(),
                move |app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        dispatch(app, action);
                    }
                },
            );
            match outcome {
                Ok(()) => registration(action, RegistrationState::Registered, None),
                Err(err) => {
                    tracing::warn!(%err, accelerator, "Globales Kürzel nicht registrierbar");
                    registration(action, RegistrationState::Failed, Some(err.to_string()))
                }
            }
        })
        .collect();
    state.set_shortcuts(result.clone());
    result
}
