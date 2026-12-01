//! Laufzeitstatus der Desktop-Integration, wie ihn die Settings-UI anzeigt.

use serde::{Deserialize, Serialize};
use specta::Type;

use super::capabilities::DesktopCapabilities;
use super::shortcuts::ShortcutAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TrayState {
    Active,
    /// Kein Tray-Host (z. B. GNOME ohne AppIndicator-Erweiterung) oder Erstellung fehlgeschlagen.
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RegistrationState {
    Registered,
    /// Registrierung abgelehnt, z. B. weil ein anderes Programm das Kürzel belegt.
    Failed,
    /// Auf dieser Sitzung nicht möglich (Wayland); Fallback: CLI-Befehl.
    Unsupported,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ShortcutRegistration {
    pub action: ShortcutAction,
    pub state: RegistrationState,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct DesktopStatus {
    pub capabilities: DesktopCapabilities,
    pub tray: TrayState,
    pub shortcuts: Vec<ShortcutRegistration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    Main,
    QuickCapture,
}
