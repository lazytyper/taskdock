//! Kategorien (1:n) und Tags (n:m über `item_tags`) für Aufgaben, Termine und Notizen.
//! Tag-Zuordnungen halten `search_index.tags_text` über die FTS-Trigger aktuell.

use rusqlite::{params, Connection, ErrorCode, OptionalExtension};

use crate::core::models::{Category, CategoryInput, ItemType, Tag, TagRef, TaxonomyBundle};
use crate::db::{new_id, now_utc_iso};
use crate::error::{CoreError, CoreResult};

pub const DEFAULT_CATEGORY_COLOR: &str = "#3B82F6";
const MAX_NAME_CHARS: usize = 60;

pub fn list(conn: &Connection) -> CoreResult<TaxonomyBundle> {
    let mut stmt = conn.prepare_cached(
        "SELECT c.id, c.name, c.color, c.icon, c.is_archived,
                (SELECT count(*) FROM tasks WHERE category_id = c.id)
              + (SELECT count(*) FROM events WHERE category_id = c.id)
              + (SELECT count(*) FROM notes WHERE category_id = c.id) AS usage_count
         FROM categories c
         ORDER BY c.sort_order, c.name COLLATE NOCASE",
    )?;
    let categories = stmt
        .query_map([], |r| {
            Ok(Category {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                icon: r.get(3)?,
                is_archived: r.get(4)?,
                usage_count: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut stmt = conn.prepare_cached(
        "SELECT t.id, t.name, t.color,
                (SELECT count(*) FROM item_tags it WHERE it.tag_id = t.id)
              + (SELECT count(*) FROM link_tags lt WHERE lt.tag_id = t.id) AS usage_count
         FROM tags t
         ORDER BY t.name COLLATE NOCASE",
    )?;
    let tags = stmt
        .query_map([], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                usage_count: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TaxonomyBundle { categories, tags })
}

/// Normalisiert einen Kategorienamen (Trimmen, Whitespace zusammenfassen).
pub fn normalize_category_name(raw: &str) -> CoreResult<String> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_start_matches('@').trim().to_string();
    if name.is_empty() {
        return Err(CoreError::validation("name", "Name darf nicht leer sein"));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(CoreError::validation(
            "name",
            format!("Höchstens {MAX_NAME_CHARS} Zeichen"),
        ));
    }
    Ok(name)
}

/// Tags folgen der Quick-Capture-Syntax `#[\p{L}\p{N}_-]+`: führendes `#` entfällt,
/// Leerzeichen werden zu `-`, andere Zeichen sind unzulässig.
pub fn normalize_tag_name(raw: &str) -> CoreResult<String> {
    let name = raw
        .trim()
        .trim_start_matches('#')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-");
    if name.is_empty() {
        return Err(CoreError::validation("tags", "Tag darf nicht leer sein"));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(CoreError::validation(
            "tags",
            format!("Tags haben höchstens {MAX_NAME_CHARS} Zeichen"),
        ));
    }
    if let Some(bad) = name
        .chars()
        .find(|c| !(c.is_alphanumeric() || *c == '_' || *c == '-'))
    {
        return Err(CoreError::validation(
            "tags",
            format!("Unzulässiges Zeichen „{bad}“ in Tag „{name}“"),
        ));
    }
    Ok(name)
}

fn validate_color(color: &str) -> CoreResult<()> {
    let ok = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(CoreError::validation("color", "Erwartet #RRGGBB"))
    }
}

fn is_unique_violation(err: &rusqlite::Error) -> bool {
    matches!(err, rusqlite::Error::SqliteFailure(e, _) if e.code == ErrorCode::ConstraintViolation)
}

pub fn get_category(conn: &Connection, id: &str) -> CoreResult<Category> {
    list(conn)?
        .categories
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| CoreError::NotFound(format!("Kategorie {id}")))
}

pub fn category_exists(conn: &Connection, id: &str) -> CoreResult<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM categories WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

pub fn upsert_category(conn: &Connection, input: &CategoryInput) -> CoreResult<Category> {
    let name = normalize_category_name(&input.name)?;
    if let Some(color) = &input.color {
        validate_color(color)?;
    }
    let now = now_utc_iso();
    let id = match &input.id {
        Some(id) => {
            let changed = conn
                .execute(
                    "UPDATE categories SET name = ?2, color = COALESCE(?3, color), updated_at = ?4 WHERE id = ?1",
                    params![id, name, input.color, now],
                )
                .map_err(|e| map_name_conflict(e, &name))?;
            if changed == 0 {
                return Err(CoreError::NotFound(format!("Kategorie {id}")));
            }
            id.clone()
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO categories (id, name, color, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM categories), ?4, ?4)",
                params![
                    id,
                    name,
                    input.color.as_deref().unwrap_or(DEFAULT_CATEGORY_COLOR),
                    now
                ],
            )
            .map_err(|e| map_name_conflict(e, &name))?;
            id
        }
    };
    get_category(conn, &id)
}

