//! Erkennung der Desktop-Sitzung (X11/Wayland/…) und daraus abgeleitete, ehrliche
//! Feature-Matrix. Die Funktionen sind rein (Umgebung wird injiziert) und damit testbar.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DisplayServer {
    X11,
    Wayland,
    /// Wayland-Sitzung, in der die App per `GDK_BACKEND=x11` als X11-Client läuft.
    Xwayland,
    Windows,
    Macos,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FeatureSupport {
    /// Funktioniert wie beschrieben.
    Supported,
    /// Je nach Compositor/Fenstermanager; wird versucht, aber nicht garantiert.
    Limited,
    /// Wird nicht versucht (technisch nicht möglich oder wirkungslos).
    Unsupported,
}

/// Hinweis-Codes; die Texte stehen in den i18n-Messages der UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DesktopHint {
    WaylandNoPositioning,
    WaylandNoGlobalShortcuts,
    WaylandAlwaysOnTopLimited,
    WaylandNoEdgeReveal,
    XwaylandGlobalShortcutsLimited,
    UnknownSession,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DesktopCapabilities {
    pub display_server: DisplayServer,
    pub os: String,
    /// Darf die App Fenster selbst auf Bildschirmkoordinaten setzen und lesen?
    pub window_positioning: bool,
    pub always_on_top: FeatureSupport,
    pub global_shortcuts: FeatureSupport,
    /// Mauszeiger-Abfrage für „am Bildschirmrand einblenden“.
    pub edge_reveal: bool,
    /// Muss der Nutzer Tastenkürzel im Desktop selbst auf CLI-Befehle legen?
    pub needs_cli_shortcut_fallback: bool,
    pub hints: Vec<DesktopHint>,
}

/// Erkennt die Sitzung aus Betriebssystem und Umgebungsvariablen.
pub fn detect(os: &str, env: impl Fn(&str) -> Option<String>) -> DesktopCapabilities {
    let non_empty = |key: &str| env(key).filter(|v| !v.trim().is_empty());
    let display_server = match os {
        "windows" => DisplayServer::Windows,
        "macos" => DisplayServer::Macos,
        "linux" | "freebsd" | "netbsd" | "openbsd" | "dragonfly" => {
            let session = non_empty("XDG_SESSION_TYPE").map(|v| v.to_ascii_lowercase());
            let wayland_session = session.as_deref() == Some("wayland")
                || (session.is_none() && non_empty("WAYLAND_DISPLAY").is_some());
            let forced_x11 = non_empty("GDK_BACKEND")
                .is_some_and(|v| v.split(',').next().is_some_and(|b| b.trim() == "x11"));
            if wayland_session && forced_x11 {
                DisplayServer::Xwayland
            } else if wayland_session {
                DisplayServer::Wayland
            } else if session.as_deref() == Some("x11") || non_empty("DISPLAY").is_some() {
                DisplayServer::X11
            } else {
                DisplayServer::Unknown
            }
        }
        _ => DisplayServer::Unknown,
    };
    from_display_server(os, display_server)
}

