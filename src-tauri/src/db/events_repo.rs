use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use crate::core::models::EventStatus;
use crate::core::recurrence_engine::RRule;
use crate::db::now_utc_iso;
use crate::error::{CoreError, CoreResult};

/// Vollständiger Datensatz eines Termins inklusive (optionaler) Serienregel.
#[derive(Debug, Clone)]
pub struct EventRow {
    pub id: String,
    pub title: String,
    pub description_md: String,
    pub location: String,
    pub category_id: Option<String>,
    pub color: Option<String>,
    pub recurrence_rule_id: Option<String>,
    pub start_at: String,
    pub end_at: String,
    pub is_all_day: bool,
    pub timezone: String,
    pub status: EventStatus,
    pub reminder_minutes: Option<u32>,
    pub series_id: Option<String>,
    pub original_start_at: Option<String>,
    pub ical_uid: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub rrule_text: Option<String>,
    pub exception_dates: Vec<String>,
}

const SELECT_ROW: &str = "SELECT e.id, e.title, e.description_md, e.location, e.category_id, e.color,
        e.recurrence_rule_id, e.start_at, e.end_at, e.is_all_day, e.timezone, e.status,
        e.reminder_minutes, e.series_id, e.original_start_at, e.ical_uid, e.created_at, e.updated_at,
        r.rrule_text, r.exception_dates
     FROM events e LEFT JOIN recurrence_rules r ON r.id = e.recurrence_rule_id";

fn map_row(row: &Row<'_>) -> rusqlite::Result<EventRow> {
    let status: String = row.get("status")?;
    let exceptions: Option<String> = row.get("exception_dates")?;
    Ok(EventRow {
        id: row.get("id")?,
        title: row.get("title")?,
        description_md: row.get("description_md")?,
        location: row.get("location")?,
        category_id: row.get("category_id")?,
        color: row.get("color")?,
        recurrence_rule_id: row.get("recurrence_rule_id")?,
        start_at: row.get("start_at")?,
        end_at: row.get("end_at")?,
        is_all_day: row.get("is_all_day")?,
        timezone: row.get("timezone")?,
        status: EventStatus::parse(&status).unwrap_or(EventStatus::Confirmed),
        reminder_minutes: row.get("reminder_minutes")?,
        series_id: row.get("series_id")?,
        original_start_at: row.get("original_start_at")?,
        ical_uid: row.get("ical_uid")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        rrule_text: row.get("rrule_text")?,
        exception_dates: exceptions
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default(),
    })
}

pub fn status_str(status: EventStatus) -> &'static str {
    match status {
        EventStatus::Confirmed => "confirmed",
        EventStatus::Tentative => "tentative",
        EventStatus::Canceled => "canceled",
    }
}

pub fn find(conn: &Connection, id: &str) -> CoreResult<Option<EventRow>> {
    let sql = format!("{SELECT_ROW} WHERE e.id = ?1");
    Ok(conn
        .prepare_cached(&sql)?
        .query_row([id], map_row)
        .optional()?)
}

pub fn get(conn: &Connection, id: &str) -> CoreResult<EventRow> {
    find(conn, id)?.ok_or_else(|| CoreError::NotFound(format!("Termin {id}")))
}

pub fn find_by_uid(conn: &Connection, uid: &str) -> CoreResult<Option<EventRow>> {
    let sql = format!("{SELECT_ROW} WHERE e.ical_uid = ?1");
    Ok(conn
        .prepare_cached(&sql)?
        .query_row([uid], map_row)
        .optional()?)
}

