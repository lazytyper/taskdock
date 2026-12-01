//! Termine: CRUD, Serien (Expansion, Ausnahmen, Einzelinstanzen) und Erinnerungen.
//!
//! Modell: Ein Serien-Termin („Master“) besitzt genau eine Zeile in `recurrence_rules`.
//! Wird eine einzelne Instanz bearbeitet, entsteht ein eigener Termin mit `series_id`
//! und `original_start_at`; der ersetzte Slot steht zusätzlich in `exception_dates`
//! des Masters, damit die Expansion ihn überspringt. Gelöschte Einzelinstanzen sind
//! ebenfalls nur ein Eintrag in `exception_dates`.

use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveTime, SecondsFormat, Utc};
use rusqlite::Transaction;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::models::{EventStatus, EventSummary, ItemType, TagRef};
use super::recurrence_engine::{self as engine, RRule, Series};
use super::{reminders_service, AppCore};
use crate::db::events_repo::{self, EventRow};
use crate::db::taxonomy_repo;
use crate::db::{new_id, now_utc_iso};
use crate::error::{CoreError, CoreResult};

const MAX_TITLE_CHARS: usize = 500;
const MAX_REMINDER_MINUTES: u32 = 60 * 24 * 28;
const MAX_INSTANCES_PER_SERIES: usize = 2000;
const MAX_TAGS: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct UpsertEventInput {
    pub title: String,
    #[serde(default)]
    pub description_md: String,
    #[serde(default)]
    pub location: String,
    pub category_id: Option<String>,
    /// `#RRGGBB`; ohne Angabe gilt die Kategoriefarbe bzw. die Akzentfarbe.
    pub color: Option<String>,
    /// ISO-8601 UTC (`…Z`). Ganztägig: lokaler Mitternachts-Beginn und exklusives Ende.
    pub start_at: String,
    pub end_at: String,
    #[serde(default)]
    pub is_all_day: bool,
    /// IANA-Zeitzone, in der Wiederholungen als Wandzeit gerechnet werden.
    pub timezone: String,
    pub status: Option<EventStatus>,
    /// Minuten vor Beginn; `0` = zum Beginn, `None` = keine Erinnerung.
    pub reminder_minutes: Option<u32>,
    /// RFC-5545-Regel ohne `RRULE:`-Präfix. Bei Updates: `None` = unverändert,
    /// leerer Text = Wiederholung entfernen.
    pub recurrence_rrule: Option<String>,
    /// Tag-Namen. `None` = unverändert (beim Anlegen: keine; bei einer neuen Einzelinstanz:
    /// Tags der Serie übernehmen), `Some` setzt die Tags exakt.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum EventScope {
    /// Nur diese Instanz (bei Einzelterminen identisch mit `All`).
    This,
    /// Die gesamte Serie.
    All,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct EventDetail {
    pub id: String,
    pub title: String,
    pub description_md: String,
    pub location: String,
    pub category_id: Option<String>,
    pub color: Option<String>,
    pub start_at: String,
    pub end_at: String,
    pub is_all_day: bool,
    pub timezone: String,
    pub status: EventStatus,
    pub reminder_minutes: Option<u32>,
    pub recurrence_rrule: Option<String>,
    pub exception_dates: Vec<String>,
    pub series_id: Option<String>,
    pub original_start_at: Option<String>,
    pub tags: Vec<TagRef>,
    pub created_at: String,
    pub updated_at: String,
}

impl EventDetail {
    fn from_row(row: EventRow, tags: Vec<TagRef>) -> Self {
        Self {
            tags,
            ..Self::from(row)
        }
    }
}

impl From<EventRow> for EventDetail {
    fn from(row: EventRow) -> Self {
        Self {
            tags: Vec::new(),
            id: row.id,
            title: row.title,
            description_md: row.description_md,
            location: row.location,
            category_id: row.category_id,
            color: row.color,
            start_at: row.start_at,
            end_at: row.end_at,
            is_all_day: row.is_all_day,
            timezone: row.timezone,
            status: row.status,
            reminder_minutes: row.reminder_minutes,
            recurrence_rrule: row.rrule_text,
            exception_dates: row.exception_dates,
            series_id: row.series_id,
            original_start_at: row.original_start_at,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Geprüfte, normalisierte Eingabe.
#[derive(Debug, Clone)]
pub struct ValidInput {
    pub title: String,
    pub description_md: String,
    pub location: String,
    pub category_id: Option<String>,
    pub color: Option<String>,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub is_all_day: bool,
    pub timezone: String,
    pub tz: chrono_tz::Tz,
    pub status: EventStatus,
    pub reminder_minutes: Option<u32>,
    /// `None` = unverändert, `Some(None)` = entfernen, `Some(Some(r))` = setzen.
    pub rule: Option<Option<RRule>>,
    pub tags: Option<Vec<String>>,
}

/// IANA-Name der Systemzeitzone; `UTC`, falls sie nicht ermittelt werden kann.
pub fn system_timezone() -> String {
    iana_time_zone::get_timezone()
        .ok()
        .filter(|name| name.parse::<chrono_tz::Tz>().is_ok())
        .unwrap_or_else(|| "UTC".to_string())
}

pub fn iso(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn parse_iso(field: &str, value: &str) -> CoreResult<DateTime<Utc>> {
    super::validate_timestamp(field, value)?;
    DateTime::parse_from_rfc3339(value)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| CoreError::validation(field, e.to_string()))
}

fn valid_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn validate_input(input: &UpsertEventInput) -> CoreResult<ValidInput> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(CoreError::validation("title", "Titel darf nicht leer sein"));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::validation("title", "Titel ist zu lang"));
    }
    let start = parse_iso("start_at", &input.start_at)?;
    let end = parse_iso("end_at", &input.end_at)?;
    if end < start {
        return Err(CoreError::validation("end_at", "Ende liegt vor dem Beginn"));
    }
    let tz = engine::parse_tz(&input.timezone)?;
    if let Some(color) = &input.color {
        if !valid_color(color) {
            return Err(CoreError::validation("color", "Erwartet #RRGGBB"));
        }
    }
    if input
        .reminder_minutes
        .is_some_and(|m| m > MAX_REMINDER_MINUTES)
    {
        return Err(CoreError::validation(
            "reminder_minutes",
            "Vorlauf ist zu groß (maximal 4 Wochen)",
        ));
    }
    let tags = match &input.tags {
        None => None,
        Some(names) => {
            if names.len() > MAX_TAGS {
                return Err(CoreError::validation(
                    "tags",
                    format!("Höchstens {MAX_TAGS} Tags"),
                ));
            }
            for name in names {
                taxonomy_repo::normalize_tag_name(name)?;
            }
            Some(names.clone())
        }
    };
    let rule = match input.recurrence_rrule.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(text) => Some(Some(RRule::parse(text)?)),
    };
    Ok(ValidInput {
        title,
        description_md: input.description_md.clone(),
        location: input.location.trim().to_string(),
        category_id: input.category_id.clone().filter(|c| !c.is_empty()),
        color: input.color.clone().map(|c| c.to_ascii_uppercase()),
        start,
        end,
        is_all_day: input.is_all_day,
        timezone: input.timezone.clone(),
        tz,
        status: input.status.unwrap_or(EventStatus::Confirmed),
        reminder_minutes: input.reminder_minutes,
        rule,
        tags,
    })
}

