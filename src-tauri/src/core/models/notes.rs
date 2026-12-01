use serde::{Deserialize, Serialize};
use specta::Type;

use super::{ItemType, TagRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum NoteSort {
    /// Zuletzt geändert zuerst
    #[default]
    Updated,
    /// Zuletzt erstellt zuerst
    Created,
    /// Alphabetisch nach Titel
    Title,
}

impl NoteSort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Updated => "updated",
            Self::Created => "created",
            Self::Title => "title",
        }
    }
}

/// Angeheftete Notizen stehen unabhängig von `sort` immer oben.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct NoteFilter {
    pub archived: bool,
    pub favorites_only: Option<bool>,
    pub category_id: Option<String>,
    pub tag_id: Option<String>,
    pub sort: Option<NoteSort>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct NoteSummary {
    pub id: String,
    pub title: String,
    /// Klartext-Vorschau ohne Markdown-Syntax
    pub preview: String,
    pub category_id: Option<String>,
    pub pinned: bool,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub linked_date: Option<String>,
    pub tag_names: Vec<String>,
    pub link_count: u32,
    pub created_at: String,
    pub updated_at: String,
}

/// Aufgabe oder Termin, mit dem eine Notiz verknüpft ist (bzw. verknüpft werden kann).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct LinkedItem {
    pub item_type: ItemType,
    pub item_id: String,
    pub title: String,
    /// Aufgaben: Fälligkeit (`due_at`) bzw. geplanter Tag; Termine: Beginn.
    pub date: Option<String>,
    /// Aufgabe erledigt/abgebrochen bzw. Termin abgesagt
    pub is_closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct NoteLinkRef {
    pub item_type: ItemType,
    pub item_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct NoteDetail {
    pub id: String,
    pub title: String,
    pub content_md: String,
    pub category_id: Option<String>,
    pub pinned: bool,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub linked_date: Option<String>,
    pub tags: Vec<TagRef>,
    pub links: Vec<LinkedItem>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct NoteCreateInput {
    pub title: String,
    pub content_md: Option<String>,
    pub category_id: Option<String>,
    pub tags: Option<Vec<String>>,
    pub links: Option<Vec<NoteLinkRef>>,
    pub pinned: Option<bool>,
    pub is_favorite: Option<bool>,
    pub linked_date: Option<String>,
}

/// Teilaktualisierung (Autosave): nur gesetzte Felder werden geschrieben.
/// Kategorie, Tags und Verknüpfungen haben eigene Commands, weil `null` dort
/// „entfernen“ bedeutet.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct NotePatch {
    pub title: Option<String>,
    pub content_md: Option<String>,
    pub pinned: Option<bool>,
    pub is_favorite: Option<bool>,
    pub is_archived: Option<bool>,
}

impl NotePatch {
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.content_md.is_none()
            && self.pinned.is_none()
            && self.is_favorite.is_none()
            && self.is_archived.is_none()
    }
}
