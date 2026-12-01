//! Typisierte App-Einstellungen; gespeichert als Key/JSON-Value in der Tabelle `settings`.

use serde::{Deserialize, Serialize};
use specta::Type;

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

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub locale: Locale,
    pub week_start: WeekStart,
}

/// Teil-Update: nur gesetzte Felder werden geschrieben.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct SettingsPatch {
    pub theme: Option<ThemePreference>,
    pub locale: Option<Locale>,
    pub week_start: Option<WeekStart>,
}

pub const KEY_THEME: &str = "theme";
pub const KEY_LOCALE: &str = "locale";
pub const KEY_WEEK_START: &str = "week_start";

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
    }
}