/// Serien-Beschreibung eines Masters; `None` für Termine ohne Regel.
pub fn series_of(row: &EventRow) -> CoreResult<Option<Series>> {
    let Some(text) = &row.rrule_text else {
        return Ok(None);
    };
    let exceptions = row
        .exception_dates
        .iter()
        .filter_map(|e| DateTime::parse_from_rfc3339(e).ok())
        .map(|d| d.with_timezone(&Utc))
        .collect();
    Ok(Some(Series {
        rule: RRule::parse(text)?,
        tz: engine::parse_tz(&row.timezone)?,
        start: parse_iso("start_at", &row.start_at)?,
        end: parse_iso("end_at", &row.end_at)?,
        all_day: row.is_all_day,
        exceptions,
    }))
}

fn blank_row(id: String, v: &ValidInput) -> EventRow {
    let now = now_utc_iso();
    EventRow {
        id,
        title: v.title.clone(),
        description_md: v.description_md.clone(),
        location: v.location.clone(),
        category_id: v.category_id.clone(),
        color: v.color.clone(),
        recurrence_rule_id: None,
        start_at: iso(v.start),
        end_at: iso(v.end),
        is_all_day: v.is_all_day,
        timezone: v.timezone.clone(),
        status: v.status,
        reminder_minutes: v.reminder_minutes,
        series_id: None,
        original_start_at: None,
        ical_uid: None,
        created_at: now.clone(),
        updated_at: now,
        rrule_text: None,
        exception_dates: Vec::new(),
    }
}

