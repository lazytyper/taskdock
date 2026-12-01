//! Erinnerungen für Tasks und Termine über die gemeinsame Tabelle `reminders`.
//!
//! Die API ist bewusst generisch: `set_relative`/`clear` und die Abfragen kennen nur
//! `(item_type, item_id)`. Titel und Bezugszeit liefert die Repo-Schicht per JOIN auf
//! `tasks` bzw. `events`. Der Aufgaben-Dienst ruft `set_relative` auf, sobald sich
//! Fälligkeit oder Vorlauf ändern; bei Serien-Erledigung erneut mit der Folgefälligkeit.
//! Termin-Serien führt `sync_event` selbst nach (immer genau eine offene Erinnerung
//! für die nächste Instanz).

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Local, SecondsFormat, Utc};
use rusqlite::Transaction;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::events_service::{iso, series_of};
use super::models::{EventStatus, ItemType};
use super::settings::Locale;
use super::AppCore;
use crate::db::events_repo::{self, EventRow};
use crate::db::reminders_repo::{self, RawStatus, ReminderRow};
use crate::error::{CoreError, CoreResult};

const DEFAULT_SNOOZE_MINUTES: u32 = 10;
const MAX_SNOOZE_MINUTES: u32 = 60 * 24 * 7;
const KEEP_FINISHED_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ReminderStatus {
    Pending,
    Snoozed,
    Fired,
    Dismissed,
}

