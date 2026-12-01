//! Minimale Anlage von Terminen und Notizen aus der Schnelleingabe.
//!
//! Die vollständige Verwaltung beider Typen liegt in `events_repo` bzw. `notes_repo`;
//! hier wird nur der kleinste gemeinsame Nenner für „Eingabezeile → neues Element“
//! geschrieben (Titel, Kategorie, Tags, Zeitraum, Wiederholung, Erinnerung).

use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, Connection};

use crate::core::models::ItemType;
use crate::core::task_models::RecurrenceInput;
use crate::db::tasks_repo as repo;
use crate::db::{labels, new_id, now_utc_iso};
use crate::error::CoreResult;

pub struct NewEvent<'a> {
    pub title: &'a str,
    pub category_name: Option<&'a str>,
    pub tags: &'a [String],
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub is_all_day: bool,
    pub timezone: &'a str,
    pub recurrence: Option<&'a RecurrenceInput>,
    pub reminder_minutes_before: Option<u32>,
}

fn format(instant: DateTime<Utc>) -> String {
    instant.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

fn category_id(conn: &Connection, name: Option<&str>) -> CoreResult<Option<String>> {
    match name.map(str::trim) {
        Some(n) if !n.is_empty() => Ok(Some(labels::ensure_category(conn, n)?.id)),
        _ => Ok(None),
    }
}

pub fn insert_event(conn: &Connection, event: &NewEvent<'_>) -> CoreResult<String> {
    let id = new_id();
    let now = now_utc_iso();
    let rule_id = match event.recurrence {
        Some(r) => {
            r.spec.validate()?;
            let rule = repo::rule_row_from_input(new_id(), r, event.timezone, 0, now.clone());
            repo::upsert_rule(conn, &rule)?;
            Some(rule.id)
        }
        None => None,
    };
    conn.execute(
        "INSERT INTO events (id, title, category_id, recurrence_rule_id, start_at, end_at,
            is_all_day, timezone, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            id,
            event.title,
            category_id(conn, event.category_name)?,
            rule_id,
            format(event.start_at),
            format(event.end_at),
            event.is_all_day,
            event.timezone,
            now
        ],
    )?;
    labels::set_item_tags(conn, ItemType::Event, &id, event.tags)?;
    if let Some(minutes) = event.reminder_minutes_before {
        let trigger = event.start_at - Duration::minutes(i64::from(minutes));
        conn.execute(
            "INSERT INTO reminders (id, item_type, item_id, trigger_at, offset_minutes, status,
                created_at, updated_at)
             VALUES (?1, 'event', ?2, ?3, ?4, 'pending', ?5, ?5)",
            params![new_id(), id, format(trigger), -i64::from(minutes), now],
        )?;
    }
    Ok(id)
}

pub fn insert_note(
    conn: &Connection,
    title: &str,
    category_name: Option<&str>,
    tags: &[String],
) -> CoreResult<String> {
    let id = new_id();
    let now = now_utc_iso();
    conn.execute(
        "INSERT INTO notes (id, title, category_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        params![id, title, category_id(conn, category_name)?, now],
    )?;
    labels::set_item_tags(conn, ItemType::Note, &id, tags)?;
    Ok(id)
}
