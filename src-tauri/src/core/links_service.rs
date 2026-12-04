//! Linksammlung: Validierung und Orchestrierung über `links_repo` und Relationen.

use super::link_classify::{classify_url, normalize_url, title_from_url};
use super::models::{
    ItemType, LinkCreateInput, LinkDetail, LinkFilter, LinkPatch, LinkRelationRef, LinkSummary,
    LinkedItem, NoteCreateInput, NoteDetail,
};
use super::task_models::{TaskDetail, UpsertTaskInput};
use super::AppCore;
use crate::db::{self, links_repo, taxonomy_repo};
use crate::error::{CoreError, CoreResult};

pub const MAX_TITLE_CHARS: usize = 300;
pub const MAX_DESCRIPTION_BYTES: usize = 32 * 1024;
pub const MAX_TAGS: usize = 50;
pub const MAX_RELATIONS: usize = 100;
const MAX_RELATION_TARGETS: u32 = 50;

fn validate_id(field: &str, id: &str) -> CoreResult<()> {
    if uuid::Uuid::parse_str(id).is_ok() && id.len() == 36 {
        Ok(())
    } else {
        Err(CoreError::validation(field, "Ungültige ID"))
    }
}

fn normalize_title(raw: &str) -> CoreResult<String> {
    let title = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(CoreError::validation("title", "Titel darf nicht leer sein"));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::validation(
            "title",
            format!("Titel hat höchstens {MAX_TITLE_CHARS} Zeichen"),
        ));
    }
    Ok(title)
}

fn validate_description(description: &str) -> CoreResult<()> {
    if description.len() > MAX_DESCRIPTION_BYTES {
        return Err(CoreError::validation(
            "description",
            "Beschreibung ist zu groß (max. 32 KiB)",
        ));
    }
    Ok(())
}

fn validate_tags(tags: &[String]) -> CoreResult<()> {
    if tags.len() > MAX_TAGS {
        return Err(CoreError::validation(
            "tags",
            format!("Höchstens {MAX_TAGS} Tags"),
        ));
    }
    for tag in tags {
        taxonomy_repo::normalize_tag_name(tag)?;
    }
    Ok(())
}

fn validate_relations(relations: &[LinkRelationRef]) -> CoreResult<()> {
    if relations.len() > MAX_RELATIONS {
        return Err(CoreError::validation(
            "relations",
            format!("Höchstens {MAX_RELATIONS} Verknüpfungen"),
        ));
    }
    for rel in relations {
        if !matches!(rel.item_type, ItemType::Task | ItemType::Note) {
            return Err(CoreError::validation(
                "relations",
                "Links können nur mit Aufgaben und Notizen verknüpft werden",
            ));
        }
        validate_id("relations", &rel.item_id)?;
    }
    Ok(())
}

fn ensure_link(conn: &rusqlite::Connection, id: &str) -> CoreResult<()> {
    if links_repo::exists(conn, id)? {
        Ok(())
    } else {
        Err(CoreError::NotFound(format!("Link {id}")))
    }
}

impl AppCore {
    pub fn list_links(&self, filter: &LinkFilter) -> CoreResult<Vec<LinkSummary>> {
        self.db.read(|c| links_repo::list(c, filter))
    }

    pub fn get_link(&self, id: &str) -> CoreResult<LinkDetail> {
        validate_id("id", id)?;
        self.db.read(|c| links_repo::get(c, id))
    }

    pub fn create_link(&self, input: &LinkCreateInput) -> CoreResult<LinkDetail> {
        let url = normalize_url(&input.url).map_err(|m| CoreError::validation("url", m))?;
        let title = match input.title.as_deref() {
            Some(t) if !t.trim().is_empty() => normalize_title(t)?,
            _ => normalize_title(&title_from_url(&url))?,
        };
        let description = input.description.as_deref().unwrap_or("");
        validate_description(description)?;
        let tags = input.tags.as_deref().unwrap_or_default();
        validate_tags(tags)?;
        let relations = input.relations.as_deref().unwrap_or_default();
        validate_relations(relations)?;
        let category = input.category.unwrap_or_else(|| classify_url(&url));

        self.db.write(|tx| {
            let id = db::new_id();
            let now = db::now_utc_iso();
            links_repo::insert(
                tx,
                &links_repo::NewLink {
                    id: &id,
                    url: &url,
                    title: &title,
                    description,
                    category,
                    is_favorite: input.is_favorite.unwrap_or(false),
                    now: &now,
                },
            )?;
            links_repo::set_tags(tx, &id, tags)?;
            links_repo::set_relations(tx, &id, relations, &now)?;
            links_repo::get(tx, &id)
        })
    }

    pub fn update_link(&self, id: &str, patch: &LinkPatch) -> CoreResult<LinkDetail> {
        validate_id("id", id)?;
        let mut patch = patch.clone();
        if let Some(url) = patch.url.take() {
            let url = normalize_url(&url).map_err(|m| CoreError::validation("url", m))?;
            // Kategorie nachziehen, wenn URL wechselt und keine explizite Kategorie gesetzt ist.
            if patch.category.is_none() {
                patch.category = Some(classify_url(&url));
            }
            patch.url = Some(url);
        }
        if let Some(title) = patch.title.take() {
            patch.title = Some(normalize_title(&title)?);
        }
        if let Some(description) = &patch.description {
            validate_description(description)?;
        }
        self.db.write(|tx| {
            ensure_link(tx, id)?;
            if !patch.is_empty() {
                links_repo::update(tx, id, &patch, &db::now_utc_iso())?;
            }
            links_repo::get(tx, id)
        })
    }

