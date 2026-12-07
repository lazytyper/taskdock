//! `submit_quick_input`: die lokal geparste Eingabezeile als Aufgabe, Termin oder Notiz speichern
//! bzw. eine bestehende Aufgabe über die Eingabezeile ändern.

use chrono::{Duration, NaiveTime};

use super::models::ItemType;
use super::nlp::{self, ParsedCapturePreview};
use super::parse_local_now;
use super::task_models::{CreatedItemRef, QuickCaptureCommit, TaskDetail, UpsertTaskInput};
use super::task_recurrence::{self as rec, RecurrenceFrequency, RecurrenceSpec, DEFAULT_TIMEZONE};
use super::tasks_service::recurrence_input;
use super::AppCore;
use crate::db::capture_repo::{self, NewEvent};
use crate::error::{CoreError, CoreResult};

/// Nicht im Text ausdrückbare Felder (Beschreibung, Aufwand, Anheftung …) bleiben bei der
/// Bearbeitung über die Eingabezeile erhalten.
pub fn task_input_from_preview(
    preview: &ParsedCapturePreview,
    existing: Option<&TaskDetail>,
    timezone: &str,
) -> CoreResult<UpsertTaskInput> {
    let reminder_offsets = match preview.reminder_minutes_before {
        Some(minutes) if preview.date.is_some() => vec![minutes],
        _ => existing
            .filter(|_| preview.date.is_some())
            .map(|d| {
                d.reminders
                    .iter()
                    .filter_map(|r| r.offset_minutes)
                    .filter_map(|o| u32::try_from(-o).ok())
                    .collect()
            })
            .unwrap_or_default(),
    };
    let recurrence = preview.recurrence.clone().map(|spec| {
        let mut input = recurrence_input(spec);
        if let Some(old) = existing.and_then(|d| d.recurrence.as_ref()) {
            input.anchor_mode = old.anchor_mode;
            input.ends_at = old.ends_at.clone();
            input.max_occurrences = old.max_occurrences;
        }
        input
    });
    Ok(UpsertTaskInput {
        title: preview.title.clone(),
        description_md: preview
            .task_note
            .clone()
            .or_else(|| existing.map(|d| d.description_md.clone())),
        priority: preview.priority,
        category_name: preview.category.clone(),
        tags: preview.tags.clone(),
        scheduled_date: preview.date.clone(),
        due_time: preview.start_time.clone(),
        estimated_minutes: existing.and_then(|d| d.estimated_minutes),
        pinned: existing.is_some_and(|d| d.pinned),
        reminder_offsets,
        reminder_date: None,
        reminder_time: None,
        recurrence,
        timezone: Some(timezone.to_string()),
    })
}

/// Rekonstruiert aus einer Aufgabe die Eingabezeile, mit der sie sich bearbeiten lässt.
pub fn task_to_input_line(task: &TaskDetail, timezone: &str) -> CoreResult<String> {
    let tz = rec::parse_timezone(timezone)?;
    let mut parts: Vec<String> = Vec::new();
    if let Some(date) = &task.scheduled_date {
        parts.push(date.clone());
    }
    if let Some(due) = &task.due_at {
        if !task.due_is_all_day {
            let local = rec::utc_to_local(tz, rec::parse_utc("due_at", due)?);
            parts.push(local.format("%H:%M").to_string());
        }
    }
    if let Some(r) = &task.recurrence {
        parts.push(recurrence_phrase(&r.spec));
    }
    parts.push(task.title.clone());
    if let Some(c) = &task.category {
        parts.push(format!("@{}", c.name.replace(' ', "_")));
    }
    for tag in &task.tags {
        parts.push(format!("#{}", tag.name.replace(' ', "_")));
    }
    if task.priority > 0 {
        parts.push(
            match task.priority {
                1 => "!niedrig",
                2 => "!mittel",
                _ => "!hoch",
            }
            .to_string(),
        );
    }
    Ok(parts.join(" "))
}

const WEEKDAY_NAMES: [(&str, &str); 7] = [
    ("MO", "Montag"),
    ("TU", "Dienstag"),
    ("WE", "Mittwoch"),
    ("TH", "Donnerstag"),
    ("FR", "Freitag"),
    ("SA", "Samstag"),
    ("SU", "Sonntag"),
];

/// Deutsche Wendung, die der Parser wieder in dieselbe Regel übersetzt.
fn recurrence_phrase(spec: &RecurrenceSpec) -> String {
    let n = spec.interval;
    match spec.frequency {
        RecurrenceFrequency::Hourly if n == 1 => "stündlich".to_string(),
        RecurrenceFrequency::Hourly => format!("alle {n} Stunden"),
        RecurrenceFrequency::Daily if n == 1 => "täglich".to_string(),
        RecurrenceFrequency::Daily => format!("alle {n} Tage"),
        RecurrenceFrequency::Weekly => {
            let day = spec.by_weekday.first().and_then(|code| {
                WEEKDAY_NAMES
                    .iter()
                    .find(|(c, _)| c == code)
                    .map(|(_, name)| *name)
            });
            match (day, n) {
                (Some(day), 1) => format!("jeden {day}"),
                (None, 1) => "wöchentlich".to_string(),
                (_, n) => format!("alle {n} Wochen"),
            }
        }
        RecurrenceFrequency::Monthly if n == 1 => "monatlich".to_string(),
        RecurrenceFrequency::Monthly => format!("alle {n} Monate"),
        RecurrenceFrequency::Yearly if n == 1 => "jährlich".to_string(),
        RecurrenceFrequency::Yearly => format!("alle {n} Jahre"),
    }
}

