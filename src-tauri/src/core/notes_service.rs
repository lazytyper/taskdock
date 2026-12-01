//! Notizen: Validierung und transaktionale Orchestrierung über `notes_repo`,
//! `taxonomy_repo` (Kategorie, Tags) und `note_links`.

use super::models::{
    ItemType, LinkedItem, NoteCreateInput, NoteDetail, NoteLinkRef, NotePatch, NoteSummary,
};
use super::{validate_date, AppCore};
use crate::db::{self, notes_repo, taxonomy_repo};
use crate::error::{CoreError, CoreResult};

pub const MAX_TITLE_CHARS: usize = 300;
/// Schutz gegen versehentlich eingefügte Riesentexte (Notizen sind reines Markdown).
pub const MAX_CONTENT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TAGS: usize = 50;
pub const MAX_LINKS: usize = 100;
const MAX_LINK_TARGETS: u32 = 50;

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

fn validate_content(content: &str) -> CoreResult<()> {
    if content.len() > MAX_CONTENT_BYTES {
        return Err(CoreError::validation(
            "content_md",
            "Notiz ist zu groß (max. 2 MiB)",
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

fn validate_links(links: &[NoteLinkRef]) -> CoreResult<()> {
    if links.len() > MAX_LINKS {
        return Err(CoreError::validation(
            "links",
            format!("Höchstens {MAX_LINKS} Verknüpfungen"),
        ));
    }
    for link in links {
        if link.item_type == ItemType::Note {
            return Err(CoreError::validation(
                "links",
                "Notizen können nur mit Aufgaben und Terminen verknüpft werden",
            ));
        }
        validate_id("links", &link.item_id)?;
    }
    Ok(())
}

fn ensure_category(conn: &rusqlite::Connection, category_id: Option<&str>) -> CoreResult<()> {
    if let Some(id) = category_id {
        validate_id("category_id", id)?;
        if !taxonomy_repo::category_exists(conn, id)? {
            return Err(CoreError::validation(
                "category_id",
                "Kategorie existiert nicht",
            ));
        }
    }
    Ok(())
}

fn ensure_note(conn: &rusqlite::Connection, id: &str) -> CoreResult<()> {
    if notes_repo::exists(conn, id)? {
        Ok(())
    } else {
        Err(CoreError::NotFound(format!("Notiz {id}")))
    }
}

impl AppCore {
    pub fn get_note(&self, id: &str) -> CoreResult<NoteDetail> {
        validate_id("id", id)?;
        self.db.read(|c| notes_repo::get(c, id))
    }

    pub fn create_note(&self, input: &NoteCreateInput) -> CoreResult<NoteDetail> {
        let title = normalize_title(&input.title)?;
        let content = input.content_md.as_deref().unwrap_or_default();
        validate_content(content)?;
        if let Some(date) = &input.linked_date {
            validate_date("linked_date", date)?;
        }
        let tags = input.tags.as_deref().unwrap_or_default();
        validate_tags(tags)?;
        let links = input.links.as_deref().unwrap_or_default();
        validate_links(links)?;

        self.db.write(|tx| {
            ensure_category(tx, input.category_id.as_deref())?;
            let id = db::new_id();
            let now = db::now_utc_iso();
            notes_repo::insert(
                tx,
                &notes_repo::NewNote {
                    id: &id,
                    title: &title,
                    content_md: content,
                    category_id: input.category_id.as_deref(),
                    pinned: input.pinned.unwrap_or(false),
                    is_favorite: input.is_favorite.unwrap_or(false),
                    linked_date: input.linked_date.as_deref(),
                    now: &now,
                },
            )?;
            taxonomy_repo::set_item_tags(tx, ItemType::Note, &id, tags)?;
            notes_repo::set_links(tx, &id, links, &now)?;
            notes_repo::get(tx, &id)
        })
    }

    pub fn update_note(&self, id: &str, patch: &NotePatch) -> CoreResult<NoteDetail> {
        validate_id("id", id)?;
        let patch = NotePatch {
            title: patch.title.as_deref().map(normalize_title).transpose()?,
            ..patch.clone()
        };
        if let Some(content) = &patch.content_md {
            validate_content(content)?;
        }
        self.db.write(|tx| {
            ensure_note(tx, id)?;
            if !patch.is_empty() {
                notes_repo::update(tx, id, &patch, &db::now_utc_iso())?;
            }
            notes_repo::get(tx, id)
        })
    }

    pub fn delete_note(&self, id: &str) -> CoreResult<()> {
        validate_id("id", id)?;
        self.db.write(|tx| {
            if notes_repo::delete(tx, id)? {
                Ok(())
            } else {
                Err(CoreError::NotFound(format!("Notiz {id}")))
            }
        })
    }

    pub fn set_note_category(&self, id: &str, category_id: Option<&str>) -> CoreResult<NoteDetail> {
        validate_id("id", id)?;
        self.db.write(|tx| {
            ensure_note(tx, id)?;
            ensure_category(tx, category_id)?;
            notes_repo::set_category(tx, id, category_id, &db::now_utc_iso())?;
            notes_repo::get(tx, id)
        })
    }

    pub fn set_note_tags(&self, id: &str, tags: &[String]) -> CoreResult<NoteDetail> {
        validate_id("id", id)?;
        validate_tags(tags)?;
        self.db.write(|tx| {
            ensure_note(tx, id)?;
            if taxonomy_repo::set_item_tags(tx, ItemType::Note, id, tags)? {
                notes_repo::touch(tx, id, &db::now_utc_iso())?;
            }
            notes_repo::get(tx, id)
        })
    }

    pub fn set_note_links(&self, id: &str, links: &[NoteLinkRef]) -> CoreResult<NoteDetail> {
        validate_id("id", id)?;
        validate_links(links)?;
        self.db.write(|tx| {
            ensure_note(tx, id)?;
            let now = db::now_utc_iso();
            if notes_repo::set_links(tx, id, links, &now)? {
                notes_repo::touch(tx, id, &now)?;
            }
            notes_repo::get(tx, id)
        })
    }

    pub fn list_linked_notes(
        &self,
        item_type: ItemType,
        item_id: &str,
    ) -> CoreResult<Vec<NoteSummary>> {
        validate_id("item_id", item_id)?;
        self.db
            .read(|c| notes_repo::list_for_item(c, item_type, item_id))
    }

    pub fn list_link_targets(
        &self,
        query: &str,
        limit: Option<u32>,
    ) -> CoreResult<Vec<LinkedItem>> {
        let limit = limit.unwrap_or(MAX_LINK_TARGETS).clamp(1, MAX_LINK_TARGETS);
        self.db.read(|c| notes_repo::link_targets(c, query, limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::models::{CategoryInput, NoteFilter};

    fn core() -> (tempfile::TempDir, AppCore) {
        let dir = tempfile::tempdir().unwrap();
        let core = AppCore::open(dir.path()).unwrap();
        (dir, core)
    }

    #[test]
    fn create_update_archive_delete_roundtrip() {
        let (_dir, core) = core();
        let cat = core
            .upsert_category(&CategoryInput {
                name: "Privat".into(),
                ..Default::default()
            })
            .unwrap();
        let note = core
            .create_note(&NoteCreateInput {
                title: "  Geschenkideen   für Anna ".into(),
                content_md: Some("- [ ] Buch".into()),
                category_id: Some(cat.id.clone()),
                tags: Some(vec!["familie".into()]),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(note.title, "Geschenkideen für Anna");
        assert_eq!(note.category_id.as_deref(), Some(cat.id.as_str()));
        assert_eq!(note.tags[0].name, "familie");
        assert_eq!(note.created_at, note.updated_at);

        let updated = core
            .update_note(
                &note.id,
                &NotePatch {
                    content_md: Some("- [x] Buch".into()),
                    pinned: Some(true),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(updated.pinned);
        assert_eq!(updated.content_md, "- [x] Buch");
        assert!(updated.updated_at >= note.updated_at);

        core.update_note(
            &note.id,
            &NotePatch {
                is_archived: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(core.list_notes(&NoteFilter::default()).unwrap().is_empty());
        let archived = core
            .list_notes(&NoteFilter {
                archived: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(archived.len(), 1);

        let cleared = core.set_note_category(&note.id, None).unwrap();
        assert_eq!(cleared.category_id, None);

        core.delete_note(&note.id).unwrap();
        assert!(matches!(
            core.get_note(&note.id),
            Err(CoreError::NotFound(_))
        ));
        assert!(matches!(
            core.delete_note(&note.id),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn validation_errors_name_the_field() {
        let (_dir, core) = core();
        let field = |res: CoreResult<NoteDetail>| match res {
            Err(CoreError::Validation { field, .. }) => field,
            other => panic!("Validierungsfehler erwartet, erhalten: {other:?}"),
        };
        assert_eq!(
            field(core.create_note(&NoteCreateInput {
                title: "   ".into(),
                ..Default::default()
            })),
            "title"
        );
        assert_eq!(
            field(core.create_note(&NoteCreateInput {
                title: "x".into(),
                category_id: Some(db::new_id()),
                ..Default::default()
            })),
            "category_id"
        );
        assert_eq!(
            field(core.create_note(&NoteCreateInput {
                title: "x".into(),
                tags: Some(vec!["<script>".into()]),
                ..Default::default()
            })),
            "tags"
        );
        assert_eq!(
            field(core.create_note(&NoteCreateInput {
                title: "x".into(),
                linked_date: Some("31.12.2026".into()),
                ..Default::default()
            })),
            "linked_date"
        );
        assert_eq!(field(core.get_note("../etc")), "id");
        let note = core
            .create_note(&NoteCreateInput {
                title: "ok".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            field(core.update_note(
                &note.id,
                &NotePatch {
                    title: Some(" ".into()),
                    ..Default::default()
                }
            )),
            "title"
        );
        assert_eq!(
            field(core.set_note_links(
                &note.id,
                &[NoteLinkRef {
                    item_type: ItemType::Note,
                    item_id: note.id.clone()
                }]
            )),
            "links"
        );
        assert!(matches!(
            core.update_note(&db::new_id(), &NotePatch::default()),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn tags_and_links_touch_updated_at_only_when_changed() {
        let (_dir, core) = core();
        let note = core
            .create_note(&NoteCreateInput {
                title: "Meeting".into(),
                ..Default::default()
            })
            .unwrap();
        let same = core.set_note_tags(&note.id, &[]).unwrap();
        assert_eq!(same.updated_at, note.updated_at);
        std::thread::sleep(std::time::Duration::from_millis(3));
        let tagged = core.set_note_tags(&note.id, &["team".into()]).unwrap();
        assert!(tagged.updated_at > note.updated_at);
        let hits = core.search_global("team", &Default::default()).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].item_id, note.id);
    }
}
