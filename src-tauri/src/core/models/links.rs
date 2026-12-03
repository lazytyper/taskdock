use serde::{Deserialize, Serialize};
use specta::Type;

use super::{ItemType, LinkedItem, TagRef};

/// Heuristische Link-Kategorie (Host/Pfad, offline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum LinkCategory {
    YoutubeVideo,
    SocialPost,
    Song,
    #[default]
    Webpage,
    Article,
    Other,
}

impl LinkCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::YoutubeVideo => "youtube_video",
            Self::SocialPost => "social_post",
            Self::Song => "song",
            Self::Webpage => "webpage",
            Self::Article => "article",
            Self::Other => "other",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "youtube_video" => Some(Self::YoutubeVideo),
            "social_post" => Some(Self::SocialPost),
            "song" => Some(Self::Song),
            "webpage" => Some(Self::Webpage),
            "article" => Some(Self::Article),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum LinkSort {
    #[default]
    Updated,
    Created,
    Title,
}

impl LinkSort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Updated => "updated",
            Self::Created => "created",
            Self::Title => "title",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct LinkFilter {
    pub favorites_only: Option<bool>,
    pub category: Option<LinkCategory>,
    pub tag_id: Option<String>,
    /// Freitextsuche über FTS5 (Titel, URL, Beschreibung, Tags)
    pub query: Option<String>,
    pub sort: Option<LinkSort>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct LinkSummary {
    pub id: String,
    pub url: String,
    pub title: String,
    pub description: String,
    pub category: LinkCategory,
    pub is_favorite: bool,
    pub tag_names: Vec<String>,
    pub relation_count: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct LinkRelationRef {
    pub item_type: ItemType,
    pub item_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct LinkDetail {
    pub id: String,
    pub url: String,
    pub title: String,
    pub description: String,
    pub category: LinkCategory,
    pub is_favorite: bool,
    pub tags: Vec<TagRef>,
    pub relations: Vec<LinkedItem>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct LinkCreateInput {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    /// Wenn gesetzt, überschreibt die Host-/Pfad-Heuristik.
    pub category: Option<LinkCategory>,
    pub tags: Option<Vec<String>>,
    pub relations: Option<Vec<LinkRelationRef>>,
    pub is_favorite: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct LinkPatch {
    pub url: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub category: Option<LinkCategory>,
    pub is_favorite: Option<bool>,
}

impl LinkPatch {
    pub fn is_empty(&self) -> bool {
        self.url.is_none()
            && self.title.is_none()
            && self.description.is_none()
            && self.category.is_none()
            && self.is_favorite.is_none()
    }
}
