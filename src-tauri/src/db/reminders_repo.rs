//! Zugriff auf die gemeinsame `reminders`-Tabelle (Tasks und Termine).

use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};

use crate::core::models::ItemType;
use crate::db::{new_id, now_utc_iso};
use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawStatus {
    Pending,
    Snoozed,
    Fired,
    Dismissed,
}

impl RawStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Snoozed => "snoozed",
            Self::Fired => "fired",
            Self::Dismissed => "dismissed",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "snoozed" => Self::Snoozed,
            "fired" => Self::Fired,
            "dismissed" => Self::Dismissed,
            _ => Self::Pending,
        }
    }
}

/// Erinnerung inklusive Titel und Bezugszeitpunkt des Elements (per JOIN ermittelt).
#[derive(Debug, Clone)]
pub struct ReminderRow {
    pub id: String,
    pub item_type: ItemType,
    pub item_id: String,
    pub title: String,
    pub trigger_at: String,
    pub offset_minutes: Option<i32>,
    pub status: RawStatus,
    /// Beginn des Termins bzw. Fälligkeit der Aufgabe.
    pub item_at: Option<String>,
}

const SELECT: &str =
    "SELECT r.id, r.item_type, r.item_id, r.trigger_at, r.offset_minutes, r.status,
        COALESCE(t.title, e.title, '') AS title, COALESCE(t.due_at, e.start_at) AS item_at
     FROM reminders r
     LEFT JOIN tasks  t ON r.item_type = 'task'  AND t.id = r.item_id
     LEFT JOIN events e ON r.item_type = 'event' AND e.id = r.item_id";

fn map_row(row: &Row<'_>) -> rusqlite::Result<ReminderRow> {
    let item_type: String = row.get("item_type")?;
    let status: String = row.get("status")?;
    Ok(ReminderRow {
        id: row.get("id")?,
        item_type: ItemType::parse(&item_type).unwrap_or(ItemType::Task),
        item_id: row.get("item_id")?,
        title: row.get("title")?,
        trigger_at: row.get("trigger_at")?,
        offset_minutes: row.get("offset_minutes")?,
        status: RawStatus::parse(&status),
        item_at: row.get("item_at")?,
    })
}

pub fn get(conn: &Connection, id: &str) -> CoreResult<ReminderRow> {
    let sql = format!("{SELECT} WHERE r.id = ?1");
    conn.prepare_cached(&sql)?
        .query_row([id], map_row)
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Erinnerung {id}")))
}

/// Offene (pending/snoozed) Erinnerungen mit `trigger_at` in `[from, to]`.
pub fn list_open_between(conn: &Connection, from: &str, to: &str) -> CoreResult<Vec<ReminderRow>> {
    let sql = format!(
        "{SELECT} WHERE r.status IN ('pending', 'snoozed') AND r.trigger_at >= ?1 AND r.trigger_at <= ?2
         ORDER BY r.trigger_at, r.id"
    );
    Ok(conn
        .prepare_cached(&sql)?
        .query_map(params![from, to], map_row)?
        .collect::<Result<_, _>>()?)
}

/// Offene Erinnerungen mit `trigger_at <= to` (für „verpasst“).
pub fn list_open_until(conn: &Connection, to: &str) -> CoreResult<Vec<ReminderRow>> {
    list_open_between(conn, "", to)
}

pub fn list_open_after(conn: &Connection, after: &str, limit: u32) -> CoreResult<Vec<ReminderRow>> {
    let sql = format!(
        "{SELECT} WHERE r.status IN ('pending', 'snoozed') AND r.trigger_at > ?1
         ORDER BY r.trigger_at, r.id LIMIT ?2"
    );
    Ok(conn
        .prepare_cached(&sql)?
        .query_map(params![after, limit], map_row)?
        .collect::<Result<_, _>>()?)
}

/// Frühester offener Auslösezeitpunkt `>= not_before` (nutzt `idx_reminders_due_poll`).
pub fn next_trigger(conn: &Connection, not_before: &str) -> CoreResult<Option<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT MIN(trigger_at) FROM reminders
             WHERE status IN ('pending', 'snoozed') AND trigger_at >= ?1",
        )?
        .query_row([not_before], |r| r.get(0))?)
}

pub fn insert(
    tx: &Transaction<'_>,
    item_type: ItemType,
    item_id: &str,
    trigger_at: &str,
    offset_minutes: Option<i32>,
) -> CoreResult<String> {
    let id = new_id();
    let now = now_utc_iso();
    tx.execute(
        "INSERT INTO reminders (id, item_type, item_id, trigger_at, offset_minutes, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'pending', ?6, ?6)",
        params![id, item_type.as_str(), item_id, trigger_at, offset_minutes, now],
    )?;
    Ok(id)
}

/// Entfernt noch nicht ausgelöste (pending/snoozed) Erinnerungen eines Elements.
pub fn delete_open(tx: &Transaction<'_>, item_type: ItemType, item_id: &str) -> CoreResult<()> {
    tx.execute(
        "DELETE FROM reminders WHERE item_type = ?1 AND item_id = ?2 AND status IN ('pending', 'snoozed')",
        params![item_type.as_str(), item_id],
    )?;
    Ok(())
}

pub fn set_status(
    tx: &Transaction<'_>,
    id: &str,
    status: RawStatus,
    trigger_at: Option<&str>,
) -> CoreResult<()> {
    let now = now_utc_iso();
    let fired_at = (status == RawStatus::Fired).then(|| now.clone());
    let snoozed_until = (status == RawStatus::Snoozed)
        .then(|| trigger_at.map(str::to_string))
        .flatten();
    let changed = tx.execute(
        "UPDATE reminders SET status = ?2, trigger_at = COALESCE(?3, trigger_at),
             snoozed_until = ?4, fired_at = COALESCE(?5, fired_at), updated_at = ?6
         WHERE id = ?1",
        params![
            id,
            status.as_str(),
            trigger_at,
            snoozed_until,
            fired_at,
            now
        ],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Erinnerung {id}")));
    }
    Ok(())
}

/// Räumt ausgelöste/quittierte Erinnerungen auf, die älter als `before` sind.
pub fn prune_finished(tx: &Transaction<'_>, before: &str) -> CoreResult<usize> {
    Ok(tx.execute(
        "DELETE FROM reminders WHERE status IN ('fired', 'dismissed') AND updated_at < ?1",
        [before],
    )?)
}
