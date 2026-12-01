use rusqlite::{params, Connection, Row};

use crate::core::models::{EventStatus, EventSummary};
use crate::error::CoreResult;

fn map_summary(row: &Row<'_>) -> rusqlite::Result<EventSummary> {
    let status: String = row.get("status")?;
    Ok(EventSummary {
        id: row.get("id")?,
        title: row.get("title")?,
        location: row.get("location")?,
        start_at: row.get("start_at")?,
        end_at: row.get("end_at")?,
        is_all_day: row.get("is_all_day")?,
        timezone: row.get("timezone")?,
        status: EventStatus::parse(&status).unwrap_or(EventStatus::Confirmed),
        category_id: row.get("category_id")?,
        is_recurring: row.get("is_recurring")?,
    })
}

/// Gespeicherte (nicht expandierte) Termine, die `[range_start, range_end)` überschneiden.
pub fn list_in_range(
    conn: &Connection,
    range_start: &str,
    range_end: &str,
) -> CoreResult<Vec<EventSummary>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, title, location, start_at, end_at, is_all_day, timezone, status, category_id,
                recurrence_rule_id IS NOT NULL AS is_recurring
         FROM events
         WHERE status != 'canceled' AND start_at < ?2 AND end_at >= ?1
         ORDER BY start_at, end_at, id",
    )?;
    let rows = stmt.query_map(params![range_start, range_end], map_summary)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_support::open_temp;

    #[test]
    fn returns_only_overlapping_events() {
        let t = open_temp();
        t.db.write(|tx| {
            for (title, start, end) in [
                (
                    "Vorher",
                    "2026-05-01T08:00:00.000Z",
                    "2026-05-01T09:00:00.000Z",
                ),
                (
                    "Drin",
                    "2026-05-18T07:30:00.000Z",
                    "2026-05-18T08:15:00.000Z",
                ),
                (
                    "Danach",
                    "2026-06-01T08:00:00.000Z",
                    "2026-06-01T09:00:00.000Z",
                ),
            ] {
                tx.execute(
                    "INSERT INTO events (id, title, start_at, end_at, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 'x', 'x')",
                    params![crate::db::new_id(), title, start, end],
                )?;
            }
            Ok(())
        })
        .unwrap();
        let hits =
            t.db.read(|c| list_in_range(c, "2026-05-10T00:00:00.000Z", "2026-05-20T00:00:00.000Z"))
                .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Drin");
    }
}
