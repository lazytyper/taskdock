use rusqlite::{named_params, Connection};

use crate::core::models::{ItemType, SearchFilter, SearchHit, SearchSort};
use crate::error::CoreResult;

/// Wandelt freie Nutzereingabe in eine sichere FTS5-Query um: jedes Wort wird als
/// gequotetes Präfix-Token (`"wort"*`) behandelt, alle Wörter müssen vorkommen.
/// Dadurch können FTS5-Operatoren (`OR`, `NEAR`, `-`, `:`) aus der Eingabe keine
/// Syntaxfehler oder unerwarteten Abfragen auslösen.
pub fn to_fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

/// Sucht im FTS5-Index und reichert Treffer über die Quelltabellen um Datum und
/// Archivstatus an. Spaltengewichte in Tabellenreihenfolge: item_type, item_id,
/// title (10), body (2,5), tags_text (6).
pub fn search(
    conn: &Connection,
    query: &str,
    filter: &SearchFilter,
    limit: u32,
) -> CoreResult<Vec<SearchHit>> {
    let Some(fts_query) = to_fts_query(query) else {
        return Ok(Vec::new());
    };
    let types: String = filter
        .item_types
        .iter()
        .flatten()
        .map(|t| format!(",{}", t.as_str()))
        .collect();
    let sort = match filter.sort.unwrap_or_default() {
        SearchSort::Relevance => "relevance",
        SearchSort::Date => "date",
    };
    let mut stmt = conn.prepare_cached(
        "SELECT item_type, item_id, title, title_hl, snippet, rank, item_date, is_archived
         FROM (
            SELECT search_index.item_type AS item_type,
                   search_index.item_id AS item_id,
                   search_index.title AS title,
                   highlight(search_index, 2, char(2), char(3)) AS title_hl,
                   snippet(search_index, 3, char(2), char(3), '…', 16) AS snippet,
                   bm25(search_index, 0.0, 0.0, 10.0, 2.5, 6.0) AS rank,
                   CASE search_index.item_type
                       WHEN 'note' THEN n.updated_at
                       WHEN 'task' THEN t.updated_at
                       WHEN 'event' THEN e.start_at
                       WHEN 'link' THEN l.updated_at
                   END AS item_date,
                   CASE search_index.item_type
                       WHEN 'note' THEN n.is_archived
                       WHEN 'task' THEN t.status IN ('done', 'canceled')
                       ELSE 0
                   END AS is_archived
            FROM search_index
            LEFT JOIN notes n  ON search_index.item_type = 'note'  AND n.id = search_index.item_id
            LEFT JOIN tasks t  ON search_index.item_type = 'task'  AND t.id = search_index.item_id
            LEFT JOIN events e ON search_index.item_type = 'event' AND e.id = search_index.item_id
            LEFT JOIN links l  ON search_index.item_type = 'link'  AND l.id = search_index.item_id
            WHERE search_index MATCH :query
              AND (:types = '' OR instr(:types || ',', ',' || search_index.item_type || ',') > 0)
         )
         WHERE item_date IS NOT NULL
           AND (:from IS NULL OR item_date >= :from)
           AND (:to IS NULL OR item_date < :to)
           AND (:archived = 1 OR is_archived = 0)
         ORDER BY CASE WHEN :sort = 'date' THEN item_date END DESC, rank, item_id
         LIMIT :limit",
    )?;
    let rows = stmt.query_map(
        named_params! {
            ":query": fts_query,
            ":types": types,
            ":from": filter.date_from,
            ":to": filter.date_to,
            ":archived": filter.include_archived.unwrap_or(true),
            ":sort": sort,
            ":limit": limit,
        },
        |row| {
            let item_type: String = row.get(0)?;
            let Some(item_type) = ItemType::parse(&item_type) else {
                return Ok(None);
            };
            Ok(Some(SearchHit {
                item_type,
                item_id: row.get(1)?,
                title: row.get(2)?,
                title_highlighted: row.get(3)?,
                snippet: row.get(4)?,
                rank: row.get(5)?,
                item_date: row.get(6)?,
                is_archived: row.get(7)?,
            }))
        },
    )?;
    let mut hits = Vec::new();
    for row in rows {
        hits.extend(row?);
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_support::open_temp;
    use crate::db::{new_id, taxonomy_repo};
    use rusqlite::params;

    fn all() -> SearchFilter {
        SearchFilter::default()
    }

    #[test]
    fn query_sanitizer_neutralises_operators() {
        assert_eq!(to_fts_query("   "), None);
        assert_eq!(
            to_fts_query("steuer 2026").unwrap(),
            "\"steuer\"* \"2026\"*"
        );
        assert_eq!(
            to_fts_query("a\"b OR -c").unwrap(),
            "\"a\"\"b\"* \"OR\"* \"c\"*"
        );
    }

    #[test]
    fn finds_titles_and_ranks_title_matches_first() {
        let t = open_temp();
        t.db.write(|tx| {
            tx.execute(
                "INSERT INTO notes (id, title, content_md, created_at, updated_at)
                 VALUES (?1, 'Einkaufsliste', 'Milch und Brot für die Steuerberaterin', 'x', 'x')",
                [new_id()],
            )?;
            tx.execute(
                "INSERT INTO tasks (id, title, created_at, updated_at) VALUES (?1, 'Steuererklärung', 'x', 'x')",
                [new_id()],
            )?;
            Ok(())
        })
        .unwrap();
        let hits = t.db.read(|c| search(c, "steuer", &all(), 10)).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].item_type, ItemType::Task);
        assert_eq!(hits[0].title_highlighted, "\u{2}Steuererklärung\u{3}");
        assert!(hits[1].snippet.contains('\u{2}'));
        assert!(t
            .db
            .read(|c| search(c, "NEAR(", &all(), 10))
            .unwrap()
            .is_empty());
    }

    /// Gewichte (0, 0, 10, 2.5, 6): Titel vor Tags vor Inhalt.
    #[test]
    fn bm25_weights_rank_title_over_tags_over_body() {
        let t = open_temp();
        let (title, tagged, body) = t
            .db
            .write(|tx| {
                let mut ids = Vec::new();
                for (title, content) in [
                    ("Quartalsbericht", "Zahlen"),
                    ("Notiz B", "Zahlen"),
                    ("Notiz C", "Der Quartalsbericht kommt später"),
                ] {
                    let id = new_id();
                    tx.execute(
                        "INSERT INTO notes (id, title, content_md, created_at, updated_at) VALUES (?1, ?2, ?3, 'x', 'x')",
                        params![id, title, content],
                    )?;
                    ids.push(id);
                }
                taxonomy_repo::set_item_tags(tx, ItemType::Note, &ids[1], &["quartalsbericht".into()])?;
                Ok((ids[0].clone(), ids[1].clone(), ids[2].clone()))
            })
            .unwrap();
        let order: Vec<String> =
            t.db.read(|c| search(c, "quartalsbericht", &all(), 10))
                .unwrap()
                .into_iter()
                .map(|h| h.item_id)
                .collect();
        assert_eq!(order, vec![title, tagged, body]);
    }

    #[test]
    fn filters_by_type_date_and_archive_and_sorts_by_date() {
        let t = open_temp();
        let (old_note, archived_note, task, event) = t
            .db
            .write(|tx| {
                let old_note = new_id();
                tx.execute(
                    "INSERT INTO notes (id, title, created_at, updated_at) VALUES (?1, 'Projekt Alt', ?2, ?2)",
                    params![old_note, "2025-03-01T10:00:00.000Z"],
                )?;
                let archived_note = new_id();
                tx.execute(
                    "INSERT INTO notes (id, title, is_archived, created_at, updated_at) VALUES (?1, 'Projekt Archiv', 1, ?2, ?2)",
                    params![archived_note, "2026-02-01T10:00:00.000Z"],
                )?;
                let task = new_id();
                tx.execute(
                    "INSERT INTO tasks (id, title, status, created_at, updated_at, completed_at) VALUES (?1, 'Projekt abschließen', 'done', ?2, ?2, ?2)",
                    params![task, "2026-01-15T10:00:00.000Z"],
                )?;
                let event = new_id();
                tx.execute(
                    "INSERT INTO events (id, title, start_at, end_at, created_at, updated_at)
                     VALUES (?1, 'Projekt-Kickoff', '2026-06-01T08:00:00.000Z', '2026-06-01T09:00:00.000Z', 'x', 'x')",
                    [&event],
                )?;
                Ok((old_note, archived_note, task, event))
            })
            .unwrap();
        let ids = |filter: SearchFilter| -> Vec<String> {
            t.db.read(|c| search(c, "projekt", &filter, 50))
                .unwrap()
                .into_iter()
                .map(|h| h.item_id)
                .collect()
        };

        assert_eq!(
            ids(SearchFilter {
                sort: Some(SearchSort::Date),
                ..all()
            }),
            vec![
                event.clone(),
                archived_note.clone(),
                task.clone(),
                old_note.clone()
            ]
        );
        assert_eq!(
            ids(SearchFilter {
                item_types: Some(vec![ItemType::Note]),
                sort: Some(SearchSort::Date),
                ..all()
            }),
            vec![archived_note.clone(), old_note.clone()]
        );
        assert_eq!(
            ids(SearchFilter {
                item_types: Some(vec![ItemType::Task, ItemType::Event]),
                sort: Some(SearchSort::Date),
                ..all()
            }),
            vec![event.clone(), task.clone()]
        );
        assert_eq!(
            ids(SearchFilter {
                include_archived: Some(false),
                sort: Some(SearchSort::Date),
                ..all()
            }),
            vec![event.clone(), old_note.clone()]
        );
        assert_eq!(
            ids(SearchFilter {
                date_from: Some("2026-01-01T00:00:00.000Z".into()),
                date_to: Some("2026-03-01T00:00:00.000Z".into()),
                sort: Some(SearchSort::Date),
                ..all()
            }),
            vec![archived_note.clone(), task.clone()]
        );
        let hit =
            t.db.read(|c| search(c, "archiv", &all(), 5))
                .unwrap()
                .remove(0);
        assert!(hit.is_archived);
        assert_eq!(hit.item_date, "2026-02-01T10:00:00.000Z");
    }

    #[test]
    fn note_lifecycle_keeps_fts_in_sync() {
        let t = open_temp();
        let id = new_id();
        let count = |q: &str| t.db.read(|c| search(c, q, &all(), 10)).unwrap().len();
        t.db.write(|tx| {
            tx.execute(
                "INSERT INTO notes (id, title, content_md, created_at, updated_at) VALUES (?1, 'Rezept', 'Zwiebeln anbraten', 'x', 'x')",
                [&id],
            )?;
            Ok(())
        })
        .unwrap();
        assert_eq!(count("zwiebel"), 1);
        t.db.write(|tx| {
            tx.execute(
                "UPDATE notes SET content_md = 'Knoblauch schälen' WHERE id = ?1",
                [&id],
            )?;
            Ok(())
        })
        .unwrap();
        assert_eq!(count("zwiebel"), 0, "alter Inhalt verschwindet");
        assert_eq!(count("knoblauch"), 1);
        t.db.write(|tx| {
            tx.execute(
                "UPDATE notes SET is_archived = 1, pinned = 1 WHERE id = ?1",
                [&id],
            )?;
            Ok(())
        })
        .unwrap();
        assert_eq!(
            count("knoblauch"),
            1,
            "Archivieren entfernt nicht aus dem Index"
        );
        let rows: i64 =
            t.db.read(|c| {
                Ok(c.query_row(
                    "SELECT count(*) FROM search_index WHERE item_id = ?1",
                    [&id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(rows, 1, "genau ein FTS-Eintrag pro Notiz");
        t.db.write(|tx| {
            tx.execute("DELETE FROM notes WHERE id = ?1", [&id])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(count("rezept"), 0);
    }
}