/// Termine, die für `[from, to)` relevant sein können: Einzeltermine (inkl. abgespaltener
/// Instanzen), die den Bereich überschneiden, sowie alle Serien-Master, die vor `to` beginnen
/// und deren Regel nicht vor `from` endet. Abgesagte Termine werden ausgelassen.
pub fn list_candidates(conn: &Connection, from: &str, to: &str) -> CoreResult<Vec<EventRow>> {
    let sql = format!(
        "{SELECT_ROW}
         WHERE e.status != 'canceled' AND e.start_at < ?2
           AND ((e.recurrence_rule_id IS NULL AND (e.end_at > ?1 OR (e.end_at = e.start_at AND e.start_at >= ?1)))
             OR (e.recurrence_rule_id IS NOT NULL AND (r.ends_at IS NULL OR r.ends_at >= ?1)))
         ORDER BY e.start_at, e.end_at, e.id"
    );
    let rows = conn
        .prepare_cached(&sql)?
        .query_map(params![from, to], map_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Alle Termine mit Serienregel (für den Reminder-Scheduler und den ICS-Export).
pub fn list_all(conn: &Connection) -> CoreResult<Vec<EventRow>> {
    let sql = format!("{SELECT_ROW} ORDER BY e.start_at, e.id");
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([], map_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn list_overrides(conn: &Connection, series_id: &str) -> CoreResult<Vec<EventRow>> {
    let sql = format!("{SELECT_ROW} WHERE e.series_id = ?1 ORDER BY e.original_start_at");
    let rows = conn
        .prepare_cached(&sql)?
        .query_map([series_id], map_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn insert(tx: &Transaction<'_>, row: &EventRow) -> CoreResult<()> {
    tx.execute(
        "INSERT INTO events (id, title, description_md, location, category_id, color,
             recurrence_rule_id, start_at, end_at, is_all_day, timezone, status, reminder_minutes,
             series_id, original_start_at, ical_uid, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            row.id,
            row.title,
            row.description_md,
            row.location,
            row.category_id,
            row.color,
            row.recurrence_rule_id,
            row.start_at,
            row.end_at,
            row.is_all_day,
            row.timezone,
            status_str(row.status),
            row.reminder_minutes,
            row.series_id,
            row.original_start_at,
            row.ical_uid,
            row.created_at,
            row.updated_at,
        ],
    )
    .map_err(map_constraint)?;
    Ok(())
}

pub fn update(tx: &Transaction<'_>, row: &EventRow) -> CoreResult<()> {
    let changed = tx
        .execute(
            "UPDATE events SET title = ?2, description_md = ?3, location = ?4, category_id = ?5,
                 color = ?6, recurrence_rule_id = ?7, start_at = ?8, end_at = ?9, is_all_day = ?10,
                 timezone = ?11, status = ?12, reminder_minutes = ?13, series_id = ?14,
                 original_start_at = ?15, ical_uid = ?16, updated_at = ?17
             WHERE id = ?1",
            params![
                row.id,
                row.title,
                row.description_md,
                row.location,
                row.category_id,
                row.color,
                row.recurrence_rule_id,
                row.start_at,
                row.end_at,
                row.is_all_day,
                row.timezone,
                status_str(row.status),
                row.reminder_minutes,
                row.series_id,
                row.original_start_at,
                row.ical_uid,
                row.updated_at,
            ],
        )
        .map_err(map_constraint)?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Termin {}", row.id)));
    }
    Ok(())
}

pub fn delete(tx: &Transaction<'_>, id: &str) -> CoreResult<()> {
    tx.execute("DELETE FROM events WHERE id = ?1", [id])?;
    Ok(())
}

fn map_constraint(err: rusqlite::Error) -> CoreError {
    if let rusqlite::Error::SqliteFailure(code, msg) = &err {
        if code.code == rusqlite::ErrorCode::ConstraintViolation {
            let text = msg.clone().unwrap_or_default();
            if text.contains("FOREIGN KEY") {
                return CoreError::validation("category_id", "Verweis auf unbekannten Datensatz");
            }
            if text.contains("ical_uid") || text.contains("series_id") {
                return CoreError::Conflict("Termin existiert bereits".into());
            }
        }
    }
    CoreError::Database(err)
}

fn rule_columns(rule: &RRule) -> (String, Option<String>, Option<i32>) {
    let weekdays = (!rule.by_day.is_empty()).then(|| {
        let codes: Vec<String> = rule
            .by_day
            .iter()
            .map(|d| {
                let text = rule_weekday_code(d.weekday);
                format!(
                    "{}{text}",
                    d.ordinal.map(|n| n.to_string()).unwrap_or_default()
                )
            })
            .collect();
        serde_json::to_string(&codes).unwrap_or_else(|_| "[]".into())
    });
    let monthday = (rule.by_monthday.len() == 1).then(|| rule.by_monthday[0]);
    (rule.freq.as_column().to_string(), weekdays, monthday)
}

fn rule_weekday_code(w: chrono::Weekday) -> &'static str {
    match w {
        chrono::Weekday::Mon => "MO",
        chrono::Weekday::Tue => "TU",
        chrono::Weekday::Wed => "WE",
        chrono::Weekday::Thu => "TH",
        chrono::Weekday::Fri => "FR",
        chrono::Weekday::Sat => "SA",
        chrono::Weekday::Sun => "SU",
    }
}

/// Legt eine Regel an oder aktualisiert sie; liefert die Regel-ID.
pub fn upsert_rule(
    tx: &Transaction<'_>,
    rule_id: Option<&str>,
    rule: &RRule,
    timezone: &str,
    exceptions: &[String],
) -> CoreResult<String> {
    let (frequency, weekdays, monthday) = rule_columns(rule);
    let now = now_utc_iso();
    let exceptions_json = serde_json::to_string(exceptions)?;
    let ends_at = rule.until_iso();
    if let Some(id) = rule_id {
        tx.execute(
            "UPDATE recurrence_rules SET rrule_text = ?2, frequency = ?3, interval_value = ?4,
                 by_weekday = ?5, by_monthday = ?6, timezone = ?7, ends_at = ?8,
                 max_occurrences = ?9, exception_dates = ?10, updated_at = ?11
             WHERE id = ?1",
            params![
                id,
                rule.to_text(),
                frequency,
                rule.interval,
                weekdays,
                monthday,
                timezone,
                ends_at,
                rule.count,
                exceptions_json,
                now,
            ],
        )?;
        Ok(id.to_string())
    } else {
        let id = crate::db::new_id();
        tx.execute(
            "INSERT INTO recurrence_rules (id, rrule_text, frequency, interval_value, by_weekday,
                 by_monthday, timezone, ends_at, max_occurrences, exception_dates, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
            params![
                id,
                rule.to_text(),
                frequency,
                rule.interval,
                weekdays,
                monthday,
                timezone,
                ends_at,
                rule.count,
                exceptions_json,
                now,
            ],
        )?;
        Ok(id)
    }
}

pub fn set_exceptions(
    tx: &Transaction<'_>,
    rule_id: &str,
    exceptions: &[String],
) -> CoreResult<()> {
    tx.execute(
        "UPDATE recurrence_rules SET exception_dates = ?2, updated_at = ?3 WHERE id = ?1",
        params![rule_id, serde_json::to_string(exceptions)?, now_utc_iso()],
    )?;
    Ok(())
}

pub fn delete_rule(tx: &Transaction<'_>, rule_id: &str) -> CoreResult<()> {
    tx.execute("DELETE FROM recurrence_rules WHERE id = ?1", [rule_id])?;
    Ok(())
}

/// Tags je Termin-ID für mehrere Termine in einer Abfrage.
pub fn tags_for_events(
    conn: &Connection,
    ids: &[String],
) -> CoreResult<std::collections::HashMap<String, Vec<crate::core::models::TagRef>>> {
    let mut out: std::collections::HashMap<String, Vec<crate::core::models::TagRef>> =
        std::collections::HashMap::new();
    for chunk in ids.chunks(500) {
        let marks = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "SELECT it.item_id, t.id, t.name, t.color
             FROM item_tags it JOIN tags t ON t.id = it.tag_id
             WHERE it.item_type = 'event' AND it.item_id IN ({marks})
             ORDER BY t.name COLLATE NOCASE"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(chunk.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                crate::core::models::TagRef {
                    id: r.get(1)?,
                    name: r.get(2)?,
                    color: r.get(3)?,
                },
            ))
        })?;
        for row in rows {
            let (item, tag) = row?;
            out.entry(item).or_default().push(tag);
        }
    }
    Ok(out)
}
