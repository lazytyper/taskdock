//! ICS-Import/-Export auf Basis von [`super::ics`] und [`super::events_service`].

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::events_service::{
    create_in_tx, create_override_in_tx, iso, validate_input, UpsertEventInput, ValidInput,
};
use super::ics::{self, IcsEvent, IcsOut, IcsTime};
use super::models::EventStatus;
use super::recurrence_engine as engine;
use super::AppCore;
use crate::db::events_repo::{self, EventRow};
use crate::error::{CoreError, CoreResult};

const MAX_ICS_BYTES: usize = 10 * 1024 * 1024;
const MAX_ICS_EVENTS: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IcsDuplicates {
    /// Termine mit bereits vorhandener UID bleiben unverändert.
    Skip,
    /// Vorhandene Termine mit gleicher UID werden ersetzt.
    Replace,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct IcsImportReport {
    pub created: u32,
    pub replaced: u32,
    pub skipped: u32,
    pub warnings: Vec<String>,
}

fn status_of(ev: &IcsEvent) -> EventStatus {
    match ev.status.as_deref() {
        Some("TENTATIVE") => EventStatus::Tentative,
        Some("CANCELLED") => EventStatus::Canceled,
        _ => EventStatus::Confirmed,
    }
}

/// Wandelt ein VEVENT in eine geprüfte Eingabe; `Err` enthält die Warnung zum Überspringen.
fn to_input(
    ev: &IcsEvent,
    default_tz: Tz,
    is_override: bool,
    warnings: &mut Vec<String>,
) -> Result<(ValidInput, Vec<DateTime<Utc>>), String> {
    let label = if ev.summary.is_empty() {
        "(ohne Titel)"
    } else {
        ev.summary.as_str()
    };
    let Some(start_time) = ev.start.as_ref() else {
        return Err(format!("„{label}“ ohne DTSTART übersprungen"));
    };
    let all_day = start_time.is_date();
    let recurring = ev.rrule.is_some() && !is_override;
    let tz = match start_time {
        IcsTime::Zoned { .. } => start_time.tz().unwrap_or(default_tz),
        IcsTime::Utc(_) if recurring => chrono_tz::UTC,
        _ => default_tz,
    };
    let start = start_time.resolve(default_tz, warnings);
    let end = match (&ev.end, ev.duration) {
        (Some(end), _) => end.resolve(tz, warnings),
        (None, Some(d)) => start + d,
        (None, None) if all_day => {
            let next = start.with_timezone(&tz).date_naive() + Duration::days(1);
            engine::resolve_local(tz, next.and_time(NaiveTime::MIN))
        }
        (None, None) => start,
    };
    let end = if end < start { start } else { end };

    let mut rule_text = None;
    if recurring {
        match ev.rrule.as_deref().map(|r| engine::RRule::parse(r).map(|_| r)) {
            Some(Ok(text)) => rule_text = Some(text.to_string()),
            Some(Err(e)) => warnings.push(format!(
                "„{label}“: Wiederholungsregel wird nicht unterstützt ({e}) – als Einzeltermin importiert"
            )),
            None => {}
        }
    }
    let exdates = ev.exdates.iter().map(|t| t.resolve(tz, warnings)).collect();
    let input = UpsertEventInput {
        title: if ev.summary.trim().is_empty() {
            "(ohne Titel)".into()
        } else {
            ev.summary.clone()
        },
        description_md: ev.description.clone(),
        location: ev.location.clone(),
        category_id: None,
        color: ev.color.clone(),
        start_at: iso(start),
        end_at: iso(end),
        is_all_day: all_day,
        timezone: tz.name().to_string(),
        status: Some(status_of(ev)),
        reminder_minutes: ev.alarm_minutes,
        recurrence_rrule: rule_text,
        tags: None,
    };
    validate_input(&input)
        .map(|v| (v, exdates))
        .map_err(|e| format!("„{label}“ übersprungen: {e}"))
}

impl AppCore {
    /// Importiert VEVENTs aus ICS-Text. Fehlerhafte Einträge werden mit Warnung übersprungen.
    pub fn import_ics(
        &self,
        text: &str,
        default_timezone: &str,
        duplicates: IcsDuplicates,
    ) -> CoreResult<IcsImportReport> {
        if text.len() > MAX_ICS_BYTES {
            return Err(CoreError::validation(
                "file",
                "ICS-Datei ist zu groß (maximal 10 MB)",
            ));
        }
        let default_tz = engine::parse_tz(default_timezone)?;
        let parsed = ics::parse(text);
        if parsed.events.len() > MAX_ICS_EVENTS {
            return Err(CoreError::validation(
                "file",
                "Zu viele Termine in der ICS-Datei",
            ));
        }
        let mut report = IcsImportReport {
            warnings: parsed.warnings,
            ..Default::default()
        };

        let mut order: Vec<String> = Vec::new();
        let mut masters: HashMap<String, &IcsEvent> = HashMap::new();
        let mut overrides: HashMap<String, Vec<&IcsEvent>> = HashMap::new();
        let mut standalone: Vec<&IcsEvent> = Vec::new();
        for ev in &parsed.events {
            match (&ev.uid, ev.recurrence_id.is_some()) {
                (Some(uid), false) => {
                    if !masters.contains_key(uid) {
                        order.push(uid.clone());
                    }
                    masters.insert(uid.clone(), ev);
                }
                (Some(uid), true) => overrides.entry(uid.clone()).or_default().push(ev),
                (None, _) => standalone.push(ev),
            }
        }
        for uid in overrides.keys() {
            if !masters.contains_key(uid) {
                report.warnings.push(format!(
                    "Einzelinstanz ohne Serie (UID {uid}) wird als eigener Termin importiert"
                ));
            }
        }

        let mut warnings = std::mem::take(&mut report.warnings);
        let outcome = self.db.write(|tx| {
            let mut created = 0u32;
            let mut replaced = 0u32;
            let mut skipped = 0u32;
            let mut imported_uids: HashSet<String> = HashSet::new();

            for uid in &order {
                let ev = masters[uid];
                let existing = events_repo::find_by_uid(tx, uid)?;
                if let Some(old) = &existing {
                    if duplicates == IcsDuplicates::Skip {
                        skipped += 1;
                        continue;
                    }
                    events_repo::delete(tx, &old.id)?;
                }
                let (valid, exdates) = match to_input(ev, default_tz, false, &mut warnings) {
                    Ok(ok) => ok,
                    Err(w) => {
                        warnings.push(w);
                        skipped += 1;
                        continue;
                    }
                };
                let exceptions: Vec<String> = exdates.into_iter().map(iso).collect();
                let master = create_in_tx(tx, &valid, Some(uid.clone()), &exceptions)?;
                imported_uids.insert(uid.clone());
                if existing.is_some() {
                    replaced += 1;
                } else {
                    created += 1;
                }
                for over in overrides.get(uid).map(Vec::as_slice).unwrap_or_default() {
                    import_override(tx, &master, over, default_tz, &mut warnings)?;
                }
            }

            for (uid, list) in &overrides {
                if masters.contains_key(uid) {
                    continue;
                }
                for ev in list {
                    match to_input(ev, default_tz, true, &mut warnings) {
                        Ok((valid, _)) => {
                            create_in_tx(tx, &valid, None, &[])?;
                            created += 1;
                        }
                        Err(w) => {
                            warnings.push(w);
                            skipped += 1;
                        }
                    }
                }
            }
            for ev in standalone {
                match to_input(ev, default_tz, false, &mut warnings) {
                    Ok((valid, exdates)) => {
                        let exceptions: Vec<String> = exdates.into_iter().map(iso).collect();
                        create_in_tx(tx, &valid, None, &exceptions)?;
                        created += 1;
                    }
                    Err(w) => {
                        warnings.push(w);
                        skipped += 1;
                    }
                }
            }
            Ok((created, replaced, skipped))
        });
        let (created, replaced, skipped) = outcome?;
        report.created = created;
        report.replaced = replaced;
        report.skipped = skipped;
        report.warnings = warnings;
        self.reminder_waker().notify();
        Ok(report)
    }

    /// Exportiert alle Termine (Serien mit RRULE/EXDATE, Einzelinstanzen mit RECURRENCE-ID).
    pub fn export_ics(&self) -> CoreResult<String> {
        let rows = self.db.read(events_repo::list_all)?;
        Ok(ics::export(&rows_to_ics(&rows)?))
    }
}

fn import_override(
    tx: &rusqlite::Transaction<'_>,
    master: &EventRow,
    ev: &IcsEvent,
    default_tz: Tz,
    warnings: &mut Vec<String>,
) -> CoreResult<()> {
    if master.recurrence_rule_id.is_none() {
        warnings.push(format!(
            "Einzelinstanz zu „{}“ ohne Wiederholungsregel ignoriert",
            master.title
        ));
        return Ok(());
    }
    let master_tz = engine::parse_tz(&master.timezone)?;
    let Some(slot) = ev
        .recurrence_id
        .as_ref()
        .map(|t| t.resolve(master_tz, warnings))
    else {
        return Ok(());
    };
    match to_input(ev, default_tz, true, warnings) {
        Ok((valid, _)) => {
            let mut valid = valid;
            valid.timezone = master.timezone.clone();
            valid.tz = master_tz;
            create_override_in_tx(tx, master, &valid, slot)?;
        }
        Err(w) => warnings.push(w),
    }
    Ok(())
}

fn rows_to_ics(rows: &[EventRow]) -> CoreResult<Vec<IcsOut>> {
    let uid_of: HashMap<&str, String> = rows
        .iter()
        .map(|r| {
            (
                r.id.as_str(),
                r.ical_uid
                    .clone()
                    .unwrap_or_else(|| format!("{}@taskdock", r.id)),
            )
        })
        .collect();
    let slots_by_master: HashMap<&str, HashSet<&str>> =
        rows.iter().fold(HashMap::new(), |mut acc, r| {
            if let (Some(series), Some(slot)) = (&r.series_id, &r.original_start_at) {
                acc.entry(series.as_str())
                    .or_default()
                    .insert(slot.as_str());
            }
            acc
        });

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let tz = engine::parse_tz(&row.timezone)?;
        let start = super::events_service::parse_iso("start_at", &row.start_at)?;
        let end = super::events_service::parse_iso("end_at", &row.end_at)?;
        let uid = match &row.series_id {
            Some(master) => uid_of
                .get(master.as_str())
                .cloned()
                .unwrap_or_else(|| uid_of[row.id.as_str()].clone()),
            None => uid_of[row.id.as_str()].clone(),
        };
        let recurrence_id = row
            .original_start_at
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc));
        let overridden = slots_by_master.get(row.id.as_str());
        let exdates = row
            .exception_dates
            .iter()
            .filter(|e| !overridden.is_some_and(|set| set.contains(e.as_str())))
            .filter_map(|e| DateTime::parse_from_rfc3339(e).ok())
            .map(|d| d.with_timezone(&Utc))
            .collect();
        out.push(IcsOut {
            uid,
            summary: row.title.clone(),
            description: row.description_md.clone(),
            location: row.location.clone(),
            start,
            end,
            all_day: row.is_all_day,
            tz,
            rrule: row.rrule_text.clone(),
            exdates,
            recurrence_id,
            status: match row.status {
                EventStatus::Confirmed => "CONFIRMED",
                EventStatus::Tentative => "TENTATIVE",
                EventStatus::Canceled => "CANCELLED",
            },
            color: row.color.clone(),
            reminder_minutes: row.reminder_minutes,
            stamp: super::events_service::parse_iso("updated_at", &row.updated_at).unwrap_or(start),
        });
    }
    Ok(out)
}
