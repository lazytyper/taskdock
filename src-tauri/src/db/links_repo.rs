//! Persistenz für die Linksammlung und Relationen zu Aufgaben/Notizen.

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::core::models::{
    ItemType, LinkCategory, LinkCreateInput, LinkDetail, LinkFilter, LinkPatch, LinkRelationRef,
    LinkSummary, LinkedItem, TagRef,
};
use crate::db::{self, search_repo, taxonomy_repo};
use crate::error::{CoreError, CoreResult};

const DEFAULT_LIMIT: u32 = 500;
const TAG_SEPARATOR: char = '\u{1f}';

fn map_summary(row: &Row<'_>) -> rusqlite::Result<LinkSummary> {
    let category: String = row.get("category")?;
    let tag_names: String = row.get("tag_names")?;
    let mut tag_names: Vec<String> = tag_names
        .split(TAG_SEPARATOR)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    tag_names.sort_by_key(|t| t.to_lowercase());
    Ok(LinkSummary {
        id: row.get("id")?,
        url: row.get("url")?,
        title: row.get("title")?,
        description: row.get("description")?,
        category: LinkCategory::parse(&category).unwrap_or(LinkCategory::Other),
        is_favorite: row.get("is_favorite")?,
        tag_names,
        relation_count: row.get("relation_count")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

const SUMMARY_COLUMNS: &str = "l.id, l.url, l.title, l.description, l.category, l.is_favorite,
    l.created_at, l.updated_at,
    COALESCE((SELECT group_concat(t.name, char(31)) FROM link_tags lt JOIN tags t ON t.id = lt.tag_id
              WHERE lt.link_id = l.id), '') AS tag_names,
    (SELECT count(*) FROM link_relations r WHERE r.link_id = l.id) AS relation_count";

pub fn list(conn: &Connection, filter: &LinkFilter) -> CoreResult<Vec<LinkSummary>> {
    let fts_ids: Option<Vec<String>> = match filter.query.as_deref().map(str::trim) {
        Some(q) if !q.is_empty() => {
            let hits = search_repo::search(
                conn,
                q,
                &crate::core::models::SearchFilter {
                    item_types: Some(vec![ItemType::Link]),
                    include_archived: Some(true),
                    limit: Some(filter.limit.unwrap_or(DEFAULT_LIMIT)),
                    ..Default::default()
                },
                filter.limit.unwrap_or(DEFAULT_LIMIT),
            )?;
            Some(hits.into_iter().map(|h| h.item_id).collect())
        }
        _ => None,
    };

    if let Some(ids) = &fts_ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
    }

    let sql = format!(
        "SELECT {SUMMARY_COLUMNS}
         FROM links l
         WHERE (:favorites = 0 OR l.is_favorite = 1)
           AND (:category IS NULL OR l.category = :category)
           AND (:tag IS NULL OR EXISTS (SELECT 1 FROM link_tags lt
                WHERE lt.link_id = l.id AND lt.tag_id = :tag))
           AND (:fts = 0 OR l.id IN (SELECT value FROM json_each(:fts_ids)))
         ORDER BY
           CASE WHEN :sort = 'title' THEN l.title END COLLATE NOCASE ASC,
           CASE WHEN :sort = 'created' THEN l.created_at END DESC,
           l.updated_at DESC, l.id
         LIMIT :limit"
    );
    let fts_json = fts_ids
        .as_ref()
        .map(|ids| serde_json::to_string(ids).unwrap_or_else(|_| "[]".into()));
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(
        rusqlite::named_params! {
            ":favorites": filter.favorites_only.unwrap_or(false),
            ":category": filter.category.map(|c| c.as_str()),
            ":tag": filter.tag_id,
            ":fts": fts_ids.is_some(),
            ":fts_ids": fts_json.as_deref().unwrap_or("[]"),
            ":sort": filter.sort.unwrap_or_default().as_str(),
            ":limit": filter.limit.unwrap_or(DEFAULT_LIMIT),
        },
        map_summary,
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> CoreResult<LinkDetail> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, url, title, description, category, is_favorite, created_at, updated_at
         FROM links WHERE id = ?1",
    )?;
    let link = stmt
        .query_row([id], |r| {
            let category: String = r.get(4)?;
            Ok(LinkDetail {
                id: r.get(0)?,
                url: r.get(1)?,
                title: r.get(2)?,
                description: r.get(3)?,
                category: LinkCategory::parse(&category).unwrap_or(LinkCategory::Other),
                is_favorite: r.get(5)?,
                tags: Vec::new(),
                relations: Vec::new(),
                created_at: r.get(6)?,
                updated_at: r.get(7)?,
            })
        })
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Link {id}")))?;
    Ok(LinkDetail {
        tags: tags_for_link(conn, id)?,
        relations: relations_for(conn, id)?,
        ..link
    })
}

pub fn tags_for_link(conn: &Connection, link_id: &str) -> CoreResult<Vec<TagRef>> {
    let mut stmt = conn.prepare_cached(
        "SELECT t.id, t.name, t.color
         FROM link_tags lt JOIN tags t ON t.id = lt.tag_id
         WHERE lt.link_id = ?1
         ORDER BY t.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([link_id], |r| {
        Ok(TagRef {
            id: r.get(0)?,
            name: r.get(1)?,
            color: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Setzt die Tags eines Links exakt auf `names`.
pub fn set_tags(conn: &Connection, link_id: &str, names: &[String]) -> CoreResult<bool> {
    let mut wanted: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let id = taxonomy_repo::ensure_tag_by_name(conn, name)?;
        if !wanted.contains(&id) {
            wanted.push(id);
        }
    }
    let current: Vec<String> = tags_for_link(conn, link_id)?
        .into_iter()
        .map(|t| t.id)
        .collect();
    let mut changed = false;
    for id in current.iter().filter(|id| !wanted.contains(id)) {
        conn.execute(
            "DELETE FROM link_tags WHERE link_id = ?1 AND tag_id = ?2",
            params![link_id, id],
        )?;
        changed = true;
    }
    let now = db::now_utc_iso();
    for id in wanted.iter().filter(|id| !current.contains(id)) {
        conn.execute(
            "INSERT INTO link_tags (link_id, tag_id, created_at) VALUES (?1, ?2, ?3)",
            params![link_id, id, now],
        )?;
        changed = true;
    }
    Ok(changed)
}

pub fn exists(conn: &Connection, id: &str) -> CoreResult<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM links WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

pub struct NewLink<'a> {
    pub id: &'a str,
    pub url: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub category: LinkCategory,
    pub is_favorite: bool,
    pub now: &'a str,
}

pub fn insert(conn: &Connection, link: &NewLink<'_>) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO links (id, url, title, description, category, is_favorite, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![
            link.id,
            link.url,
            link.title,
            link.description,
            link.category.as_str(),
            link.is_favorite,
            link.now
        ],
    )?;
    Ok(())
}

pub fn update(conn: &Connection, id: &str, patch: &LinkPatch, now: &str) -> CoreResult<bool> {
    let changed = conn.execute(
        "UPDATE links SET
            url         = COALESCE(?2, url),
            title       = COALESCE(?3, title),
            description = COALESCE(?4, description),
            category    = COALESCE(?5, category),
            is_favorite = COALESCE(?6, is_favorite),
            updated_at  = CASE
                WHEN (?2 IS NOT NULL AND ?2 IS NOT url)
                  OR (?3 IS NOT NULL AND ?3 IS NOT title)
                  OR (?4 IS NOT NULL AND ?4 IS NOT description)
                  OR (?5 IS NOT NULL AND ?5 IS NOT category)
                THEN ?7 ELSE updated_at END
         WHERE id = ?1
           AND ((?2 IS NOT NULL AND ?2 IS NOT url)
             OR (?3 IS NOT NULL AND ?3 IS NOT title)
             OR (?4 IS NOT NULL AND ?4 IS NOT description)
             OR (?5 IS NOT NULL AND ?5 IS NOT category)
             OR (?6 IS NOT NULL AND ?6 IS NOT is_favorite))",
        params![
            id,
            patch.url,
            patch.title,
            patch.description,
            patch.category.map(|c| c.as_str()),
            patch.is_favorite,
            now
        ],
    )?;
    Ok(changed > 0)
}

pub fn touch(conn: &Connection, id: &str, now: &str) -> CoreResult<()> {
    conn.execute(
        "UPDATE links SET updated_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> CoreResult<bool> {
    Ok(conn.execute("DELETE FROM links WHERE id = ?1", [id])? > 0)
}

fn map_linked_item(r: &Row<'_>) -> rusqlite::Result<Option<LinkedItem>> {
    let item_type: String = r.get(0)?;
    let Some(item_type) = ItemType::parse(&item_type) else {
        return Ok(None);
    };
    Ok(Some(LinkedItem {
        item_type,
        item_id: r.get(1)?,
        title: r.get(2)?,
        date: r.get(3)?,
        is_closed: r.get(4)?,
    }))
}

pub fn relations_for(conn: &Connection, link_id: &str) -> CoreResult<Vec<LinkedItem>> {
    let mut stmt = conn.prepare_cached(
        "SELECT * FROM (
            SELECT 'task' AS item_type, t.id AS item_id, t.title AS title,
                   COALESCE(t.due_at, t.scheduled_date) AS date,
                   t.status IN ('done', 'canceled') AS is_closed
            FROM link_relations r JOIN tasks t ON r.item_type = 'task' AND t.id = r.item_id
            WHERE r.link_id = ?1
            UNION ALL
            SELECT 'note', n.id, n.title, n.updated_at, n.is_archived
            FROM link_relations r JOIN notes n ON r.item_type = 'note' AND n.id = r.item_id
            WHERE r.link_id = ?1)
         ORDER BY item_type DESC, date IS NULL, date, title COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([link_id], map_linked_item)?;
    let mut items = Vec::new();
    for row in rows {
        items.extend(row?);
    }
    Ok(items)
}

pub fn set_relations(
    conn: &Connection,
    link_id: &str,
    relations: &[LinkRelationRef],
    now: &str,
) -> CoreResult<bool> {
    let current: Vec<LinkRelationRef> = relations_for(conn, link_id)?
        .into_iter()
        .map(|l| LinkRelationRef {
            item_type: l.item_type,
            item_id: l.item_id,
        })
        .collect();
    let mut changed = false;
    for rel in current.iter().filter(|l| !relations.contains(l)) {
        conn.execute(
            "DELETE FROM link_relations WHERE link_id = ?1 AND item_type = ?2 AND item_id = ?3",
            params![link_id, rel.item_type.as_str(), rel.item_id],
        )?;
        changed = true;
    }
    for rel in relations.iter().filter(|l| !current.contains(l)) {
        let inserted = conn.execute(
            "INSERT OR IGNORE INTO link_relations (link_id, item_type, item_id, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![link_id, rel.item_type.as_str(), rel.item_id, now],
        );
        match inserted {
            Ok(n) => changed |= n > 0,
            Err(rusqlite::Error::SqliteFailure(_, Some(msg))) if msg.contains("FK violation") => {
                return Err(CoreError::validation(
                    "relations",
                    format!("{} {} existiert nicht", rel.item_type.as_str(), rel.item_id),
                ));
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(changed)
}

pub fn add_relation(
    conn: &Connection,
    link_id: &str,
    item_type: ItemType,
    item_id: &str,
    now: &str,
) -> CoreResult<()> {
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO link_relations (link_id, item_type, item_id, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![link_id, item_type.as_str(), item_id, now],
    );
    match inserted {
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(_, Some(msg))) if msg.contains("FK violation") => {
            Err(CoreError::validation(
                "relations",
                format!("{} {item_id} existiert nicht", item_type.as_str()),
            ))
        }
        Err(err) => Err(err.into()),
    }
}

/// Kandidaten für Relationen: Aufgaben und Notizen.
pub fn relation_targets(conn: &Connection, query: &str, limit: u32) -> CoreResult<Vec<LinkedItem>> {
    let pattern = format!(
        "%{}%",
        query
            .trim()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let mut stmt = conn.prepare_cached(
        "SELECT * FROM (
            SELECT 'task', id, title, COALESCE(due_at, scheduled_date), status IN ('done', 'canceled')
            FROM tasks WHERE title LIKE ?1 ESCAPE '\\'
            ORDER BY status IN ('done', 'canceled'), updated_at DESC LIMIT ?2)
         UNION ALL
         SELECT * FROM (
            SELECT 'note', id, title, updated_at, is_archived
            FROM notes WHERE title LIKE ?1 ESCAPE '\\'
            ORDER BY is_archived, updated_at DESC LIMIT ?2)
         ORDER BY 1 DESC, 4 IS NULL, 4, 3 COLLATE NOCASE
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![pattern, limit], map_linked_item)?;
    let mut items = Vec::new();
    for row in rows {
        items.extend(row?);
    }
    Ok(items)
}

/// Hilfsfunktion für Tests / Capture: Link anlegen ohne Service-Schicht.
#[allow(dead_code)]
pub fn insert_from_input(conn: &Connection, input: &LinkCreateInput) -> CoreResult<String> {
    use crate::core::link_classify::{classify_url, normalize_url, title_from_url};
    let url = normalize_url(&input.url).map_err(|m| CoreError::validation("url", m))?;
    let title = input
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| title_from_url(&url));
    let id = db::new_id();
    let now = db::now_utc_iso();
    insert(
        conn,
        &NewLink {
            id: &id,
            url: &url,
            title: &title,
            description: input.description.as_deref().unwrap_or(""),
            category: input.category.unwrap_or_else(|| classify_url(&url)),
            is_favorite: input.is_favorite.unwrap_or(false),
            now: &now,
        },
    )?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::link_classify::classify_url;
    use crate::db::test_support::open_temp;

    #[test]
    fn insert_list_update_delete() {
        let t = open_temp();
        let id =
            t.db.write(|tx| {
                let id = db::new_id();
                let now = db::now_utc_iso();
                let url = "https://www.youtube.com/watch?v=abc123";
                insert(
                    tx,
                    &NewLink {
                        id: &id,
                        url,
                        title: "Demo",
                        description: "desc",
                        category: classify_url(url),
                        is_favorite: true,
                        now: &now,
                    },
                )?;
                Ok(id)
            })
            .unwrap();

        let listed =
            t.db.read(|c| {
                list(
                    c,
                    &LinkFilter {
                        favorites_only: Some(true),
                        category: Some(LinkCategory::YoutubeVideo),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, id);
        assert_eq!(listed[0].category, LinkCategory::YoutubeVideo);

        t.db.write(|tx| {
            update(
                tx,
                &id,
                &LinkPatch {
                    title: Some("Neu".into()),
                    ..Default::default()
                },
                &db::now_utc_iso(),
            )
        })
        .unwrap();
        let detail = t.db.read(|c| get(c, &id)).unwrap();
        assert_eq!(detail.title, "Neu");

        assert!(t.db.write(|tx| delete(tx, &id)).unwrap());
        assert!(t.db.read(|c| get(c, &id)).is_err());
    }
}
