//! Einstellungen zu Fenstermodus und Sidebar sowie der zuletzt gemerkte Fensterzustand.

use serde::{Deserialize, Serialize};
use specta::Type;

use super::geometry::Rect;

pub const SIDEBAR_MIN_WIDTH: u32 = 280;
pub const SIDEBAR_MAX_WIDTH: u32 = 440;
pub const SIDEBAR_DEFAULT_WIDTH: u32 = 340;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    #[default]
    Normal,
    Sidebar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DockSide {
    Left,
    #[default]
    Right,
}

/// Nutzereinstellungen für das Hauptfenster. Wirkung je Plattform siehe
/// [`super::capabilities::DesktopCapabilities`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct WindowSettings {
    pub mode: WindowMode,
    pub side: DockSide,
    /// Breite der Sidebar in logischen Pixeln (`280..=440`).
    pub sidebar_width: u32,
    pub always_on_top: bool,
    /// Sidebar beim Verlust des Fokus automatisch ausblenden.
    pub auto_hide: bool,
    /// Ausgeblendete Sidebar erscheint, wenn der Mauszeiger den Bildschirmrand berührt.
    pub edge_reveal: bool,
    /// Bevorzugter Monitor (`MonitorInfo::id`); `None` = Monitor, auf dem das Fenster liegt.
    pub monitor: Option<String>,
    /// Schließen versteckt das Fenster im Tray statt die App zu beenden.
    pub close_to_tray: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            mode: WindowMode::Normal,
            side: DockSide::Right,
            sidebar_width: SIDEBAR_DEFAULT_WIDTH,
            always_on_top: false,
            auto_hide: false,
            edge_reveal: false,
            monitor: None,
            close_to_tray: true,
        }
    }
}

pub fn clamp_sidebar_width(width: u32) -> u32 {
    width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

impl WindowSettings {
    /// Bringt Werte in den gültigen Bereich (z. B. aus einer manuell editierten Datenbank).
    pub fn sanitized(mut self) -> Self {
        self.sidebar_width = clamp_sidebar_width(self.sidebar_width);
        if self.monitor.as_deref().is_some_and(|m| m.trim().is_empty()) {
            self.monitor = None;
        }
        self
    }
}

/// Vom Backend gemerkter Zustand; wird nicht über die Settings-UI geschrieben.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct WindowState {
    /// Letzte Position/Größe des normalen Fensters (physische Pixel).
    pub normal: Option<Rect>,
    pub normal_maximized: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_clamps_width_and_empty_monitor() {
        let s = WindowSettings {
            sidebar_width: 9999,
            monitor: Some("  ".into()),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.sidebar_width, SIDEBAR_MAX_WIDTH);
        assert_eq!(s.monitor, None);
        assert_eq!(clamp_sidebar_width(10), SIDEBAR_MIN_WIDTH);
    }

    #[test]
    fn partial_json_uses_defaults() {
        let s: WindowSettings =
            serde_json::from_str(r#"{"mode":"sidebar","side":"left"}"#).unwrap();
        assert_eq!(s.mode, WindowMode::Sidebar);
        assert_eq!(s.side, DockSide::Left);
        assert_eq!(s.sidebar_width, SIDEBAR_DEFAULT_WIDTH);
        assert!(s.close_to_tray);
    }
}