fn copy_fields(row: &mut EventRow, v: &ValidInput) {
    row.title.clone_from(&v.title);
    row.description_md.clone_from(&v.description_md);
    row.location.clone_from(&v.location);
    row.category_id.clone_from(&v.category_id);
    row.color.clone_from(&v.color);
    row.status = v.status;
    row.reminder_minutes = v.reminder_minutes;
    row.is_all_day = v.is_all_day;
    row.timezone.clone_from(&v.timezone);
    row.start_at = iso(v.start);
    row.end_at = iso(v.end);
    row.updated_at = now_utc_iso();
}

/// Legt einen Termin (optional als Serie) an; wird auch vom ICS-Import genutzt.
pub fn create_in_tx(
    tx: &Transaction<'_>,
    v: &ValidInput,
    ical_uid: Option<String>,
    exceptions: &[String],
) -> CoreResult<EventRow> {
    let mut row = blank_row(new_id(), v);
    row.ical_uid = ical_uid;
    if let Some(Some(rule)) = &v.rule {
        let rule_id = events_repo::upsert_rule(tx, None, rule, &v.timezone, exceptions)?;
        row.recurrence_rule_id = Some(rule_id);
        row.rrule_text = Some(rule.to_text());
        row.exception_dates = exceptions.to_vec();
    }
    events_repo::insert(tx, &row)?;
    reminders_service::sync_event(tx, &row, Utc::now())?;
    Ok(row)
}

/// Erzeugt eine abgespaltene Einzelinstanz für den Slot `original_start` des Masters.
pub fn create_override_in_tx(
    tx: &Transaction<'_>,
    master: &EventRow,
    v: &ValidInput,
    original_start: DateTime<Utc>,
) -> CoreResult<EventRow> {
    let Some(rule_id) = &master.recurrence_rule_id else {
        return Err(CoreError::validation("id", "Termin ist keine Serie"));
    };
    let slot = iso(original_start);
    let mut row = blank_row(new_id(), v);
    row.series_id = Some(master.id.clone());
    row.original_start_at = Some(slot.clone());
    events_repo::insert(tx, &row)?;
    if v.tags.is_none() {
        let inherited: Vec<String> = taxonomy_repo::tags_for_item(tx, ItemType::Event, &master.id)?
            .into_iter()
            .map(|t| t.name)
            .collect();
        taxonomy_repo::set_item_tags(tx, ItemType::Event, &row.id, &inherited)?;
    }
    let mut exceptions = master.exception_dates.clone();
    if !exceptions.contains(&slot) {
        exceptions.push(slot);
        exceptions.sort();
        events_repo::set_exceptions(tx, rule_id, &exceptions)?;
    }
    let mut master = master.clone();
    master.exception_dates = exceptions;
    reminders_service::sync_event(tx, &row, Utc::now())?;
    reminders_service::sync_event(tx, &master, Utc::now())?;
    Ok(row)
}

fn ensure_category(conn: &rusqlite::Connection, category_id: Option<&str>) -> CoreResult<()> {
    if let Some(id) = category_id {
        if !taxonomy_repo::category_exists(conn, id)? {
            return Err(CoreError::validation(
                "category_id",
                "Kategorie existiert nicht",
            ));
        }
    }
    Ok(())
}

fn apply_tags(conn: &rusqlite::Connection, id: &str, tags: Option<&[String]>) -> CoreResult<()> {
    if let Some(names) = tags {
        taxonomy_repo::set_item_tags(conn, ItemType::Event, id, names)?;
    }
    Ok(())
}

fn ensure_occurrence(master: &EventRow, occurrence: DateTime<Utc>) -> CoreResult<()> {
    let Some(series) = series_of(master)? else {
        return Err(CoreError::validation("id", "Termin ist keine Serie"));
    };
    let probe = Series {
        exceptions: Vec::new(),
        ..series
    };
    let hit = probe.starts_in(occurrence, occurrence + Duration::seconds(1), 1);
    if hit.first().is_some_and(|o| o.start == occurrence) {
        Ok(())
    } else {
        Err(CoreError::validation(
            "occurrence_start_at",
            "Keine Instanz der Serie zu diesem Zeitpunkt",
        ))
    }
}

