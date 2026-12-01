use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::core::models::{
    ItemType, LinkedItem, NoteDetail, NoteFilter, NoteLinkRef, NotePatch, NoteSummary,
};
use crate::db::taxonomy_repo;
use crate::error::{CoreError, CoreResult};

const DEFAULT_LIMIT: u32 = 500;
const PREVIEW_CHARS: usize = 160;
/// Rohtext, aus dem die Vorschau berechnet wird (Markdown-Syntax fällt weg).
const PREVIEW_SOURCE_CHARS: u32 = 600;
const TAG_SEPARATOR: char = '\u{1f}';

/// Entfernt gängige Markdown-Syntax und kürzt auf `max_chars` Zeichen.
pub fn plain_preview(markdown: &str, max_chars: usize) -> String {
    let mut words: Vec<String> = Vec::new();
    for line in markdown.lines() {
        let mut line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") || is_rule(line) {
            continue;
        }
        line = line.trim_start_matches('>').trim_start();
        line = line.trim_start_matches('#').trim_start();
        for marker in [
            "- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] ", "- ", "* ", "+ ",
        ] {
            if let Some(rest) = line.strip_prefix(marker) {
                line = rest;
                break;
            }
        }
        if let Some((num, rest)) = line.split_once(". ") {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                line = rest;
            }
        }
        let cleaned = strip_inline(line);
        words.extend(cleaned.split_whitespace().map(str::to_string));
    }
    let text = words.join(" ");
    if text.chars().count() <= max_chars {
        text
    } else {
        let cut: String = text.chars().take(max_chars).collect();
        format!("{}…", cut.trim_end())
    }
}

fn is_rule(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    compact.len() >= 3
        && (compact.chars().all(|c| c == '-')
            || compact.chars().all(|c| c == '*')
            || compact.chars().all(|c| c == '_'))
}

