//! Kategorien und Tags über Namen auflösen und Elementen zuordnen.
//!
//! Schmale Hilfsschicht für Aufgaben und die Schnelleingabe (`@kategorie`, `#tag`);
//! Pflege und Auflistung der Taxonomie liegen im Taxonomie-Repository.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};

use crate::core::models::ItemType;
use crate::core::task_models::{CategoryRef, TagRef};
use crate::db::{new_id, now_utc_iso};
use crate::error::{CoreError, CoreResult};

const CATEGORY_PALETTE: [&str; 8] = [
    "#3B82F6", "#10B981", "#F59E0B", "#EF4444", "#8B5CF6", "#EC4899", "#14B8A6", "#F97316",
];

fn normalize(field: &str, name: &str) -> CoreResult<String> {
    let name = name.trim().trim_start_matches(['#', '@']).trim();
    if name.is_empty() {
        return Err(CoreError::validation(field, "Name darf nicht leer sein"));
    }
    Ok(name.to_string())
}

pub fn ensure_category(conn: &Connection, name: &str) -> CoreResult<CategoryRef> {
    let name = normalize("category", name)?;
    let existing = conn
        .query_row(
            "SELECT id, name, color FROM categories WHERE name = ?1 COLLATE NOCASE",
            [&name],
            |r| {
                Ok(CategoryRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                })
            },
        )
        .optional()?;
    if let Some(category) = existing {
        return Ok(category);
    }
    let count = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| {
        r.get::<_, i64>(0)
    })? as usize;
    let color = CATEGORY_PALETTE[count % CATEGORY_PALETTE.len()].to_string();
    let id = new_id();
    let now = now_utc_iso();
    conn.execute(
        "INSERT INTO categories (id, name, color, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, name, color, count as f64, now],
    )?;
    Ok(CategoryRef { id, name, color })
}

pub fn ensure_tag(conn: &Connection, name: &str) -> CoreResult<TagRef> {
    let name = normalize("tag", name)?;
    let existing = conn
        .query_row(
            "SELECT id, name, color FROM tags WHERE name = ?1 COLLATE NOCASE",
            [&name],
            |r| {
                Ok(TagRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                })
            },
        )
        .optional()?;
    if let Some(tag) = existing {
        return Ok(tag);
    }
    let id = new_id();
    let now = now_utc_iso();
    conn.execute(
        "INSERT INTO tags (id, name, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![id, name, now],
    )?;
    Ok(TagRef {
        id,
        name,
        color: None,
    })
}

pub fn category_by_id(conn: &Connection, id: &str) -> CoreResult<Option<CategoryRef>> {
    Ok(conn
        .query_row(
            "SELECT id, name, color FROM categories WHERE id = ?1",
            [id],
            |r| {
                Ok(CategoryRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                })
            },
        )
        .optional()?)
}

pub fn tags_of(conn: &Connection, item_type: ItemType, item_id: &str) -> CoreResult<Vec<TagRef>> {
    let mut stmt = conn.prepare_cached(
        "SELECT g.id, g.name, g.color FROM item_tags it JOIN tags g ON g.id = it.tag_id
         WHERE it.item_type = ?1 AND it.item_id = ?2 ORDER BY g.name COLLATE NOCASE",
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

/// Alle Tags aller Elemente eines Typs, gruppiert nach Element-ID.
pub fn tags_by_item(
    conn: &Connection,
    item_type: ItemType,
) -> CoreResult<HashMap<String, Vec<TagRef>>> {
    let mut stmt = conn.prepare_cached(
        "SELECT it.item_id, g.id, g.name, g.color FROM item_tags it JOIN tags g ON g.id = it.tag_id
         WHERE it.item_type = ?1 ORDER BY g.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([item_type.as_str()], |r| {
        Ok((
            r.get::<_, String>(0)?,
            TagRef {
                id: r.get(1)?,
                name: r.get(2)?,
                color: r.get(3)?,
            },
        ))
    })?;
    let mut map: HashMap<String, Vec<TagRef>> = HashMap::new();
    for row in rows {
        let (item_id, tag) = row?;
        map.entry(item_id).or_default().push(tag);
    }
    Ok(map)
}

/// Ersetzt die Tag-Zuordnung eines Elements durch die angegebenen Namen.
pub fn set_item_tags(
    conn: &Connection,
    item_type: ItemType,
    item_id: &str,
    names: &[String],
) -> CoreResult<Vec<TagRef>> {
    let mut wanted: Vec<TagRef> = Vec::new();
    for name in names {
        let tag = ensure_tag(conn, name)?;
        if !wanted.iter().any(|t| t.id == tag.id) {
            wanted.push(tag);
        }
    }
    let current = tags_of(conn, item_type, item_id)?;
    for tag in &current {
        if !wanted.iter().any(|t| t.id == tag.id) {
            conn.execute(
                "DELETE FROM item_tags WHERE item_type = ?1 AND item_id = ?2 AND tag_id = ?3",
                params![item_type.as_str(), item_id, tag.id],
            )?;
        }
    }
    let now = now_utc_iso();
    for tag in &wanted {
        if !current.iter().any(|t| t.id == tag.id) {
            conn.execute(
                "INSERT INTO item_tags (item_type, item_id, tag_id, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![item_type.as_str(), item_id, tag.id, now],
            )?;
        }
    }
    tags_of(conn, item_type, item_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_support::open_temp;

    #[test]
    fn categories_and_tags_are_case_insensitive_and_reused() {
        let t = open_temp();
        t.db.write(|tx| {
            let a = ensure_category(tx, "Arbeit")?;
            let b = ensure_category(tx, "@arbeit")?;
            assert_eq!(a.id, b.id);
            assert_eq!(b.name, "Arbeit");
            let other = ensure_category(tx, "Privat")?;
            assert_ne!(a.color, other.color);

            let tag = ensure_tag(tx, "#Steuer")?;
            assert_eq!(ensure_tag(tx, "steuer")?.id, tag.id);
            assert!(ensure_tag(tx, "  ").is_err());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn set_item_tags_replaces_assignment() {
        let t = open_temp();
        t.db.write(|tx| {
            let id = new_id();
            tx.execute(
                "INSERT INTO tasks (id, title, created_at, updated_at) VALUES (?1, 'T', 'x', 'x')",
                [&id],
            )?;
            let names = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
            let tags = set_item_tags(tx, ItemType::Task, &id, &names(&["a", "b", "A"]))?;
            assert_eq!(tags.len(), 2);
            let tags = set_item_tags(tx, ItemType::Task, &id, &names(&["b", "c"]))?;
            let listed: Vec<_> = tags.iter().map(|t| t.name.as_str()).collect();
            assert_eq!(listed, ["b", "c"]);
            Ok(())
        })
        .unwrap();
    }
}