fn require_occurrence(value: Option<&str>) -> CoreResult<DateTime<Utc>> {
    let value = value.ok_or_else(|| {
        CoreError::validation("occurrence_start_at", "Für Serien-Instanzen erforderlich")
    })?;
    parse_iso("occurrence_start_at", value)
}

impl AppCore {
    pub fn list_events_in_range(
        &self,
        range_start: &str,
        range_end: &str,
    ) -> CoreResult<Vec<EventSummary>> {
        let from = parse_iso("range_start", range_start)?;
        let to = parse_iso("range_end", range_end)?;
        if to < from {
            return Err(CoreError::validation(
                "range_end",
                "Ende liegt vor dem Beginn",
            ));
        }
        let rows = self
            .db
            .read(|c| events_repo::list_candidates(c, &iso(from), &iso(to)))?;
        let mut masters: HashMap<String, Option<String>> = HashMap::new();
        for row in &rows {
            if row.recurrence_rule_id.is_some() {
                masters.insert(row.id.clone(), row.rrule_text.clone());
            }
        }
        let missing: Vec<String> = rows
            .iter()
            .filter_map(|r| r.series_id.clone())
            .filter(|id| !masters.contains_key(id))
            .collect();
        for id in missing {
            let rule = self
                .db
                .read(|c| events_repo::find(c, &id))?
                .and_then(|m| m.rrule_text);
            masters.insert(id, rule);
        }

        let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
        let tags = self.db.read(|c| events_repo::tags_for_events(c, &ids))?;
        let mut out = Vec::new();
        for row in &rows {
            if let Some(series) = series_of(row)? {
                for occ in series.overlapping(from, to, MAX_INSTANCES_PER_SERIES) {
                    out.push(summary(
                        row,
                        iso(occ.start),
                        iso(occ.end),
                        Some(iso(occ.start)),
                        &masters,
                        &tags,
                    ));
                }
            } else {
                out.push(summary(
                    row,
                    row.start_at.clone(),
                    row.end_at.clone(),
                    row.original_start_at.clone(),
                    &masters,
                    &tags,
                ));
            }
        }
        out.sort_by(|a, b| {
            (&a.start_at, &a.end_at, &a.title, &a.id).cmp(&(
                &b.start_at,
                &b.end_at,
                &b.title,
                &b.id,
            ))
        });
        Ok(out)
    }

    pub fn get_event(&self, id: &str) -> CoreResult<EventDetail> {
        self.db.read(|c| {
            let row = events_repo::get(c, id)?;
            let tags = taxonomy_repo::tags_for_item(c, ItemType::Event, &row.id)?;
            Ok(EventDetail::from_row(row, tags))
        })
    }

    pub fn create_event(&self, input: &UpsertEventInput) -> CoreResult<EventDetail> {
        let mut v = validate_input(input)?;
        if matches!(v.rule, Some(None)) {
            v.rule = None;
        }
        let row = self.db.write(|tx| {
            ensure_category(tx, v.category_id.as_deref())?;
            let row = create_in_tx(tx, &v, None, &[])?;
            apply_tags(tx, &row.id, v.tags.as_deref())?;
            Ok(row)
        })?;
        self.reminder_waker().notify();
        self.get_event(&row.id)
    }

    pub fn update_event(
        &self,
        id: &str,
        input: &UpsertEventInput,
        scope: EventScope,
        occurrence_start_at: Option<&str>,
    ) -> CoreResult<EventDetail> {
        let v = validate_input(input)?;
        let result_id = self.db.write(|tx| {
            ensure_category(tx, v.category_id.as_deref())?;
            let target = events_repo::get(tx, id)?;
            let saved = match (
                target.series_id.clone(),
                target.recurrence_rule_id.is_some(),
                scope,
            ) {
                (Some(_), _, EventScope::This) | (None, false, _) => update_plain(tx, target, &v),
                (Some(series_id), _, EventScope::All) => {
                    let mut master = events_repo::get(tx, &series_id)?;
                    let reference = parse_iso("start_at", &target.start_at)?;
                    update_series_row(tx, &mut master, &v, reference)?;
                    Ok(master.id)
                }
                (None, true, EventScope::This) => {
                    let occurrence = require_occurrence(occurrence_start_at)?;
                    ensure_occurrence(&target, occurrence)?;
                    let mut over = v.clone();
                    over.rule = None;
                    Ok(create_override_in_tx(tx, &target, &over, occurrence)?.id)
                }
                (None, true, EventScope::All) => {
                    let mut master = target;
                    let reference = match occurrence_start_at {
                        Some(value) => parse_iso("occurrence_start_at", value)?,
                        None => parse_iso("start_at", &master.start_at)?,
                    };
                    update_series_row(tx, &mut master, &v, reference)?;
                    Ok(master.id)
                }
            }?;
            apply_tags(tx, &saved, v.tags.as_deref())?;
            Ok(saved)
        })?;
        self.reminder_waker().notify();
        self.get_event(&result_id)
    }