/// `[text](url)` → `text`, Hervorhebungs- und Code-Marker entfallen.
fn strip_inline(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after
            .find("](")
            .and_then(|mid| after[mid + 2..].find(')').map(|end| (mid, mid + 2 + end)))
        {
            Some((mid, end)) => {
                out.push_str(&after[..mid]);
                rest = &after[end + 1..];
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace('`', "")
}

fn map_summary(row: &Row<'_>) -> rusqlite::Result<NoteSummary> {
    let raw_preview: String = row.get("raw_preview")?;
    let tag_names: String = row.get("tag_names")?;
    let mut tag_names: Vec<String> = tag_names
        .split(TAG_SEPARATOR)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    tag_names.sort_by_key(|t| t.to_lowercase());
    Ok(NoteSummary {
        id: row.get("id")?,
        title: row.get("title")?,
        preview: plain_preview(&raw_preview, PREVIEW_CHARS),
        category_id: row.get("category_id")?,
        pinned: row.get("pinned")?,
        is_favorite: row.get("is_favorite")?,
        is_archived: row.get("is_archived")?,
        linked_date: row.get("linked_date")?,
        tag_names,
        link_count: row.get("link_count")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

const SUMMARY_COLUMNS: &str = "n.id, n.title, substr(n.content_md, 1, :preview) AS raw_preview,
    n.category_id, n.pinned, n.is_favorite, n.is_archived, n.linked_date, n.created_at, n.updated_at,
    COALESCE((SELECT group_concat(t.name, char(31)) FROM item_tags it JOIN tags t ON t.id = it.tag_id
              WHERE it.item_type = 'note' AND it.item_id = n.id), '') AS tag_names,
    (SELECT count(*) FROM note_links l WHERE l.note_id = n.id) AS link_count";

pub fn list(conn: &Connection, filter: &NoteFilter) -> CoreResult<Vec<NoteSummary>> {
    let sql = format!(
        "SELECT {SUMMARY_COLUMNS}
         FROM notes n
         WHERE n.is_archived = :archived
           AND (:favorites = 0 OR n.is_favorite = 1)
           AND (:category IS NULL OR n.category_id = :category)
           AND (:tag IS NULL OR EXISTS (SELECT 1 FROM item_tags it
                WHERE it.item_type = 'note' AND it.item_id = n.id AND it.tag_id = :tag))
         ORDER BY n.pinned DESC,
           CASE WHEN :sort = 'title' THEN n.title END COLLATE NOCASE ASC,
           CASE WHEN :sort = 'created' THEN n.created_at END DESC,
           n.updated_at DESC, n.id
         LIMIT :limit"
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(
        rusqlite::named_params! {
            ":preview": PREVIEW_SOURCE_CHARS,
            ":archived": filter.archived,
            ":favorites": filter.favorites_only.unwrap_or(false),
            ":category": filter.category_id,
            ":tag": filter.tag_id,
            ":sort": filter.sort.unwrap_or_default().as_str(),
            ":limit": filter.limit.unwrap_or(DEFAULT_LIMIT),
        },
        map_summary,
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Notizen, die mit der Aufgabe bzw. dem Termin verknüpft sind (inkl. archivierter).
pub fn list_for_item(
    conn: &Connection,
    item_type: ItemType,
    item_id: &str,
) -> CoreResult<Vec<NoteSummary>> {
    let sql = format!(
        "SELECT {SUMMARY_COLUMNS}
         FROM note_links l JOIN notes n ON n.id = l.note_id
         WHERE l.item_type = :type AND l.item_id = :id
         ORDER BY n.is_archived, n.pinned DESC, n.updated_at DESC, n.id"
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(
        rusqlite::named_params! {
            ":preview": PREVIEW_SOURCE_CHARS,
            ":type": item_type.as_str(),
            ":id": item_id,
        },
        map_summary,
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> CoreResult<NoteDetail> {
    let note = conn
        .query_row(
            "SELECT id, title, content_md, category_id, pinned, is_favorite, is_archived,
                    linked_date, created_at, updated_at
             FROM notes WHERE id = ?1",
            [id],
            |r| {
                Ok(NoteDetail {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    content_md: r.get(2)?,
                    category_id: r.get(3)?,
                    pinned: r.get(4)?,
                    is_favorite: r.get(5)?,
                    is_archived: r.get(6)?,
                    linked_date: r.get(7)?,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                    tags: Vec::new(),
                    links: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Notiz {id}")))?;
    Ok(NoteDetail {
        tags: taxonomy_repo::tags_for_item(conn, ItemType::Note, id)?,
        links: links_for(conn, id)?,
        ..note
    })
}

pub fn exists(conn: &Connection, id: &str) -> CoreResult<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM notes WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

pub struct NewNote<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub content_md: &'a str,
    pub category_id: Option<&'a str>,
    pub pinned: bool,
    pub is_favorite: bool,
    pub linked_date: Option<&'a str>,
    pub now: &'a str,
}

pub fn insert(conn: &Connection, note: &NewNote<'_>) -> CoreResult<()> {
    conn.execute(
        "INSERT INTO notes (id, title, content_md, category_id, pinned, is_favorite, linked_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![
            note.id,
            note.title,
            note.content_md,
            note.category_id,
            note.pinned,
            note.is_favorite,
            note.linked_date,
            note.now
        ],
    )?;
    Ok(())
}

/// Schreibt nur tatsächlich geänderte Felder. `updated_at` wird nur bei Titel- oder
/// Inhaltsänderungen fortgeschrieben, nicht beim Anheften/Favorisieren/Archivieren.
/// Gibt zurück, ob sich etwas geändert hat.
pub fn update(conn: &Connection, id: &str, patch: &NotePatch, now: &str) -> CoreResult<bool> {
    let changed = conn.execute(
        "UPDATE notes SET
            title       = COALESCE(?2, title),
            content_md  = COALESCE(?3, content_md),
            pinned      = COALESCE(?4, pinned),
            is_favorite = COALESCE(?5, is_favorite),
            is_archived = COALESCE(?6, is_archived),
            updated_at  = CASE
                WHEN (?2 IS NOT NULL AND ?2 IS NOT title) OR (?3 IS NOT NULL AND ?3 IS NOT content_md)
                THEN ?7 ELSE updated_at END
         WHERE id = ?1
           AND ((?2 IS NOT NULL AND ?2 IS NOT title)
             OR (?3 IS NOT NULL AND ?3 IS NOT content_md)
             OR (?4 IS NOT NULL AND ?4 IS NOT pinned)
             OR (?5 IS NOT NULL AND ?5 IS NOT is_favorite)
             OR (?6 IS NOT NULL AND ?6 IS NOT is_archived))",
        params![
            id,
            patch.title,
            patch.content_md,
            patch.pinned,
            patch.is_favorite,
            patch.is_archived,
            now
        ],
    )?;
    Ok(changed > 0)
}

pub fn touch(conn: &Connection, id: &str, now: &str) -> CoreResult<()> {
    conn.execute(
        "UPDATE notes SET updated_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    Ok(())
}

pub fn set_category(
    conn: &Connection,
    id: &str,
    category_id: Option<&str>,
    now: &str,
) -> CoreResult<bool> {
    let changed = conn.execute(
        "UPDATE notes SET category_id = ?2, updated_at = ?3 WHERE id = ?1 AND category_id IS NOT ?2",
        params![id, category_id, now],
    )?;
    Ok(changed > 0)
}

pub fn delete(conn: &Connection, id: &str) -> CoreResult<bool> {
    Ok(conn.execute("DELETE FROM notes WHERE id = ?1", [id])? > 0)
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

pub fn links_for(conn: &Connection, note_id: &str) -> CoreResult<Vec<LinkedItem>> {
    let mut stmt = conn.prepare_cached(
        "SELECT * FROM (
            SELECT 'task' AS item_type, t.id AS item_id, t.title AS title,
                   COALESCE(t.due_at, t.scheduled_date) AS date,
                   t.status IN ('done', 'canceled') AS is_closed
            FROM note_links l JOIN tasks t ON l.item_type = 'task' AND t.id = l.item_id
            WHERE l.note_id = ?1
            UNION ALL
            SELECT 'event', e.id, e.title, e.start_at, e.status = 'canceled'
            FROM note_links l JOIN events e ON l.item_type = 'event' AND e.id = l.item_id
            WHERE l.note_id = ?1)
         ORDER BY item_type DESC, date IS NULL, date, title COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([note_id], map_linked_item)?;
    let mut items = Vec::new();
    for row in rows {
        items.extend(row?);
    }
    Ok(items)
}

/// Setzt die Verknüpfungen exakt auf `links`. Gibt zurück, ob sich etwas geändert hat.
pub fn set_links(
    conn: &Connection,
    note_id: &str,
    links: &[NoteLinkRef],
    now: &str,
) -> CoreResult<bool> {
    let current: Vec<NoteLinkRef> = links_for(conn, note_id)?
        .into_iter()
        .map(|l| NoteLinkRef {
            item_type: l.item_type,
            item_id: l.item_id,
        })
        .collect();
    let mut changed = false;
    for link in current.iter().filter(|l| !links.contains(l)) {
        conn.execute(
            "DELETE FROM note_links WHERE note_id = ?1 AND item_type = ?2 AND item_id = ?3",
            params![note_id, link.item_type.as_str(), link.item_id],
        )?;
        changed = true;
    }
    for link in links.iter().filter(|l| !current.contains(l)) {
        let inserted = conn.execute(
            "INSERT OR IGNORE INTO note_links (note_id, item_type, item_id, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![note_id, link.item_type.as_str(), link.item_id, now],
        );
        match inserted {
            Ok(n) => changed |= n > 0,
            Err(rusqlite::Error::SqliteFailure(_, Some(msg))) if msg.contains("FK violation") => {
                return Err(CoreError::validation(
                    "links",
                    format!(
                        "{} {} existiert nicht",
                        link.item_type.as_str(),
                        link.item_id
                    ),
                ));
            }
            Err(err) => return Err(err.into()),
        }
    }
    Ok(changed)
}

/// Kandidaten für die Verknüpfungsauswahl: Aufgaben und Termine, deren Titel `query`
/// enthält (leer = die zuletzt geänderten bzw. nächsten).
pub fn link_targets(conn: &Connection, query: &str, limit: u32) -> CoreResult<Vec<LinkedItem>> {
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
            SELECT 'event', id, title, start_at, status = 'canceled'
            FROM events WHERE title LIKE ?1 ESCAPE '\\'
            ORDER BY start_at DESC LIMIT ?2)",
    )?;
    let rows = stmt.query_map(params![pattern, limit], map_linked_item)?;
    let mut items = Vec::new();
    for row in rows {
        items.extend(row?);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::models::NoteSort;
    use crate::db::test_support::open_temp;
    use crate::db::{new_id, now_utc_iso};

    fn add(conn: &Connection, title: &str, content: &str, now: &str) -> String {
        let id = new_id();
        insert(
            conn,
            &NewNote {
                id: &id,
                title,
                content_md: content,
                category_id: None,
                pinned: false,
                is_favorite: false,
                linked_date: None,
                now,
            },
        )
        .unwrap();
        id
    }

    #[test]
    fn preview_strips_markdown() {
        let md = "# Titel\n\n- [ ] **Milch** kaufen\n1. [Link](https://x.y) und `code`\n```rust\nfn main() {}\n```\n---\n> Zitat";
        assert_eq!(
            plain_preview(md, 200),
            "Titel Milch kaufen Link und code fn main() {} Zitat"
        );
        assert_eq!(plain_preview("abcdef", 3), "abc…");
        assert_eq!(plain_preview("[kaputt(link", 50), "[kaputt(link");
    }

    #[test]
    fn list_filters_sorts_and_pins() {
        let t = open_temp();
        let (a, b, c) =
            t.db.write(|tx| {
                let a = add(tx, "Beta", "x", "2026-01-01T00:00:00.000Z");
                let b = add(tx, "alpha", "y", "2026-01-02T00:00:00.000Z");
                let c = add(tx, "Gamma", "z", "2026-01-03T00:00:00.000Z");
                update(
                    tx,
                    &a,
                    &NotePatch {
                        is_favorite: Some(true),
                        ..Default::default()
                    },
                    "2026-02-01T00:00:00.000Z",
                )?;
                update(
                    tx,
                    &c,
                    &NotePatch {
                        pinned: Some(true),
                        ..Default::default()
                    },
                    "2026-02-01T00:00:00.000Z",
                )?;
                taxonomy_repo::set_item_tags(tx, ItemType::Note, &b, &["projekt".into()])?;
                Ok((a, b, c))
            })
            .unwrap();

        let ids = |filter: NoteFilter| -> Vec<String> {
            t.db.read(|conn| list(conn, &filter))
                .unwrap()
                .into_iter()
                .map(|n| n.id)
                .collect()
        };
        assert_eq!(
            ids(NoteFilter::default()),
            vec![c.clone(), b.clone(), a.clone()]
        );
        assert_eq!(
            ids(NoteFilter {
                sort: Some(NoteSort::Title),
                ..Default::default()
            }),
            vec![c.clone(), b.clone(), a.clone()]
        );
        assert_eq!(
            ids(NoteFilter {
                favorites_only: Some(true),
                ..Default::default()
            }),
            vec![a.clone()]
        );
        let tag_id =
            t.db.read(|conn| taxonomy_repo::tags_for_item(conn, ItemType::Note, &b))
                .unwrap()[0]
                .id
                .clone();
        let tagged =
            t.db.read(|conn| {
                list(
                    conn,
                    &NoteFilter {
                        tag_id: Some(tag_id),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert_eq!(tagged.len(), 1);
        assert_eq!(tagged[0].tag_names, vec!["projekt"]);

        let note = t.db.read(|conn| get(conn, &a)).unwrap();
        assert_eq!(
            note.updated_at, "2026-01-01T00:00:00.000Z",
            "Favorisieren ändert updated_at nicht"
        );
    }

    #[test]
    fn update_is_noop_without_changes_and_bumps_on_content() {
        let t = open_temp();
        let id =
            t.db.write(|tx| Ok(add(tx, "T", "alt", "2026-01-01T00:00:00.000Z")))
                .unwrap();
        let same =
            t.db.write(|tx| {
                update(
                    tx,
                    &id,
                    &NotePatch {
                        content_md: Some("alt".into()),
                        ..Default::default()
                    },
                    "2026-03-01T00:00:00.000Z",
                )
            })
            .unwrap();
        assert!(!same);
        let changed =
            t.db.write(|tx| {
                update(
                    tx,
                    &id,
                    &NotePatch {
                        content_md: Some("neu".into()),
                        ..Default::default()
                    },
                    "2026-03-01T00:00:00.000Z",
                )
            })
            .unwrap();
        assert!(changed);
        let note = t.db.read(|c| get(c, &id)).unwrap();
        assert_eq!(
            (note.content_md.as_str(), note.updated_at.as_str()),
            ("neu", "2026-03-01T00:00:00.000Z")
        );
        assert_eq!(note.created_at, "2026-01-01T00:00:00.000Z");
    }

    #[test]
    fn links_are_validated_listed_and_cleaned_up() {
        let t = open_temp();
        let now = now_utc_iso();
        let (note, task, event) = t
            .db
            .write(|tx| {
                let note = add(tx, "Protokoll", "", &now);
                let task = new_id();
                tx.execute(
                    "INSERT INTO tasks (id, title, status, created_at, updated_at) VALUES (?1, 'Angebot schreiben', 'done', ?2, ?2)",
                    params![task, now],
                )?;
                let event = new_id();
                tx.execute(
                    "INSERT INTO events (id, title, start_at, end_at, created_at, updated_at)
                     VALUES (?1, 'Kundentermin', '2026-05-18T07:30:00.000Z', '2026-05-18T08:15:00.000Z', ?2, ?2)",
                    params![event, now],
                )?;
                Ok((note, task, event))
            })
            .unwrap();
        let refs = vec![
            NoteLinkRef {
                item_type: ItemType::Task,
                item_id: task.clone(),
            },
            NoteLinkRef {
                item_type: ItemType::Event,
                item_id: event.clone(),
            },
        ];
        assert!(t.db.write(|tx| set_links(tx, &note, &refs, &now)).unwrap());
        assert!(!t.db.write(|tx| set_links(tx, &note, &refs, &now)).unwrap());

        let links = t.db.read(|c| links_for(c, &note)).unwrap();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].item_type, ItemType::Task);
        assert!(links[0].is_closed);
        assert_eq!(links[1].date.as_deref(), Some("2026-05-18T07:30:00.000Z"));

        let back =
            t.db.read(|c| list_for_item(c, ItemType::Event, &event))
                .unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].link_count, 2);

        let missing = t.db.write(|tx| {
            set_links(
                tx,
                &note,
                &[NoteLinkRef {
                    item_type: ItemType::Task,
                    item_id: new_id(),
                }],
                &now,
            )
        });
        assert!(matches!(missing, Err(CoreError::Validation { .. })));

        let targets = t.db.read(|c| link_targets(c, "termin", 10)).unwrap();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].item_id, event);
        assert_eq!(t.db.read(|c| link_targets(c, "", 10)).unwrap().len(), 2);
        assert!(t
            .db
            .read(|c| link_targets(c, "100%_", 10))
            .unwrap()
            .is_empty());

        t.db.write(|tx| {
            tx.execute("DELETE FROM tasks WHERE id = ?1", [&task])?;
            tx.execute("DELETE FROM events WHERE id = ?1", [&event])?;
            Ok(())
        })
        .unwrap();
        assert!(t.db.read(|c| links_for(c, &note)).unwrap().is_empty());
        let rows: i64 =
            t.db.read(|c| Ok(c.query_row("SELECT count(*) FROM note_links", [], |r| r.get(0))?))
                .unwrap();
        assert_eq!(rows, 0, "Cleanup-Trigger entfernen verwaiste Verknüpfungen");
    }

    #[test]
    fn deleting_note_removes_tags_links_and_fts() {
        let t = open_temp();
        let now = now_utc_iso();
        let id =
            t.db.write(|tx| {
                let id = add(tx, "Weg damit", "inhalt", &now);
                taxonomy_repo::set_item_tags(tx, ItemType::Note, &id, &["temp".into()])?;
                Ok(id)
            })
            .unwrap();
        assert!(t.db.write(|tx| delete(tx, &id)).unwrap());
        let leftovers: i64 = t
            .db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT (SELECT count(*) FROM item_tags) + (SELECT count(*) FROM search_index WHERE item_id = ?1)",
                    [&id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(leftovers, 0);
        assert!(matches!(
            t.db.read(|c| get(c, &id)),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn migration_0002_keeps_existing_notes() {
        use crate::db::migrator;
        let mut conn = Connection::open_in_memory().unwrap();
        crate::db::apply_writer_pragmas(&conn).unwrap();
        let all = migrator::embedded().unwrap();
        migrator::run(&mut conn, None, &all[..1]).unwrap();
        let id = new_id();
        conn.execute(
            "INSERT INTO notes (id, title, pinned, created_at, updated_at) VALUES (?1, 'Alt', 1, 'x', 'x')",
            [&id],
        )
        .unwrap();
        migrator::run(&mut conn, None, &all).unwrap();
        let note = get(&conn, &id).unwrap();
        assert!(note.pinned && !note.is_favorite && note.links.is_empty());
        let bad = conn.execute("UPDATE notes SET is_favorite = 2 WHERE id = ?1", [&id]);
        assert!(bad.is_err(), "CHECK-Constraint auf is_favorite");
    }
}