impl From<RawStatus> for ReminderStatus {
    fn from(value: RawStatus) -> Self {
        match value {
            RawStatus::Pending => Self::Pending,
            RawStatus::Snoozed => Self::Snoozed,
            RawStatus::Fired => Self::Fired,
            RawStatus::Dismissed => Self::Dismissed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ReminderDto {
    pub id: String,
    pub item_type: ItemType,
    pub item_id: String,
    pub title: String,
    pub trigger_at: String,
    /// Beginn des Termins bzw. Fälligkeit der Aufgabe, auf die sich die Erinnerung bezieht.
    pub item_at: Option<String>,
    pub offset_minutes: Option<i32>,
    pub status: ReminderStatus,
}

impl From<ReminderRow> for ReminderDto {
    fn from(row: ReminderRow) -> Self {
        let item_at = match (row.offset_minutes, parse(&row.trigger_at)) {
            (Some(offset), Some(trigger)) => {
                Some(iso(trigger - Duration::minutes(i64::from(offset))))
            }
            _ => row.item_at,
        };
        Self {
            id: row.id,
            item_type: row.item_type,
            item_id: row.item_id,
            title: row.title,
            trigger_at: row.trigger_at,
            item_at,
            offset_minutes: row.offset_minutes,
            status: row.status.into(),
        }
    }
}

fn parse(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

/// Weckt den Reminder-Scheduler, wenn sich Erinnerungen geändert haben.
#[derive(Debug, Default)]
pub struct ReminderWaker {
    flag: Mutex<bool>,
    cond: Condvar,
}

impl ReminderWaker {
    pub fn notify(&self) {
        if let Ok(mut flag) = self.flag.lock() {
            *flag = true;
            self.cond.notify_all();
        }
    }

    /// Wartet höchstens `timeout`; `true`, wenn vorzeitig geweckt wurde.
    pub fn wait(&self, timeout: StdDuration) -> bool {
        let Ok(mut flag) = self.flag.lock() else {
            std::thread::sleep(timeout);
            return false;
        };
        if !*flag {
            match self.cond.wait_timeout(flag, timeout) {
                Ok((guard, _)) => flag = guard,
                Err(_) => return false,
            }
        }
        std::mem::take(&mut *flag)
    }
}

/// Zustand des Reminder-Subsystems in `AppCore`.
#[derive(Debug)]
pub struct ReminderState {
    pub waker: Arc<ReminderWaker>,
    /// Alles, was davor fällig war, gilt als „verpasst“ und wird nicht einzeln gemeldet.
    pub started_at: DateTime<Utc>,
}

impl ReminderState {
    pub fn new() -> Self {
        Self {
            waker: Arc::new(ReminderWaker::default()),
            started_at: Utc::now(),
        }
    }
}

impl Default for ReminderState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Schreib-Hilfen (für Task- und Termin-Dienst)
// ---------------------------------------------------------------------------

/// Ersetzt offene Erinnerungen des Elements durch eine neue relativ zu `base_at`.
/// `minutes_before = 0` löst zum Bezugszeitpunkt aus. Liegt der Auslösezeitpunkt in der
/// Vergangenheit, wird keine Erinnerung angelegt.
pub fn set_relative(
    tx: &Transaction<'_>,
    item_type: ItemType,
    item_id: &str,
    base_at: DateTime<Utc>,
    minutes_before: u32,
    now: DateTime<Utc>,
) -> CoreResult<()> {
    reminders_repo::delete_open(tx, item_type, item_id)?;
    let trigger = base_at - Duration::minutes(i64::from(minutes_before));
    if trigger < now {
        return Ok(());
    }
    let offset = -i32::try_from(minutes_before).unwrap_or(i32::MAX);
    reminders_repo::insert(tx, item_type, item_id, &iso(trigger), Some(offset))?;
    Ok(())
}

/// Entfernt offene Erinnerungen eines Elements (z. B. nach Erledigung).
pub fn clear(tx: &Transaction<'_>, item_type: ItemType, item_id: &str) -> CoreResult<()> {
    reminders_repo::delete_open(tx, item_type, item_id)
}

/// Leitet die offene Erinnerung eines Termins aus `reminder_minutes` ab. Bei Serien
/// zeigt sie auf die nächste noch nicht ausgenommene Instanz.
pub fn sync_event(tx: &Transaction<'_>, row: &EventRow, now: DateTime<Utc>) -> CoreResult<()> {
    reminders_repo::delete_open(tx, ItemType::Event, &row.id)?;
    let Some(minutes) = row.reminder_minutes else {
        return Ok(());
    };
    if row.status == EventStatus::Canceled {
        return Ok(());
    }
    let lead = Duration::minutes(i64::from(minutes));
    let start = match series_of(row)? {
        Some(series) => series.next_start_at_or_after(now + lead).map(|o| o.start),
        None => DateTime::parse_from_rfc3339(&row.start_at)
            .ok()
            .map(|d| d.with_timezone(&Utc)),
    };
    let Some(start) = start else {
        return Ok(());
    };
    set_relative(tx, ItemType::Event, &row.id, start, minutes, now)
}

/// Nach Auslösen/Quittieren: wiederkehrende Termine bekommen die Folge-Erinnerung.
/// Aufgaben-Serien pflegt der Aufgaben-Dienst beim Erledigen (`set_relative`).
fn advance_item(
    tx: &Transaction<'_>,
    item_type: ItemType,
    item_id: &str,
    now: DateTime<Utc>,
) -> CoreResult<()> {
    if item_type != ItemType::Event {
        return Ok(());
    }
    if let Some(row) = events_repo::find(tx, item_id)? {
        if row.recurrence_rule_id.is_some() {
            sync_event(tx, &row, now)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Abfragen & Aktionen
// ---------------------------------------------------------------------------

impl AppCore {
    pub fn reminder_waker(&self) -> Arc<ReminderWaker> {
        Arc::clone(&self.reminders.waker)
    }

    /// Erinnerungen, die vor dem App-Start fällig wurden und noch offen sind.
    pub fn list_missed_reminders(&self) -> CoreResult<Vec<ReminderDto>> {
        let cutoff = iso(self.reminders.started_at);
        let rows = self
            .db
            .read(|c| reminders_repo::list_open_until(c, &cutoff))?;
        Ok(rows
            .into_iter()
            .filter(|r| r.trigger_at < cutoff)
            .map(Into::into)
            .collect())
    }

    /// Kommende offene Erinnerungen (nach „jetzt“).
    pub fn list_pending_reminders(&self, limit: u32) -> CoreResult<Vec<ReminderDto>> {
        let now = iso(Utc::now());
        let rows = self
            .db
            .read(|c| reminders_repo::list_open_after(c, &now, limit.clamp(1, 200)))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Löst alle seit dem App-Start fälligen Erinnerungen aus (markiert sie als `fired`,
    /// führt Serien nach) und gibt sie für Benachrichtigungen zurück.
    pub fn fire_due_reminders(&self) -> CoreResult<Vec<ReminderDto>> {
        self.fire_due_reminders_at(Utc::now())
    }

    pub fn fire_due_reminders_at(&self, now: DateTime<Utc>) -> CoreResult<Vec<ReminderDto>> {
        let from = iso(self.reminders.started_at);
        let to = iso(now);
        self.db.write(|tx| {
            let rows = reminders_repo::list_open_between(tx, &from, &to)?;
            for row in &rows {
                reminders_repo::set_status(tx, &row.id, RawStatus::Fired, None)?;
                advance_item(tx, row.item_type, &row.item_id, now)?;
            }
            Ok(rows.into_iter().map(Into::into).collect())
        })
    }

    /// Nächster Auslösezeitpunkt (ab App-Start) für die Schlafzeit des Schedulers.
    pub fn next_reminder_trigger(&self) -> CoreResult<Option<DateTime<Utc>>> {
        let from = iso(self.reminders.started_at);
        let next = self.db.read(|c| reminders_repo::next_trigger(c, &from))?;
        Ok(next.as_deref().and_then(parse))
    }

    pub fn snooze_reminder(&self, id: &str, minutes: Option<u32>) -> CoreResult<ReminderDto> {
        let minutes = minutes.unwrap_or(DEFAULT_SNOOZE_MINUTES);
        if minutes == 0 || minutes > MAX_SNOOZE_MINUTES {
            return Err(CoreError::validation("minutes", "Ungültige Dauer"));
        }
        let until = iso(Utc::now() + Duration::minutes(i64::from(minutes)));
        let row = self.db.write(|tx| {
            let existing = reminders_repo::get(tx, id)?;
            if existing.status == RawStatus::Dismissed {
                return Err(CoreError::Conflict(
                    "Erinnerung wurde bereits quittiert".into(),
                ));
            }
            reminders_repo::set_status(tx, id, RawStatus::Snoozed, Some(&until))?;
            reminders_repo::get(tx, id)
        })?;
        self.reminders.waker.notify();
        Ok(row.into())
    }

    pub fn dismiss_reminder(&self, id: &str) -> CoreResult<()> {
        self.db.write(|tx| {
            let row = reminders_repo::get(tx, id)?;
            reminders_repo::set_status(tx, id, RawStatus::Dismissed, None)?;
            advance_item(tx, row.item_type, &row.item_id, Utc::now())
        })?;
        self.reminders.waker.notify();
        Ok(())
    }

    /// Entfernt alte ausgelöste/quittierte Erinnerungen (läuft beim Start).
    pub fn prune_finished_reminders(&self) -> CoreResult<usize> {
        let before = (Utc::now() - Duration::days(KEEP_FINISHED_DAYS))
            .to_rfc3339_opts(SecondsFormat::Millis, true);
        self.db
            .write(|tx| reminders_repo::prune_finished(tx, &before))
    }
}

// ---------------------------------------------------------------------------
// Benachrichtigungstexte
// ---------------------------------------------------------------------------

fn when_text(locale: Locale, at: DateTime<Local>, today: chrono::NaiveDate) -> String {
    let time = at.format("%H:%M");
    match (locale, at.date_naive() == today) {
        (Locale::De, true) => format!("um {time}"),
        (Locale::De, false) => format!("am {} um {time}", at.format("%d.%m.")),
        (Locale::En, true) => format!("at {time}"),
        (Locale::En, false) => format!("on {} at {time}", at.format("%d/%m")),
    }
}

/// Titel und Text der Betriebssystem-Benachrichtigung (Ortszeit des Rechners).
pub fn notification_text(locale: Locale, reminder: &ReminderDto) -> (String, String) {
    let body = reminder
        .item_at
        .as_deref()
        .and_then(parse)
        .map(|at| {
            let local = at.with_timezone(&Local);
            let when = when_text(locale, local, Local::now().date_naive());
            match (locale, reminder.item_type) {
                (Locale::De, ItemType::Task) => format!("Fällig {when}"),
                (Locale::De, _) => format!("Beginnt {when}"),
                (Locale::En, ItemType::Task) => format!("Due {when}"),
                (Locale::En, _) => format!("Starts {when}"),
            }
        })
        .unwrap_or_default();
    (reminder.title.clone(), body)
}

pub fn missed_summary_text(locale: Locale, missed: &[ReminderDto]) -> (String, String) {
    let count = missed.len();
    let title = match (locale, count) {
        (Locale::De, 1) => "1 verpasste Erinnerung".to_string(),
        (Locale::De, n) => format!("{n} verpasste Erinnerungen"),
        (Locale::En, 1) => "1 missed reminder".to_string(),
        (Locale::En, n) => format!("{n} missed reminders"),
    };
    let mut titles: Vec<&str> = missed.iter().take(3).map(|r| r.title.as_str()).collect();
    if count > titles.len() {
        titles.push("…");
    }
    (title, titles.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dto(title: &str, item_at: Option<&str>, item_type: ItemType) -> ReminderDto {
        ReminderDto {
            id: "x".into(),
            item_type,
            item_id: "y".into(),
            title: title.into(),
            trigger_at: "2026-01-01T00:00:00.000Z".into(),
            item_at: item_at.map(str::to_string),
            offset_minutes: None,
            status: ReminderStatus::Pending,
        }
    }

    #[test]
    fn waker_returns_early_when_notified() {
        let waker = ReminderWaker::default();
        assert!(!waker.wait(StdDuration::from_millis(5)));
        waker.notify();
        assert!(waker.wait(StdDuration::from_secs(5)));
        assert!(
            !waker.wait(StdDuration::from_millis(5)),
            "Flag wird verbraucht"
        );
    }

    #[test]
    fn texts_are_localised() {
        let r = dto(
            "Zahnarzt",
            Some("2030-05-18T07:30:00.000Z"),
            ItemType::Event,
        );
        let (title, body) = notification_text(Locale::De, &r);
        assert_eq!(title, "Zahnarzt");
        assert!(body.starts_with("Beginnt am 18.05. um "), "{body}");
        let task = dto("Steuer", Some("2030-05-18T07:30:00.000Z"), ItemType::Task);
        assert!(notification_text(Locale::En, &task)
            .1
            .starts_with("Due on 18/05 at "));
        let (t, b) = missed_summary_text(Locale::De, &[r.clone(), task.clone()]);
        assert_eq!(t, "2 verpasste Erinnerungen");
        assert_eq!(b, "Zahnarzt · Steuer");
        assert_eq!(missed_summary_text(Locale::En, &[r]).0, "1 missed reminder");
    }
}