    pub fn delete_event(
        &self,
        id: &str,
        scope: EventScope,
        occurrence_start_at: Option<&str>,
    ) -> CoreResult<()> {
        self.db.write(|tx| {
            let target = events_repo::get(tx, id)?;
            match (
                &target.series_id,
                target.recurrence_rule_id.is_some(),
                scope,
            ) {
                (Some(_), _, EventScope::This) | (None, false, _) => {
                    events_repo::delete(tx, &target.id)
                }
                (Some(series_id), _, EventScope::All) => events_repo::delete(tx, series_id),
                (None, true, EventScope::All) => events_repo::delete(tx, &target.id),
                (None, true, EventScope::This) => {
                    let occurrence = require_occurrence(occurrence_start_at)?;
                    ensure_occurrence(&target, occurrence)?;
                    let slot = iso(occurrence);
                    let mut exceptions = target.exception_dates.clone();
                    if !exceptions.contains(&slot) {
                        exceptions.push(slot);
                        exceptions.sort();
                    }
                    if let Some(rule_id) = &target.recurrence_rule_id {
                        events_repo::set_exceptions(tx, rule_id, &exceptions)?;
                    }
                    let mut master = target;
                    master.exception_dates = exceptions;
                    reminders_service::sync_event(tx, &master, Utc::now())
                }
            }
        })?;
        self.reminder_waker().notify();
        Ok(())
    }
}

fn summary(
    row: &EventRow,
    start_at: String,
    end_at: String,
    original_start_at: Option<String>,
    masters: &HashMap<String, Option<String>>,
    tags: &HashMap<String, Vec<TagRef>>,
) -> EventSummary {
    let is_series_instance = row.recurrence_rule_id.is_some();
    let series_id = if is_series_instance {
        Some(row.id.clone())
    } else {
        row.series_id.clone()
    };
    let recurrence_rrule = match (&row.rrule_text, &row.series_id) {
        (Some(rule), _) => Some(rule.clone()),
        (None, Some(master)) => masters.get(master).cloned().flatten(),
        (None, None) => None,
    };
    EventSummary {
        id: row.id.clone(),
        title: row.title.clone(),
        location: row.location.clone(),
        start_at,
        end_at,
        is_all_day: row.is_all_day,
        timezone: row.timezone.clone(),
        status: row.status,
        category_id: row.category_id.clone(),
        is_recurring: is_series_instance,
        description_md: row.description_md.clone(),
        color: row.color.clone(),
        reminder_minutes: row.reminder_minutes,
        series_id,
        original_start_at,
        is_exception: row.series_id.is_some(),
        recurrence_rrule,
        tags: tags.get(&row.id).cloned().unwrap_or_default(),
    }
}

/// Aktualisiert einen Einzeltermin bzw. eine abgespaltene Einzelinstanz.
fn update_plain(tx: &Transaction<'_>, mut row: EventRow, v: &ValidInput) -> CoreResult<String> {
    let old_timing = (
        row.start_at.clone(),
        row.end_at.clone(),
        row.reminder_minutes,
        row.status,
    );
    copy_fields(&mut row, v);
    let can_recur = row.series_id.is_none();
    match (&v.rule, can_recur) {
        (Some(Some(rule)), true) => {
            let id = events_repo::upsert_rule(
                tx,
                row.recurrence_rule_id.as_deref(),
                rule,
                &v.timezone,
                &[],
            )?;
            row.recurrence_rule_id = Some(id);
            row.rrule_text = Some(rule.to_text());
        }
        (Some(None), true) => {
            if let Some(rule_id) = row.recurrence_rule_id.take() {
                events_repo::update(tx, &row)?;
                events_repo::delete_rule(tx, &rule_id)?;
            }
            row.rrule_text = None;
        }
        _ => {}
    }
    events_repo::update(tx, &row)?;
    let timing_changed = old_timing
        != (
            row.start_at.clone(),
            row.end_at.clone(),
            row.reminder_minutes,
            row.status,
        )
        || v.rule.is_some();
    if timing_changed {
        reminders_service::sync_event(tx, &row, Utc::now())?;
    }
    Ok(row.id)
}

