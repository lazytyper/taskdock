//! Typisierte App-Einstellungen; gespeichert als Key/JSON-Value in der Tabelle `settings`.

use serde::{Deserialize, Serialize};
use specta::Type;

use super::desktop::shortcuts::{self, ShortcutBinding};
use super::desktop::window_settings::WindowSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    #[default]
    De,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum WeekStart {
    #[default]
    Monday,
    Sunday,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub locale: Locale,
    pub week_start: WeekStart,
    /// Lokaler Erinnerungston im Frontend (kein Cloud-/OS-Sound).
    pub sound_enabled: bool,
    pub window: WindowSettings,
    /// Immer vollständig: genau ein Eintrag je Aktion.
    pub shortcuts: Vec<ShortcutBinding>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::default(),
            locale: Locale::default(),
            week_start: WeekStart::default(),
            sound_enabled: true,
            window: WindowSettings::default(),
            shortcuts: shortcuts::default_bindings(),
        }
    }
}

/// Teil-Update: nur gesetzte Felder werden geschrieben.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct SettingsPatch {
    pub theme: Option<ThemePreference>,
    pub locale: Option<Locale>,
    pub week_start: Option<WeekStart>,
    pub sound_enabled: Option<bool>,
    pub window: Option<WindowSettings>,
    pub shortcuts: Option<Vec<ShortcutBinding>>,
}

pub const KEY_WINDOW: &str = "window";
pub const KEY_SHORTCUTS: &str = "shortcuts";
pub const KEY_THEME: &str = "theme";
pub const KEY_LOCALE: &str = "locale";
pub const KEY_WEEK_START: &str = "week_start";
pub const KEY_SOUND_ENABLED: &str = "sound_enabled";

impl AppSettings {
    /// Baut die Einstellungen aus gespeicherten Key/JSON-Paaren. Unbekannte Keys und
    /// ungültige Werte werden ignoriert (Fallback auf Default), damit eine ältere oder
    /// beschädigte Einstellung die App nie am Start hindert.
    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut settings = Self::default();
        for (key, json) in pairs {
            let applied = match key {
                KEY_THEME => serde_json::from_str(json)
                    .map(|v| settings.theme = v)
                    .is_ok(),
                KEY_LOCALE => serde_json::from_str(json)
                    .map(|v| settings.locale = v)
                    .is_ok(),
                KEY_WEEK_START => serde_json::from_str(json)
                    .map(|v| settings.week_start = v)
                    .is_ok(),
                KEY_SOUND_ENABLED => serde_json::from_str(json)
                    .map(|v| settings.sound_enabled = v)
                    .is_ok(),
                KEY_WINDOW => serde_json::from_str::<WindowSettings>(json)
                    .map(|v| settings.window = v.sanitized())
                    .is_ok(),
                KEY_SHORTCUTS => serde_json::from_str::<Vec<ShortcutBinding>>(json)
                    .map(|v| settings.shortcuts = shortcuts::normalize_lenient(&v))
                    .is_ok(),
                _ => true,
            };
            if !applied {
                tracing::warn!(key, "Ungültiger Einstellungswert ignoriert");
            }
        }
        settings
    }
}

impl SettingsPatch {
    pub fn to_pairs(&self) -> serde_json::Result<Vec<(&'static str, String)>> {
        let mut pairs = Vec::new();
        if let Some(v) = self.theme {
            pairs.push((KEY_THEME, serde_json::to_string(&v)?));
        }
        if let Some(v) = self.locale {
            pairs.push((KEY_LOCALE, serde_json::to_string(&v)?));
        }
        if let Some(v) = self.week_start {
            pairs.push((KEY_WEEK_START, serde_json::to_string(&v)?));
        }
        if let Some(v) = self.sound_enabled {
            pairs.push((KEY_SOUND_ENABLED, serde_json::to_string(&v)?));
        }
        if let Some(v) = &self.window {
            pairs.push((KEY_WINDOW, serde_json::to_string(&v.clone().sanitized())?));
        }
        if let Some(v) = &self.shortcuts {
            pairs.push((
                KEY_SHORTCUTS,
                serde_json::to_string(&shortcuts::normalize_lenient(v))?,
            ));
        }
        Ok(pairs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_values_fall_back_to_defaults() {
        let s = AppSettings::from_pairs([
            (KEY_THEME, "\"dark\""),
            (KEY_LOCALE, "\"klingonisch\""),
            ("unknown", "1"),
        ]);
        assert_eq!(s.theme, ThemePreference::Dark);
        assert_eq!(s.locale, Locale::De);
        assert!(s.sound_enabled);
    }

    #[test]
    fn sound_enabled_roundtrip() {
        let patch = SettingsPatch {
            sound_enabled: Some(false),
            ..Default::default()
        };
        let pairs = patch.to_pairs().unwrap();
        assert_eq!(pairs, vec![(KEY_SOUND_ENABLED, "false".into())]);
        let s = AppSettings::from_pairs(pairs.iter().map(|(k, v)| (*k, v.as_str())));
        assert!(!s.sound_enabled);

        let broken = AppSettings::from_pairs([(KEY_SOUND_ENABLED, "\"laut\"")]);
        assert!(broken.sound_enabled);
    }

    #[test]
    fn desktop_settings_roundtrip_and_repair() {
        let patch = SettingsPatch {
            window: Some(WindowSettings {
                sidebar_width: 9000,
                ..Default::default()
            }),
            shortcuts: Some(vec![ShortcutBinding {
                action: shortcuts::ShortcutAction::ToggleWindow,
                accelerator: Some("ctrl+alt+t".into()),
            }]),
            ..Default::default()
        };
        let pairs = patch.to_pairs().unwrap();
        let s = AppSettings::from_pairs(pairs.iter().map(|(k, v)| (*k, v.as_str())));
        assert_eq!(s.window.sidebar_width, 440);
        assert_eq!(s.shortcuts.len(), shortcuts::ShortcutAction::ALL.len());
        assert_eq!(s.shortcuts[0].accelerator.as_deref(), Some("Ctrl+Alt+T"));

        let broken = AppSettings::from_pairs([(KEY_WINDOW, "{kaputt"), (KEY_SHORTCUTS, "42")]);
        assert_eq!(broken, AppSettings::default());
    }
}
