use rusqlite::{params, Connection, Row};

use crate::core::models::{NoteFilter, NoteSummary};
use crate::error::CoreResult;

const DEFAULT_LIMIT: u32 = 500;
const PREVIEW_CHARS: u32 = 160;

fn map_summary(row: &Row<'_>) -> rusqlite::Result<NoteSummary> {
    Ok(NoteSummary {
        id: row.get("id")?,
        title: row.get("title")?,
        preview: row.get("preview")?,
        pinned: row.get("pinned")?,
        is_archived: row.get("is_archived")?,
        linked_date: row.get("linked_date")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn list(conn: &Connection, filter: &NoteFilter) -> CoreResult<Vec<NoteSummary>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, title, substr(content_md, 1, ?3) AS preview, pinned, is_archived, linked_date, updated_at
         FROM notes
         WHERE is_archived = ?1
         ORDER BY pinned DESC, updated_at DESC, id
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(
        params![
            filter.archived,
            filter.limit.unwrap_or(DEFAULT_LIMIT),
            PREVIEW_CHARS
        ],
        map_summary,
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}
