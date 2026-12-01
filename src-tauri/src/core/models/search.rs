use serde::{Deserialize, Serialize};
use specta::Type;

use super::ItemType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SearchSort {
    /// bm25-Ranking (Titel 10 · Tags 6 · Inhalt 2,5)
    #[default]
    Relevance,
    /// Neueste zuerst (siehe `SearchHit::item_date`)
    Date,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct SearchFilter {
    /// Leer oder `null` = alle Typen
    pub item_types: Option<Vec<ItemType>>,
    /// Untergrenze (inklusive) für `item_date`, ISO-8601 UTC
    pub date_from: Option<String>,
    /// Obergrenze (exklusive) für `item_date`, ISO-8601 UTC
    pub date_to: Option<String>,
    /// Archivierte Notizen und erledigte/abgebrochene Aufgaben einbeziehen (Standard: ja)
    pub include_archived: Option<bool>,
    pub sort: Option<SearchSort>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SearchHit {
    pub item_type: ItemType,
    pub item_id: String,
    pub title: String,
    /// Titel mit markierten Treffern (`\u{2}` … `\u{3}`)
    pub title_highlighted: String,
    /// Textausschnitt; Treffer sind mit `\u{2}` (Start) und `\u{3}` (Ende) markiert.
    pub snippet: String,
    pub rank: f64,
    /// Bezugsdatum für Zeitraumfilter und Datumssortierung: Beginn bei Terminen,
    /// sonst letzte Änderung.
    pub item_date: String,
    pub is_archived: bool,
}