    pub fn delete_link(&self, id: &str) -> CoreResult<()> {
        validate_id("id", id)?;
        self.db.write(|tx| {
            if links_repo::delete(tx, id)? {
                Ok(())
            } else {
                Err(CoreError::NotFound(format!("Link {id}")))
            }
        })
    }

    pub fn set_link_tags(&self, id: &str, tags: &[String]) -> CoreResult<LinkDetail> {
        validate_id("id", id)?;
        validate_tags(tags)?;
        self.db.write(|tx| {
            ensure_link(tx, id)?;
            if links_repo::set_tags(tx, id, tags)? {
                links_repo::touch(tx, id, &db::now_utc_iso())?;
            }
            links_repo::get(tx, id)
        })
    }

    pub fn set_link_relations(
        &self,
        id: &str,
        relations: &[LinkRelationRef],
    ) -> CoreResult<LinkDetail> {
        validate_id("id", id)?;
        validate_relations(relations)?;
        self.db.write(|tx| {
            ensure_link(tx, id)?;
            let now = db::now_utc_iso();
            if links_repo::set_relations(tx, id, relations, &now)? {
                links_repo::touch(tx, id, &now)?;
            }
            links_repo::get(tx, id)
        })
    }

    pub fn list_link_relation_targets(
        &self,
        query: &str,
        limit: Option<u32>,
    ) -> CoreResult<Vec<LinkedItem>> {
        let limit = limit
            .unwrap_or(MAX_RELATION_TARGETS)
            .clamp(1, MAX_RELATION_TARGETS);
        self.db
            .read(|c| links_repo::relation_targets(c, query, limit))
    }

    /// Legt eine Notiz aus dem Link an und verknüpft beide.
    pub fn create_note_from_link(&self, link_id: &str) -> CoreResult<NoteDetail> {
        validate_id("link_id", link_id)?;
        let link = self.get_link(link_id)?;
        let content = format!(
            "[{}]({})\n\n{}",
            link.title,
            link.url,
            link.description.trim()
        );
        let note = self.create_note(&NoteCreateInput {
            title: link.title.clone(),
            content_md: Some(content),
            tags: Some(link.tags.iter().map(|t| t.name.clone()).collect()),
            ..Default::default()
        })?;
        self.db.write(|tx| {
            links_repo::add_relation(tx, link_id, ItemType::Note, &note.id, &db::now_utc_iso())
        })?;
        Ok(note)
    }

    /// Legt eine Aufgabe aus dem Link an und verknüpft beide (inkl. note_links-Muster
    /// indirekt über link_relations; optional zusätzlich Notiz-Verknüpfung entfällt).
    pub fn create_task_from_link(&self, link_id: &str) -> CoreResult<TaskDetail> {
        validate_id("link_id", link_id)?;
        let link = self.get_link(link_id)?;
        let description = {
            let mut parts = vec![format!("[{}]({})", link.title, link.url)];
            if !link.description.trim().is_empty() {
                parts.push(link.description.trim().to_string());
            }
            parts.join("\n\n")
        };
        let task = self.create_task(&UpsertTaskInput {
            title: link.title.clone(),
            description_md: Some(description),
            priority: None,
            category_name: None,
            tags: link.tags.iter().map(|t| t.name.clone()).collect(),
            scheduled_date: None,
            due_time: None,
            estimated_minutes: None,
            pinned: false,
            reminder_offsets: Vec::new(),
            reminder_date: None,
            reminder_time: None,
            recurrence: None,
            timezone: None,
        })?;
        self.db.write(|tx| {
            links_repo::add_relation(tx, link_id, ItemType::Task, &task.id, &db::now_utc_iso())
        })?;
        Ok(task)
    }

    pub fn classify_link_url(&self, url: &str) -> CoreResult<crate::core::models::LinkCategory> {
        let url = normalize_url(url).map_err(|m| CoreError::validation("url", m))?;
        Ok(classify_url(&url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::models::LinkCategory;

    fn core() -> (tempfile::TempDir, AppCore) {
        let dir = tempfile::tempdir().unwrap();
        let core = AppCore::open(dir.path()).unwrap();
        (dir, core)
    }

    #[test]
    fn create_filter_relate_and_spawn() {
        let (_dir, core) = core();
        let link = core
            .create_link(&LinkCreateInput {
                url: "https://open.spotify.com/track/abc".into(),
                title: Some("Song X".into()),
                tags: Some(vec!["musik".into()]),
                is_favorite: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(link.category, LinkCategory::Song);
        assert!(link.is_favorite);
        assert_eq!(link.tags.len(), 1);

        let listed = core
            .list_links(&LinkFilter {
                category: Some(LinkCategory::Song),
                favorites_only: Some(true),
                query: Some("Song".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(listed.len(), 1);

        let note = core.create_note_from_link(&link.id).unwrap();
        assert!(note.content_md.contains("spotify.com"));
        let task = core.create_task_from_link(&link.id).unwrap();
        assert!(task.description_md.contains("spotify.com"));

        let detail = core.get_link(&link.id).unwrap();
        assert_eq!(detail.relations.len(), 2);
        assert!(detail
            .relations
            .iter()
            .any(|r| r.item_type == ItemType::Note && r.item_id == note.id));
        assert!(detail
            .relations
            .iter()
            .any(|r| r.item_type == ItemType::Task && r.item_id == task.id));

        core.delete_link(&link.id).unwrap();
        assert!(core.get_link(&link.id).is_err());
    }
}
