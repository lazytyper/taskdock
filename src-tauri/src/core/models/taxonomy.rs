use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct Category {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`
    pub color: String,
    pub icon: Option<String>,
    pub is_archived: bool,
    /// Anzahl zugeordneter Aufgaben, Termine und Notizen
    pub usage_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub usage_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct TagRef {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct TaxonomyBundle {
    pub categories: Vec<Category>,
    pub tags: Vec<Tag>,
}

/// Ohne `id` wird eine Kategorie angelegt, mit `id` umbenannt bzw. umgefärbt.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct CategoryInput {
    pub id: Option<String>,
    pub name: String,
    pub color: Option<String>,
}
