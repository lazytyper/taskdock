//! DTOs der Aufgabenverwaltung (Detail, Upsert-Eingaben, Schnelleingabe).
//! Zeitstempel: ISO-8601 UTC (`…Z`), Kalendertage: `YYYY-MM-DD` (lokal).

use serde::{Deserialize, Serialize};
use specta::Type;

use super::models::{ItemType, TagRef, TaskStatus};
use super::nlp::DismissedToken;
use super::task_recurrence::{AnchorMode, RecurrenceSpec};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct CategoryRef {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct SubtaskDto {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub is_done: bool,
    pub sort_order: f64,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct TaskReminderDto {
    pub id: String,
    pub trigger_at: String,
    /// Negativ = Minuten vor der Fälligkeit (z. B. `-15`); `None` bei festem Zeitpunkt.
    pub offset_minutes: Option<i32>,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct RecurrenceDto {
    pub id: String,
    pub spec: RecurrenceSpec,
    pub rrule_text: String,
    pub anchor_mode: AnchorMode,
    pub timezone: String,
    pub ends_at: Option<String>,
    pub max_occurrences: Option<u32>,
    pub occurrence_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct TaskDetail {
    pub id: String,
    pub title: String,
    pub description_md: String,
    pub status: TaskStatus,
    /// 0 = keine, 1 = niedrig, 2 = mittel, 3 = hoch
    pub priority: u8,
    pub category: Option<CategoryRef>,
    pub scheduled_date: Option<String>,
    pub due_at: Option<String>,
    pub due_is_all_day: bool,
    pub estimated_minutes: Option<u32>,
    pub pinned: bool,
    pub sort_order: f64,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub tags: Vec<TagRef>,
    pub subtasks: Vec<SubtaskDto>,
    pub reminders: Vec<TaskReminderDto>,
    pub recurrence: Option<RecurrenceDto>,
}

/// Wiederholungsregel einer Aufgabe in Eingaben.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct RecurrenceInput {
    pub spec: RecurrenceSpec,
    pub anchor_mode: AnchorMode,
    pub ends_at: Option<String>,
    pub max_occurrences: Option<u32>,
}

/// Vollständiger Zustand der bearbeitbaren Felder: `None` bzw. leere Listen bedeuten
/// „nicht gesetzt“ und entfernen den bisherigen Wert.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct UpsertTaskInput {
    pub title: String,
    pub description_md: Option<String>,
    /// 0…3
    pub priority: Option<u8>,
    /// Kategorie über Name (wird bei Bedarf angelegt).
    pub category_name: Option<String>,
    /// Tag-Namen (werden bei Bedarf angelegt).
    pub tags: Vec<String>,
    /// Geplanter lokaler Kalendertag `YYYY-MM-DD`.
    pub scheduled_date: Option<String>,
    /// Lokale Uhrzeit `HH:MM` der Fälligkeit; erfordert `scheduled_date`.
    pub due_time: Option<String>,
    pub estimated_minutes: Option<u32>,
    pub pinned: bool,
    /// Erinnerungen in Minuten vor der Fälligkeit (Aufgaben ohne Uhrzeit: bezogen auf 09:00).
    /// Hat Vorrang vor `reminder_date`, sofern nicht leer.
    pub reminder_offsets: Vec<u32>,
    /// Festes Erinnerungsdatum `YYYY-MM-DD` (unabhängig vom Fälligkeitsdatum).
    /// Speichert eine Erinnerung mit `offset_minutes = None`.
    pub reminder_date: Option<String>,
    /// Lokale Uhrzeit `HH:MM` zu `reminder_date` (Standard: 09:00).
    pub reminder_time: Option<String>,
    pub recurrence: Option<RecurrenceInput>,
    /// IANA-Zeitzone des Nutzers (Standard: `Europe/Berlin`).
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct CompleteTaskResult {
    pub task: TaskDetail,
    /// Neu angelegte Folgeinstanz bei wiederkehrenden Aufgaben.
    pub next_task: Option<TaskDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct UndoState {
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct UndoOutcome {
    pub label: String,
    pub task_ids: Vec<String>,
    pub state: UndoState,
}

/// Payload für `submit_quick_input`.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct QuickCaptureCommit {
    pub raw: String,
    /// Lokaler Zeitpunkt (RFC 3339 mit Offset), Bezug für „morgen“ & Co.
    pub now_iso: String,
    /// IANA-Zeitzone, z. B. `Europe/Berlin`.
    pub timezone: String,
    pub dismissed: Vec<DismissedToken>,
    /// Gesetzt: bestehende Aufgabe über die Eingabezeile bearbeiten.
    pub target_id: Option<String>,
    /// UI-Typ-Schalter: erzwingt Aufgabe / Termin / Notiz unabhängig vom Parser-Default.
    pub type_override: Option<ItemType>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct CreatedItemRef {
    pub item_type: ItemType,
    pub id: String,
    pub title: String,
}
