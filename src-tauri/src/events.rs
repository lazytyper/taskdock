//! Vom Backend an alle Fenster gesendete Tauri-Events.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::core::reminders_service::ReminderDto;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DomainEntity {
    Task,
    Event,
    Note,
    Link,
    Taxonomy,
    Reminder,
    Settings,
}

/// Invalidierungs-Signal nach erfolgreichen Schreiboperationen; Fenster laden
/// daraufhin gezielt die betroffenen Abfragen neu.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[tauri_specta(event_name = "domain:changed")]
pub struct DomainChanged {
    pub entity: DomainEntity,
    pub ids: Vec<String>,
}

impl DomainChanged {
    pub fn new(entity: DomainEntity, ids: Vec<String>) -> Self {
        Self { entity, ids }
    }
}

/// Eine Erinnerung ist fällig geworden (zusätzlich zur Betriebssystem-Benachrichtigung);
/// das Frontend zeigt daraus ein Banner mit „Später erinnern“ / „Erledigt“.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[tauri_specta(event_name = "reminder:triggered")]
pub struct ReminderTriggered {
    pub reminder: ReminderDto,
}

/// Wird an das vorgewärmte Quick-Capture-Fenster gesendet, sobald es eingeblendet wird.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, tauri_specta::Event)]
#[tauri_specta(event_name = "quick-capture:opened")]
pub struct QuickCaptureOpened {}
