//! Kategorien und Tags über Namen auflösen und Elementen zuordnen.
//!
//! Schmale Hilfsschicht für Aufgaben und die Schnelleingabe (`@kategorie`, `#tag`);
//! Pflege und Auflistung der Taxonomie liegen im Taxonomie-Repository.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};

use crate::core::models::{ItemType, TagRef};
use crate::core::task_models::CategoryRef;
use crate::db::taxonomy_repo;
use crate::error::{CoreError, CoreResult};

/// Kategorie über ihren Namen auflösen (ohne Groß-/Kleinschreibung) und bei Bedarf anlegen.
pub fn ensure_category(conn: &Connection, name: &str) -> CoreResult<CategoryRef> {
    let id = taxonomy_repo::ensure_category_by_name(conn, name)?;
    category_by_id(conn, &id)?.ok_or_else(|| CoreError::NotFound(format!("category {id}")))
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
    taxonomy_repo::tags_for_item(conn, item_type, item_id)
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
    taxonomy_repo::set_item_tags(conn, item_type, item_id, names)?;
    tags_of(conn, item_type, item_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::new_id;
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
            assert_ne!(a.id, other.id);

            let tag = taxonomy_repo::ensure_tag_by_name(tx, "#Steuer")?;
            assert_eq!(taxonomy_repo::ensure_tag_by_name(tx, "steuer")?, tag);
            assert!(taxonomy_repo::ensure_tag_by_name(tx, "  ").is_err());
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
