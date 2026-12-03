//! Domänen-DTOs, die per tauri-specta als TypeScript-Typen exportiert werden.
//! Zeitstempel: ISO-8601 UTC (`…Z`), Kalendertage: `YYYY-MM-DD`.

use serde::{Deserialize, Serialize};
use specta::Type;

mod links;
mod notes;
mod search;
mod taxonomy;

pub use links::*;
pub use notes::*;
pub use search::*;
pub use taxonomy::*;

use super::task_models::CategoryRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ItemType {
    Task,
    Event,
    Note,
    Link,
}

impl ItemType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Event => "event",
            Self::Note => "note",
            Self::Link => "link",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "task" => Some(Self::Task),
            "event" => Some(Self::Event),
            "note" => Some(Self::Note),
            "link" => Some(Self::Link),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Open,
    InProgress,
    Done,
    Canceled,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::Canceled => "canceled",
        }
    }

    /// Erledigt oder abgebrochen (liegt im Archiv).
    pub fn is_closed(self) -> bool {
        matches!(self, Self::Done | Self::Canceled)
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "open" => Some(Self::Open),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            "canceled" => Some(Self::Canceled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskScope {
    /// `open` und `in_progress`
    #[default]
    Open,
    /// `done` und `canceled`
    Closed,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskSort {
    /// Angeheftet, Priorität, Fälligkeit, manuelle Reihenfolge.
    #[default]
    Smart,
    /// Angeheftet, dann ausschließlich die per Drag-and-drop gesetzte Reihenfolge.
    Manual,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct TaskFilter {
    pub scope: TaskScope,
    /// Nur Aufgaben mit `scheduled_date <= scheduled_until` oder `due_at < due_before`.
    pub scheduled_until: Option<String>,
    pub due_before: Option<String>,
    pub limit: Option<u32>,
    pub sort: Option<TaskSort>,
    pub category_id: Option<String>,
    /// Tag-Name (ohne `#`, Groß-/Kleinschreibung egal).
    pub tag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct TaskSummary {
    pub id: String,
    pub title: String,
    pub status: TaskStatus,
    /// 0 = keine, 1 = niedrig, 2 = mittel, 3 = hoch
    pub priority: u8,
    pub category_id: Option<String>,
    pub category: Option<CategoryRef>,
    pub tags: Vec<TagRef>,
    pub scheduled_date: Option<String>,
    pub due_at: Option<String>,
    pub due_is_all_day: bool,
    pub pinned: bool,
    pub sort_order: f64,
    pub is_recurring: bool,
    pub has_description: bool,
    pub subtasks_done: u32,
    pub subtasks_total: u32,
    pub completed_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum EventStatus {
    Confirmed,
    Tentative,
    Canceled,
}

impl EventStatus {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "confirmed" => Some(Self::Confirmed),
            "tentative" => Some(Self::Tentative),
            "canceled" => Some(Self::Canceled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct EventSummary {
    pub id: String,
    pub title: String,
    pub location: String,
    pub start_at: String,
    pub end_at: String,
    pub is_all_day: bool,
    pub timezone: String,
    pub status: EventStatus,
    pub category_id: Option<String>,
    /// Instanz einer laufenden Serie (nicht: bereits abgespaltene Einzelinstanz).
    pub is_recurring: bool,
    pub description_md: String,
    pub color: Option<String>,
    pub reminder_minutes: Option<u32>,
    /// Serien-Termin, zu dem diese Instanz gehört (auch bei Einzelinstanzen).
    pub series_id: Option<String>,
    /// Ursprünglicher Beginn des Serien-Slots (UTC); identifiziert die Instanz.
    pub original_start_at: Option<String>,
    /// Abgespaltene Einzelinstanz einer Serie (eigener Datensatz).
    pub is_exception: bool,
    /// Regel der zugehörigen Serie (`FREQ=…`), sofern vorhanden.
    pub recurrence_rrule: Option<String>,
    pub tags: Vec<TagRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct HealthInfo {
    pub app_version: String,
    pub schema_version: i32,
    pub sqlite_version: String,
    pub fts5_available: bool,
    pub db_path: String,
    pub os: String,
}
