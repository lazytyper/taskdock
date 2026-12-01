//! Laufzeit-Erkennung (`capabilities_probe` aus der Architektur): Sitzungstyp und Tray-Host.

use crate::core::desktop::capabilities::{self, DesktopCapabilities};

pub fn detect_capabilities() -> DesktopCapabilities {
    capabilities::detect(std::env::consts::OS, |key| std::env::var(key).ok())
}

/// Läuft ein Tray-Host (StatusNotifierWatcher am Session-Bus)? Bei Fehlern der
/// Abfrage wird optimistisch `true` geliefert; die Tray-Erstellung selbst entscheidet dann.
#[cfg(target_os = "linux")]
pub fn tray_host_available() -> bool {
    use zbus::blocking::{fdo::DBusProxy, Connection};

    let check = || -> zbus::Result<bool> {
        let connection = Connection::session()?;
        let proxy = DBusProxy::new(&connection)?;
        for name in [
            "org.kde.StatusNotifierWatcher",
            "org.freedesktop.StatusNotifierWatcher",
        ] {
            let name = zbus::names::BusName::try_from(name)?;
            if proxy.name_has_owner(name)? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    match check() {
        Ok(found) => found,
        Err(err) => {
            tracing::debug!(%err, "Tray-Host-Abfrage fehlgeschlagen – nehme an, dass einer läuft");
            true
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn tray_host_available() -> bool {
    true
}