fn map_name_conflict(err: rusqlite::Error, name: &str) -> CoreError {
    if is_unique_violation(&err) {
        CoreError::Conflict(format!("Name „{name}“ ist bereits vergeben"))
    } else {
        err.into()
    }
}

/// Liefert die ID der Kategorie mit diesem Namen (ohne Groß-/Kleinschreibung) und legt sie bei Bedarf an.
pub fn ensure_category_by_name(conn: &Connection, raw_name: &str) -> CoreResult<String> {
    let name = normalize_category_name(raw_name)?;
    let existing: Option<String> = conn
        .query_row("SELECT id FROM categories WHERE name = ?1", [&name], |r| {
            r.get(0)
        })
        .optional()?;
    if let Some(id) = existing {
        return Ok(id);
    }
    Ok(upsert_category(
        conn,
        &CategoryInput {
            id: None,
            name,
            color: None,
        },
    )?
    .id)
}

/// Liefert die ID des Tags mit diesem Namen (ohne Groß-/Kleinschreibung) und legt ihn bei Bedarf an.
pub fn ensure_tag_by_name(conn: &Connection, raw_name: &str) -> CoreResult<String> {
    let name = normalize_tag_name(raw_name)?;
    let existing: Option<String> = conn
        .query_row("SELECT id FROM tags WHERE name = ?1", [&name], |r| r.get(0))
        .optional()?;
    if let Some(id) = existing {
        return Ok(id);
    }
    let id = new_id();
    let now = now_utc_iso();
    conn.execute(
        "INSERT INTO tags (id, name, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![id, name, now],
    )?;
    Ok(id)
}

