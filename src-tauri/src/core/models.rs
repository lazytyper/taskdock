//! Domänen-DTOs, die per tauri-specta als TypeScript-Typen exportiert werden.
//! Zeitstempel: ISO-8601 UTC (`…Z`), Kalendertage: `YYYY-MM-DD`.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ItemType {
    Task,
    Event,
    Note,
}

impl ItemType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Event => "event",
            Self::Note => "note",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "task" => Some(Self::Task),
            "event" => Some(Self::Event),
            "note" => Some(Self::Note),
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

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct TaskFilter {
    pub scope: TaskScope,
    /// Nur Aufgaben mit `scheduled_date <= scheduled_until` oder `due_at < due_before`.
    pub scheduled_until: Option<String>,
    pub due_before: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct TaskSummary {
    pub id: String,
    pub title: String,
    pub status: TaskStatus,
    /// 0 = keine, 1 = niedrig, 2 = mittel, 3 = hoch
    pub priority: u8,
    pub category_id: Option<String>,
    pub scheduled_date: Option<String>,
    pub due_at: Option<String>,
    pub due_is_all_day: bool,
    pub pinned: bool,
    pub is_recurring: bool,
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
    pub is_recurring: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct NoteFilter {
    pub archived: bool,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct NoteSummary {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub pinned: bool,
    pub is_archived: bool,
    pub linked_date: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SearchHit {
    pub item_type: ItemType,
    pub item_id: String,
    pub title: String,
    /// Textausschnitt; Treffer sind mit `\u{2}` (Start) und `\u{3}` (Ende) markiert.
    pub snippet: String,
    pub rank: f64,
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