impl AppCore {
    /// Text für die Eingabezeile im Bearbeitungsmodus.
    pub fn task_input_line(&self, id: &str, timezone: &str) -> CoreResult<String> {
        task_to_input_line(&self.get_task(id)?, timezone)
    }

    pub fn submit_quick_input(&self, commit: &QuickCaptureCommit) -> CoreResult<CreatedItemRef> {
        let now = parse_local_now(&commit.now_iso)?;
        let parse_override = if commit.target_id.is_some() {
            Some(ItemType::Task)
        } else {
            commit.type_override
        };
        let preview = nlp::parse_with(&commit.raw, now, &commit.dismissed, parse_override);
        let timezone = if commit.timezone.trim().is_empty() {
            DEFAULT_TIMEZONE
        } else {
            commit.timezone.as_str()
        };

        if let Some(target) = &commit.target_id {
            if preview.title.trim().is_empty() {
                return Err(CoreError::validation(
                    "raw",
                    "Der Titel darf nicht leer sein",
                ));
            }
            let existing = self.get_task(target)?;
            let input = task_input_from_preview(&preview, Some(&existing), timezone)?;
            let updated = self.update_task(target, &input)?;
            return Ok(CreatedItemRef {
                item_type: ItemType::Task,
                id: updated.id,
                title: updated.title,
            });
        }

        match preview.item_type {
            ItemType::Task => {
                if preview.title.trim().is_empty() {
                    return Err(CoreError::validation(
                        "raw",
                        "Der Titel darf nicht leer sein",
                    ));
                }
                let input = task_input_from_preview(&preview, None, timezone)?;
                let created = self.create_task(&input)?;
                Ok(CreatedItemRef {
                    item_type: ItemType::Task,
                    id: created.id,
                    title: created.title,
                })
            }
            ItemType::Event => {
                if preview.title.trim().is_empty() {
                    return Err(CoreError::validation(
                        "raw",
                        "Der Titel darf nicht leer sein",
                    ));
                }
                self.capture_event(&preview, now.date(), timezone)
            }
            ItemType::Note => {
                if preview.title.trim().is_empty() {
                    return Err(CoreError::validation(
                        "raw",
                        "Der Titel darf nicht leer sein",
                    ));
                }
                let id = self.db.write(|tx| {
                    capture_repo::insert_note(
                        tx,
                        &preview.title,
                        preview.category.as_deref(),
                        &preview.tags,
                    )
                })?;
                Ok(CreatedItemRef {
                    item_type: ItemType::Note,
                    id,
                    title: preview.title,
                })
            }
            ItemType::Link => self.capture_link(&preview),
        }
    }

    fn capture_link(&self, preview: &ParsedCapturePreview) -> CoreResult<CreatedItemRef> {
        use super::models::LinkCreateInput;
        let url = preview.url.clone().ok_or_else(|| {
            CoreError::validation("url", "Keine URL erkannt – Prefix „link:“ oder volle URL")
        })?;
        let title = if preview.title.trim().is_empty() {
            None
        } else {
            Some(preview.title.clone())
        };
        let created = self.create_link(&LinkCreateInput {
            url,
            title,
            description: None,
            category: None,
            tags: Some(preview.tags.clone()),
            relations: None,
            is_favorite: None,
        })?;
        Ok(CreatedItemRef {
            item_type: ItemType::Link,
            id: created.id,
            title: created.title,
        })
    }

    fn capture_event(
        &self,
        preview: &ParsedCapturePreview,
        today: chrono::NaiveDate,
        timezone: &str,
    ) -> CoreResult<CreatedItemRef> {
        let tz = rec::parse_timezone(timezone)?;
        let day = match &preview.date {
            Some(d) => rec::parse_day("date", d)?,
            None => today,
        };
        let (start, end, all_day) = match &preview.start_time {
            Some(time) => {
                let start_local = day.and_time(rec::parse_hm("start_time", time)?);
                let end_local = match &preview.end_time {
                    Some(end) => {
                        let mut e = day.and_time(rec::parse_hm("end_time", end)?);
                        if e <= start_local {
                            e += Duration::days(1);
                        }
                        e
                    }
                    None => start_local + Duration::hours(1),
                };
                (
                    rec::local_to_utc(tz, start_local),
                    rec::local_to_utc(tz, end_local),
                    false,
                )
            }
            None => {
                let midnight = NaiveTime::MIN;
                (
                    rec::local_to_utc(tz, day.and_time(midnight)),
                    rec::local_to_utc(tz, (day + Duration::days(1)).and_time(midnight)),
                    true,
                )
            }
        };
        let recurrence = preview.recurrence.clone().map(recurrence_input);
        let id = self.db.write(|tx| {
            capture_repo::insert_event(
                tx,
                &NewEvent {
                    title: &preview.title,
                    category_name: preview.category.as_deref(),
                    tags: &preview.tags,
                    start_at: start,
                    end_at: end,
                    is_all_day: all_day,
                    timezone,
                    recurrence: recurrence.as_ref(),
                    reminder_minutes_before: preview.reminder_minutes_before,
                },
            )
        })?;
        Ok(CreatedItemRef {
            item_type: ItemType::Event,
            id,
            title: preview.title.clone(),
        })
    }
}