pub fn tags_for_item(
    conn: &Connection,
    item_type: ItemType,
    item_id: &str,
) -> CoreResult<Vec<TagRef>> {
    let mut stmt = conn.prepare_cached(
        "SELECT t.id, t.name, t.color
         FROM item_tags it JOIN tags t ON t.id = it.tag_id
         WHERE it.item_type = ?1 AND it.item_id = ?2
         ORDER BY t.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map(params![item_type.as_str(), item_id], |r| {
        Ok(TagRef {
            id: r.get(0)?,
            name: r.get(1)?,
            color: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Setzt die Tags eines Elements exakt auf `names` (fehlende Tags werden angelegt).
/// Gibt zurück, ob sich die Zuordnung geändert hat.
pub fn set_item_tags(
    conn: &Connection,
    item_type: ItemType,
    item_id: &str,
    names: &[String],
) -> CoreResult<bool> {
    let mut wanted: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let id = ensure_tag_by_name(conn, name)?;
        if !wanted.contains(&id) {
            wanted.push(id);
        }
    }
    let current: Vec<String> = tags_for_item(conn, item_type, item_id)?
        .into_iter()
        .map(|t| t.id)
        .collect();

    let mut changed = false;
    for id in current.iter().filter(|id| !wanted.contains(id)) {
        conn.execute(
            "DELETE FROM item_tags WHERE item_type = ?1 AND item_id = ?2 AND tag_id = ?3",
            params![item_type.as_str(), item_id, id],
        )?;
        changed = true;
    }
    let now = now_utc_iso();
    for id in wanted.iter().filter(|id| !current.contains(id)) {
        conn.execute(
            "INSERT INTO item_tags (item_type, item_id, tag_id, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![item_type.as_str(), item_id, id, now],
        )?;
        changed = true;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_support::open_temp;

    fn insert_note(conn: &Connection, title: &str) -> String {
        let id = new_id();
        conn.execute(
            "INSERT INTO notes (id, title, created_at, updated_at) VALUES (?1, ?2, 'x', 'x')",
            params![id, title],
        )
        .unwrap();
        id
    }

    #[test]
    fn tag_names_are_normalized_and_validated() {
        assert_eq!(normalize_tag_name("  #Steuer ").unwrap(), "Steuer");
        assert_eq!(normalize_tag_name("zwei worte").unwrap(), "zwei-worte");
        assert_eq!(normalize_tag_name("über_größe-1").unwrap(), "über_größe-1");
        assert!(normalize_tag_name("#").is_err());
        assert!(normalize_tag_name("a<b").is_err());
        assert_eq!(
            normalize_category_name(" @Privat  Leben ").unwrap(),
            "Privat Leben"
        );
        assert!(normalize_category_name("   ").is_err());
    }

    #[test]
    fn categories_upsert_and_conflict() {
        let t = open_temp();
        let cat =
            t.db.write(|tx| {
                upsert_category(
                    tx,
                    &CategoryInput {
                        id: None,
                        name: "Arbeit".into(),
                        color: Some("#112233".into()),
                    },
                )
            })
            .unwrap();
        assert_eq!(cat.color, "#112233");
        let same =
            t.db.write(|tx| ensure_category_by_name(tx, "arbeit"))
                .unwrap();
        assert_eq!(same, cat.id, "Name ohne Groß-/Kleinschreibung eindeutig");

        let dup = t.db.write(|tx| {
            upsert_category(
                tx,
                &CategoryInput {
                    id: None,
                    name: "ARBEIT".into(),
                    color: None,
                },
            )
        });
        assert!(matches!(dup, Err(CoreError::Conflict(_))));
        let bad_color = t.db.write(|tx| {
            upsert_category(
                tx,
                &CategoryInput {
                    id: None,
                    name: "X".into(),
                    color: Some("red".into()),
                },
            )
        });
        assert!(matches!(bad_color, Err(CoreError::Validation { .. })));

        let renamed =
            t.db.write(|tx| {
                upsert_category(
                    tx,
                    &CategoryInput {
                        id: Some(cat.id.clone()),
                        name: "Job".into(),
                        color: None,
                    },
                )
            })
            .unwrap();
        assert_eq!(
            (renamed.name.as_str(), renamed.color.as_str()),
            ("Job", "#112233")
        );
    }

    #[test]
    fn set_item_tags_updates_assignment_counts_and_fts() {
        let t = open_temp();
        let note =
            t.db.write(|tx| Ok(insert_note(tx, "Geschenkideen")))
                .unwrap();
        let changed =
            t.db.write(|tx| {
                set_item_tags(
                    tx,
                    ItemType::Note,
                    &note,
                    &["familie".into(), "#Familie".into(), "anna".into()],
                )
            })
            .unwrap();
        assert!(changed);
        let tags =
            t.db.read(|c| tags_for_item(c, ItemType::Note, &note))
                .unwrap();
        assert_eq!(
            tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            vec!["anna", "familie"]
        );
        let unchanged =
            t.db.write(|tx| {
                set_item_tags(
                    tx,
                    ItemType::Note,
                    &note,
                    &["anna".into(), "familie".into()],
                )
            })
            .unwrap();
        assert!(!unchanged);

        let fts = |q: &str| -> i64 {
            t.db.read(|c| {
                Ok(c.query_row(
                    "SELECT count(*) FROM search_index WHERE search_index MATCH ?1 AND item_id = ?2",
                    params![q, note],
                    |r| r.get(0),
                )?)
            })
            .unwrap()
        };
        assert_eq!(fts("tags_text:familie"), 1);

        t.db.write(|tx| set_item_tags(tx, ItemType::Note, &note, &["anna".into()]))
            .unwrap();
        assert_eq!(
            fts("tags_text:familie"),
            0,
            "entfernter Tag verschwindet aus dem Index"
        );
        assert_eq!(fts("tags_text:anna"), 1);

        let bundle = t.db.read(list).unwrap();
        let usage: Vec<(String, u32)> = bundle
            .tags
            .into_iter()
            .map(|t| (t.name, t.usage_count))
            .collect();
        assert_eq!(usage, vec![("anna".into(), 1), ("familie".into(), 0)]);
    }
}