/// Wandzeit-sichere Aktualisierung der gesamten Serie; `reference` ist der bisherige
/// Beginn der bearbeiteten Instanz, `v.start` ihr neuer Beginn.
fn update_series_row(
    tx: &Transaction<'_>,
    master: &mut EventRow,
    v: &ValidInput,
    reference: DateTime<Utc>,
) -> CoreResult<()> {
    let old_tz = engine::parse_tz(&master.timezone)?;
    let old_start = parse_iso("start_at", &master.start_at)?;
    let tz_changed = master.timezone != v.timezone;
    let delta = if tz_changed {
        Duration::zero()
    } else {
        engine::wall_delta(old_tz, reference, v.start)
    };
    let new_start = if tz_changed {
        old_start + (v.start - reference)
    } else {
        engine::shift_wall(old_tz, old_start, delta)
    };
    let new_end = if v.is_all_day {
        let days = (v.end.with_timezone(&v.tz).date_naive()
            - v.start.with_timezone(&v.tz).date_naive())
        .num_days()
        .max(0);
        let date = new_start.with_timezone(&v.tz).date_naive() + Duration::days(days);
        engine::resolve_local(v.tz, date.and_time(NaiveTime::MIN))
    } else {
        new_start + (v.end - v.start)
    };
    let mut shifted = v.clone();
    shifted.start = new_start;
    shifted.end = new_end;
    copy_fields(master, &shifted);

    if !delta.is_zero() {
        let moved: Vec<String> = master
            .exception_dates
            .iter()
            .map(|e| shift_slot(old_tz, e, delta))
            .collect();
        let overrides = events_repo::list_overrides(tx, &master.id)?;
        tx.execute(
            "UPDATE events SET original_start_at = 'tmp:' || id WHERE series_id = ?1",
            [&master.id],
        )?;
        for over in &overrides {
            let slot = over
                .original_start_at
                .as_deref()
                .map(|s| shift_slot(old_tz, s, delta));
            tx.execute(
                "UPDATE events SET original_start_at = ?2 WHERE id = ?1",
                rusqlite::params![over.id, slot],
            )?;
        }
        master.exception_dates = moved;
    }

    match &v.rule {
        Some(Some(rule)) => {
            let id = events_repo::upsert_rule(
                tx,
                master.recurrence_rule_id.as_deref(),
                rule,
                &v.timezone,
                &master.exception_dates,
            )?;
            master.recurrence_rule_id = Some(id);
            master.rrule_text = Some(rule.to_text());
        }
        Some(None) => {
            for over in events_repo::list_overrides(tx, &master.id)? {
                events_repo::delete(tx, &over.id)?;
            }
            if let Some(rule_id) = master.recurrence_rule_id.take() {
                events_repo::update(tx, master)?;
                events_repo::delete_rule(tx, &rule_id)?;
            }
            master.rrule_text = None;
            master.exception_dates.clear();
        }
        None => {
            if let (Some(rule_id), Some(text)) = (&master.recurrence_rule_id, &master.rrule_text) {
                events_repo::upsert_rule(
                    tx,
                    Some(rule_id),
                    &RRule::parse(text)?,
                    &v.timezone,
                    &master.exception_dates,
                )?;
            }
        }
    }
    events_repo::update(tx, master)?;
    reminders_service::sync_event(tx, master, Utc::now())
}

fn shift_slot(tz: chrono_tz::Tz, slot: &str, delta: Duration) -> String {
    DateTime::parse_from_rfc3339(slot)
        .map(|d| iso(engine::shift_wall(tz, d.with_timezone(&Utc), delta)))
        .unwrap_or_else(|_| slot.to_string())
}