pub fn from_display_server(os: &str, display_server: DisplayServer) -> DesktopCapabilities {
    let (window_positioning, always_on_top, global_shortcuts, edge_reveal, hints) =
        match display_server {
            DisplayServer::Wayland => (
                false,
                FeatureSupport::Limited,
                FeatureSupport::Unsupported,
                false,
                vec![
                    DesktopHint::WaylandNoPositioning,
                    DesktopHint::WaylandNoGlobalShortcuts,
                    DesktopHint::WaylandAlwaysOnTopLimited,
                    DesktopHint::WaylandNoEdgeReveal,
                ],
            ),
            DisplayServer::Xwayland => (
                true,
                FeatureSupport::Limited,
                FeatureSupport::Unsupported,
                false,
                vec![
                    DesktopHint::XwaylandGlobalShortcutsLimited,
                    DesktopHint::WaylandNoEdgeReveal,
                ],
            ),
            DisplayServer::X11 => (
                true,
                FeatureSupport::Supported,
                FeatureSupport::Supported,
                true,
                vec![],
            ),
            DisplayServer::Windows => (
                true,
                FeatureSupport::Supported,
                FeatureSupport::Supported,
                true,
                vec![],
            ),
            DisplayServer::Macos => (
                true,
                FeatureSupport::Supported,
                FeatureSupport::Supported,
                true,
                vec![],
            ),
            DisplayServer::Unknown => (
                false,
                FeatureSupport::Limited,
                FeatureSupport::Limited,
                false,
                vec![DesktopHint::UnknownSession],
            ),
        };
    DesktopCapabilities {
        display_server,
        os: os.to_string(),
        window_positioning,
        always_on_top,
        global_shortcuts,
        edge_reveal,
        needs_cli_shortcut_fallback: global_shortcuts != FeatureSupport::Supported,
        hints,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn caps(os: &str, vars: &[(&str, &str)]) -> DesktopCapabilities {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        detect(os, |k| map.get(k).cloned())
    }

    #[test]
    fn x11_session_has_full_support() {
        let c = caps("linux", &[("XDG_SESSION_TYPE", "x11"), ("DISPLAY", ":0")]);
        assert_eq!(c.display_server, DisplayServer::X11);
        assert!(c.window_positioning && c.edge_reveal);
        assert_eq!(c.global_shortcuts, FeatureSupport::Supported);
        assert!(!c.needs_cli_shortcut_fallback);
        assert!(c.hints.is_empty());
    }

    #[test]
    fn display_without_session_type_is_x11() {
        assert_eq!(
            caps("linux", &[("DISPLAY", ":1")]).display_server,
            DisplayServer::X11
        );
    }

    #[test]
    fn wayland_disables_positioning_and_global_shortcuts_honestly() {
        let c = caps(
            "linux",
            &[
                ("XDG_SESSION_TYPE", "wayland"),
                ("WAYLAND_DISPLAY", "wayland-0"),
                ("DISPLAY", ":0"),
            ],
        );
        assert_eq!(c.display_server, DisplayServer::Wayland);
        assert!(!c.window_positioning && !c.edge_reveal);
        assert_eq!(c.global_shortcuts, FeatureSupport::Unsupported);
        assert_eq!(c.always_on_top, FeatureSupport::Limited);
        assert!(c.needs_cli_shortcut_fallback);
        assert!(c.hints.contains(&DesktopHint::WaylandNoPositioning));
    }

    #[test]
    fn wayland_detected_via_display_when_session_type_missing() {
        let c = caps("linux", &[("WAYLAND_DISPLAY", "wayland-1")]);
        assert_eq!(c.display_server, DisplayServer::Wayland);
    }

    #[test]
    fn forced_x11_backend_on_wayland_is_xwayland() {
        let c = caps(
            "linux",
            &[
                ("XDG_SESSION_TYPE", "wayland"),
                ("GDK_BACKEND", "x11,wayland"),
                ("DISPLAY", ":0"),
            ],
        );
        assert_eq!(c.display_server, DisplayServer::Xwayland);
        assert!(c.window_positioning);
        assert_eq!(c.global_shortcuts, FeatureSupport::Unsupported);
    }

    #[test]
    fn empty_values_are_ignored_and_unknown_is_conservative() {
        let c = caps("linux", &[("XDG_SESSION_TYPE", " "), ("DISPLAY", "")]);
        assert_eq!(c.display_server, DisplayServer::Unknown);
        assert!(!c.window_positioning);
        assert!(c.hints.contains(&DesktopHint::UnknownSession));
    }

    #[test]
    fn windows_and_macos() {
        assert_eq!(caps("windows", &[]).display_server, DisplayServer::Windows);
        let mac = caps("macos", &[]);
        assert_eq!(mac.display_server, DisplayServer::Macos);
        assert!(mac.window_positioning);
        assert_eq!(caps("plan9", &[]).display_server, DisplayServer::Unknown);
    }
}
