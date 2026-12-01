use rusqlite::{params, Connection};

use crate::core::models::{ItemType, SearchHit};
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

pub fn search(conn: &Connection, query: &str, limit: u32) -> CoreResult<Vec<SearchHit>> {
    let Some(fts_query) = to_fts_query(query) else {
        return Ok(Vec::new());
    };
    // Spaltengewichte in Tabellenreihenfolge: item_type, item_id, title, body, tags_text.
    let mut stmt = conn.prepare_cached(
        "SELECT item_type, item_id, title,
                snippet(search_index, 3, char(2), char(3), '…', 12) AS snippet,
                bm25(search_index, 0.0, 0.0, 10.0, 2.5, 6.0) AS rank
         FROM search_index
         WHERE search_index MATCH ?1
         ORDER BY rank
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![fts_query, limit], |row| {
        let item_type: String = row.get(0)?;
        Ok((
            item_type,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        ))
    })?;
    let mut hits = Vec::new();
    for row in rows {
        let (item_type, item_id, title, snippet, rank): (String, String, String, String, f64) =
            row?;
        if let Some(item_type) = ItemType::parse(&item_type) {
            hits.push(SearchHit {
                item_type,
                item_id,
                title,
                snippet,
                rank,
            });
        }
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_support::open_temp;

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
                [crate::db::new_id()],
            )?;
            tx.execute(
                "INSERT INTO tasks (id, title, created_at, updated_at) VALUES (?1, 'Steuererklärung', 'x', 'x')",
                [crate::db::new_id()],
            )?;
            Ok(())
        })
        .unwrap();
        let hits = t.db.read(|c| search(c, "steuer", 10)).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].item_type, ItemType::Task);
        assert!(hits[1].snippet.contains('\u{2}'));
        assert!(t.db.read(|c| search(c, "NEAR(", 10)).unwrap().is_empty());
    }
}
