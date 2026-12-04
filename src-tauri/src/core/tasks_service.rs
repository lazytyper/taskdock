//! Schreibende Aufgaben-Operationen von `AppCore` (inkl. Wiederholung und Undo/Redo).

use chrono::{DateTime, Duration, NaiveTime, Utc};
use chrono_tz::Tz;
use rusqlite::Transaction;

use super::models::{ItemType, NoteLinkRef, TaskStatus};
use super::task_models::{
    CompleteTaskResult, RecurrenceInput, TaskDetail, UndoOutcome, UndoState, UpsertTaskInput,
};
use super::task_recurrence::{
    self as rec, AnchorMode, RecurrenceFrequency, RecurrenceSpec, DEFAULT_TIMEZONE,
};
use super::task_undo::{self, Recorder};
use super::AppCore;
use crate::db::tasks_repo::{self as repo, RuleRow, TaskRow};
use crate::db::{labels, new_id, notes_repo};
use crate::error::{CoreError, CoreResult};

const MAX_TITLE_CHARS: usize = 500;
/// Entspricht dem Limit in `notes_service` für `note_links`.
const MAX_NOTE_LINKS: usize = 100;
/// Aufgaben mit Datum, aber ohne Uhrzeit erinnern relativ zu diesem Zeitpunkt.
const ALL_DAY_REMINDER_TIME: (u32, u32) = (9, 0);

struct Schedule {
    scheduled_date: Option<String>,
    due_at: Option<String>,
    all_day: bool,
    reminder_base: Option<DateTime<Utc>>,
}

fn schedule_for(tz: Tz, date: Option<&str>, time: Option<&str>) -> CoreResult<Schedule> {
    let Some(date) = date else {
        if time.is_some() {
            return Err(CoreError::validation(
                "due_time",
                "Eine Uhrzeit benötigt ein Datum",
            ));
        }
        return Ok(Schedule {
            scheduled_date: None,
            due_at: None,
            all_day: true,
            reminder_base: None,
        });
    };
    let day = rec::parse_day("scheduled_date", date)?;
    match time {
        Some(time) => {
            let at = rec::local_to_utc(tz, day.and_time(rec::parse_hm("due_time", time)?));
            Ok(Schedule {
                scheduled_date: Some(date.to_string()),
                due_at: Some(rec::format_utc(at)),
                all_day: false,
                reminder_base: Some(at),
            })
        }
        None => {
            let (h, m) = ALL_DAY_REMINDER_TIME;
            let base = NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default();
            Ok(Schedule {
                scheduled_date: Some(date.to_string()),
                due_at: None,
                all_day: true,
                reminder_base: Some(rec::local_to_utc(tz, day.and_time(base))),
            })
        }
    }
}

fn clean_title(title: &str) -> CoreResult<String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(CoreError::validation("title", "Titel darf nicht leer sein"));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::validation("title", "Titel ist zu lang"));
    }
    Ok(title.to_string())
}

/// Fester Erinnerungszeitpunkt aus lokalem Datum (+ optionaler Uhrzeit).
fn absolute_reminder(
    tz: Tz,
    date: Option<&str>,
    time: Option<&str>,
) -> CoreResult<Option<DateTime<Utc>>> {
    let Some(date) = date.map(str::trim).filter(|d| !d.is_empty()) else {
        if time.is_some() {
            return Err(CoreError::validation(
                "reminder_time",
                "Eine Erinnerungsuhrzeit benötigt ein Datum",
            ));
        }
        return Ok(None);
    };
    let day = rec::parse_day("reminder_date", date)?;
    let hm = match time.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => rec::parse_hm("reminder_time", t)?,
        None => {
            let (h, m) = ALL_DAY_REMINDER_TIME;
            NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default()
        }
    };
    Ok(Some(rec::local_to_utc(tz, day.and_time(hm))))
}

fn write_reminders(
    tx: &Transaction<'_>,
    task_id: &str,
    base: Option<DateTime<Utc>>,
    offsets: &[u32],
    absolute: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> CoreResult<()> {
    repo::delete_open_reminders(tx, task_id)?;
    if !offsets.is_empty() {
        let Some(base) = base else {
            return Err(CoreError::validation(
                "reminder_offsets",
                "Eine Erinnerung benötigt ein Datum",
            ));
        };
        let mut offsets = offsets.to_vec();
        offsets.sort_unstable();
        offsets.dedup();
        for offset in offsets {
            let trigger = base - Duration::minutes(i64::from(offset));
            let stored = -i32::try_from(offset)
                .map_err(|_| CoreError::validation("reminder_offsets", "Vorlaufzeit zu groß"))?;
            repo::insert_reminder(
                tx,
                task_id,
                &repo::new_reminder(rec::format_utc(trigger), Some(stored)),
            )?;
        }
        return Ok(());
    }
    if let Some(trigger) = absolute {
        if trigger >= now {
            repo::insert_reminder(
                tx,
                task_id,
                &repo::new_reminder(rec::format_utc(trigger), None),
            )?;
        }
    }
    Ok(())
}

fn rule_from_input(
    tx: &Transaction<'_>,
    existing: Option<&str>,
    input: &RecurrenceInput,
    tz_name: &str,
) -> CoreResult<RuleRow> {
    input.spec.validate()?;
    if let Some(ends) = &input.ends_at {
        rec::parse_utc("ends_at", ends)?;
    }
    if input.max_occurrences == Some(0) {
        return Err(CoreError::validation(
            "max_occurrences",
            "Mindestens eine Wiederholung",
        ));
    }
    let (id, count, created_at) = match existing {
        Some(id) => match repo::load_rule(tx, id)? {
            Some(old) => (old.id, old.occurrence_count, old.created_at),
            None => (new_id(), 0, crate::db::now_utc_iso()),
        },
        None => (new_id(), 0, crate::db::now_utc_iso()),
    };
    Ok(repo::rule_row_from_input(
        id, input, tz_name, count, created_at,
    ))
}

/// Legt eine Aufgabe an oder ersetzt die bearbeitbaren Felder einer bestehenden.
fn write_task(
    tx: &Transaction<'_>,
    existing: Option<TaskRow>,
    input: &UpsertTaskInput,
    now: DateTime<Utc>,
) -> CoreResult<String> {
    let title = clean_title(&input.title)?;
    let priority = input.priority.unwrap_or(0);
    if priority > 3 {
        return Err(CoreError::validation(
            "priority",
            "Priorität liegt zwischen 0 und 3",
        ));
    }
    if input.estimated_minutes == Some(0) {
        return Err(CoreError::validation(
            "estimated_minutes",
            "Aufwand muss größer als 0 sein",
        ));
    }
    let tz_name = input.timezone.as_deref().unwrap_or(DEFAULT_TIMEZONE);
    let tz = rec::parse_timezone(tz_name)?;

    let mut date = input.scheduled_date.clone();
    if date.is_none() {
        if let Some(r) = &input.recurrence {
            r.spec.validate()?;
            let today = rec::utc_to_local(tz, now).date();
            date = Some(rec::first_on_or_after(&r.spec, today).to_string());
        }
    }
    let schedule = schedule_for(tz, date.as_deref(), input.due_time.as_deref())?;
    let category_id = match input.category_name.as_deref().map(str::trim) {
        Some(name) if !name.is_empty() => Some(labels::ensure_category(tx, name)?.id),
        _ => None,
    };

    let now_iso = rec::format_utc(now);
    let is_new = existing.is_none();
    let mut row = match existing {
        Some(row) => row,
        None => TaskRow {
            id: new_id(),
            title: String::new(),
            description_md: String::new(),
            status: TaskStatus::Open.as_str().to_string(),
            priority: 0,
            category_id: None,
            recurrence_rule_id: None,
            scheduled_date: None,
            due_at: None,
            due_is_all_day: true,
            estimated_minutes: None,
            pinned: false,
            sort_order: repo::next_sort_order(tx)?,
            completed_at: None,
            created_at: now_iso.clone(),
            updated_at: now_iso.clone(),
        },
    };
    let old_rule = row.recurrence_rule_id.clone();
    row.title = title;
    row.description_md = input.description_md.clone().unwrap_or_default();
    row.priority = priority;
    row.category_id = category_id;
    row.scheduled_date = schedule.scheduled_date.clone();
    row.due_at = schedule.due_at.clone();
    row.due_is_all_day = schedule.all_day;
    row.estimated_minutes = input.estimated_minutes;
    row.pinned = input.pinned;
    row.updated_at = now_iso;

    match &input.recurrence {
        Some(r) => {
            let rule = rule_from_input(tx, old_rule.as_deref(), r, tz_name)?;
            repo::upsert_rule(tx, &rule)?;
            row.recurrence_rule_id = Some(rule.id);
        }
        None => row.recurrence_rule_id = None,
    }

    if is_new {
        repo::insert_row(tx, &row)?;
    } else {
        repo::update_row(tx, &row)?;
    }
    if let Some(old) = old_rule {
        if row.recurrence_rule_id.as_deref() != Some(old.as_str()) {
            repo::delete_rule_if_orphan(tx, &old)?;
        }
    }
    labels::set_item_tags(tx, ItemType::Task, &row.id, &input.tags)?;
    let absolute = absolute_reminder(
        tz,
        input.reminder_date.as_deref(),
        input.reminder_time.as_deref(),
    )?;
    write_reminders(
        tx,
        &row.id,
        schedule.reminder_base,
        &input.reminder_offsets,
        absolute,
        now,
    )?;
    Ok(row.id)
}

/// Legt nach dem Erledigen die nächste Instanz einer Serie an.
fn spawn_next_instance(
    tx: &Transaction<'_>,
    done: &TaskRow,
    now: DateTime<Utc>,
) -> CoreResult<Option<String>> {
    let Some(rule_id) = &done.recurrence_rule_id else {
        return Ok(None);
    };
    let Some(mut rule) = repo::load_rule(tx, rule_id)? else {
        return Ok(None);
    };
    let spec = repo::spec_from_rule(&rule)?;
    let tz = rec::parse_timezone(&rule.timezone)?;
    let today = rec::utc_to_local(tz, now).date();
    rule.occurrence_count += 1;
    rule.updated_at = rec::format_utc(now);
    repo::upsert_rule(tx, &rule)?;

    if rule
        .max_occurrences
        .is_some_and(|max| rule.occurrence_count >= max)
    {
        return Ok(None);
    }
    let due_local = done
        .due_at
        .as_deref()
        .filter(|_| !done.due_is_all_day)
        .map(|at| rec::parse_utc("due_at", at).map(|t| rec::utc_to_local(tz, t)))
        .transpose()?;
    let now_local = rec::utc_to_local(tz, now);

    // Stündliche Serien springen in Wandzeit um INTERVAL Stunden; sonst kalendertagsbasiert.
    let (next_day, next_time, end_probe) = if spec.frequency == RecurrenceFrequency::Hourly {
        let base = match AnchorMode::parse(&rule.anchor_mode).unwrap_or_default() {
            AnchorMode::Completion => now_local,
            AnchorMode::Schedule => due_local.unwrap_or_else(|| {
                done.scheduled_date
                    .as_deref()
                    .and_then(|d| rec::parse_day("scheduled_date", d).ok())
                    .map(|day| day.and_time(now_local.time()))
                    .unwrap_or(now_local)
            }),
        };
        let Some(next_local) = rec::next_occurrence_datetime(&spec, base, now_local) else {
            return Ok(None);
        };
        let probe = rec::local_to_utc(tz, next_local);
        (next_local.date(), Some(next_local.time()), probe)
    } else {
        let base_day = match AnchorMode::parse(&rule.anchor_mode).unwrap_or_default() {
            AnchorMode::Completion => today,
            AnchorMode::Schedule => done
                .scheduled_date
                .as_deref()
                .map(|d| rec::parse_day("scheduled_date", d))
                .transpose()?
                .or_else(|| due_local.map(|d| d.date()))
                .unwrap_or(today),
        };
        let Some(next_day) = rec::next_occurrence(&spec, base_day, today) else {
            return Ok(None);
        };
        let next_time = due_local.map(|d| d.time());
        let end_probe =
            rec::local_to_utc(tz, next_day.and_time(next_time.unwrap_or(NaiveTime::MIN)));
        (next_day, next_time, end_probe)
    };
    if let Some(ends) = &rule.ends_at {
        if end_probe > rec::parse_utc("ends_at", ends)? {
            return Ok(None);
        }
    }

    let now_iso = rec::format_utc(now);
    let new_id_value = new_id();
    let next_row = TaskRow {
        id: new_id_value.clone(),
        status: TaskStatus::Open.as_str().to_string(),
        scheduled_date: Some(next_day.to_string()),
        due_at: next_time.map(|_| rec::format_utc(end_probe)),
        due_is_all_day: next_time.is_none(),
        completed_at: None,
        created_at: now_iso.clone(),
        updated_at: now_iso.clone(),
        ..done.clone()
    };
    repo::insert_row(tx, &next_row)?;

    for sub in repo::load_subtasks(tx, &done.id)? {
        repo::insert_subtask(
            tx,
            &repo::SubtaskRow {
                id: new_id(),
                task_id: new_id_value.clone(),
                is_done: false,
                completed_at: None,
                created_at: now_iso.clone(),
                updated_at: now_iso.clone(),
                ..sub
            },
        )?;
    }
    let tags: Vec<String> = labels::tags_of(tx, ItemType::Task, &done.id)?
        .into_iter()
        .map(|t| t.name)
        .collect();
    labels::set_item_tags(tx, ItemType::Task, &new_id_value, &tags)?;

    let base_instant = match next_time {
        Some(_) => end_probe,
        None => {
            let (h, m) = ALL_DAY_REMINDER_TIME;
            rec::local_to_utc(
                tz,
                next_day.and_time(NaiveTime::from_hms_opt(h, m, 0).unwrap_or_default()),
            )
        }
    };
    let mut offsets: Vec<i32> = repo::load_reminders(tx, &done.id)?
        .into_iter()
        .filter_map(|r| r.offset_minutes)
        .collect();
    offsets.sort_unstable();
    offsets.dedup();
    for offset in offsets {
        let trigger = base_instant + Duration::minutes(i64::from(offset));
        repo::insert_reminder(
            tx,
            &new_id_value,
            &repo::new_reminder(rec::format_utc(trigger), Some(offset)),
        )?;
    }
    Ok(Some(new_id_value))
}

/// Kopiert eine Aufgabe; optional mit neuem `scheduled_date` und ohne Serie.
fn clone_task_row(
    tx: &Transaction<'_>,
    source_id: &str,
    scheduled_date: Option<&str>,
    copy_recurrence: bool,
    recorder: &mut Recorder,
) -> CoreResult<TaskDetail> {
    let source = repo::require_row(tx, source_id)?;
    let now = rec::format_utc(Utc::now());
    let copy_id = new_id();
    let rule_id = if copy_recurrence {
        match &source.recurrence_rule_id {
            Some(rid) => match repo::load_rule(tx, rid)? {
                Some(rule) => {
                    let copy = RuleRow {
                        id: new_id(),
                        occurrence_count: 0,
                        created_at: now.clone(),
                        updated_at: now.clone(),
                        ..rule
                    };
                    repo::upsert_rule(tx, &copy)?;
                    Some(copy.id)
                }
                None => None,
            },
            None => None,
        }
    } else {
        None
    };

    let (scheduled_date, due_at, due_is_all_day) = match scheduled_date {
        Some(date) => {
            let day = rec::parse_day("scheduled_date", date)?;
            let due_at = if !source.due_is_all_day {
                source
                    .due_at
                    .as_deref()
                    .map(|at| {
                        let tz = rec::parse_timezone(DEFAULT_TIMEZONE)?;
                        let local = rec::utc_to_local(tz, rec::parse_utc("due_at", at)?);
                        Ok::<_, CoreError>(rec::format_utc(rec::local_to_utc(
                            tz,
                            day.and_time(local.time()),
                        )))
                    })
                    .transpose()?
            } else {
                None
            };
            let all_day = source.due_is_all_day || due_at.is_none();
            (Some(date.to_string()), due_at, all_day)
        }
        None => (
            source.scheduled_date.clone(),
            source.due_at.clone(),
            source.due_is_all_day,
        ),
    };
    let skip_reminders = scheduled_date.is_some() && !copy_recurrence;

    let copy = TaskRow {
        id: copy_id.clone(),
        status: TaskStatus::Open.as_str().to_string(),
        completed_at: None,
        recurrence_rule_id: rule_id,
        scheduled_date,
        due_at,
        due_is_all_day,
        created_at: now.clone(),
        updated_at: now.clone(),
        ..source.clone()
    };
    repo::insert_row(tx, &copy)?;
    recorder.created(&copy_id);
    repo::set_sort_order(tx, &copy_id, source.sort_order + 0.5)?;
    for sub in repo::load_subtasks(tx, source_id)? {
        repo::insert_subtask(
            tx,
            &repo::SubtaskRow {
                id: new_id(),
                task_id: copy_id.clone(),
                is_done: false,
                completed_at: None,
                created_at: now.clone(),
                updated_at: now.clone(),
                ..sub
            },
        )?;
    }
    let tags: Vec<String> = labels::tags_of(tx, ItemType::Task, source_id)?
        .into_iter()
        .map(|t| t.name)
        .collect();
    labels::set_item_tags(tx, ItemType::Task, &copy_id, &tags)?;
    if !skip_reminders
        && (source.status == TaskStatus::Open.as_str() || source.status == "in_progress")
    {
        for r in repo::load_reminders(tx, source_id)? {
            if matches!(r.status.as_str(), "pending" | "snoozed") {
                repo::insert_reminder(
                    tx,
                    &copy_id,
                    &repo::new_reminder(r.trigger_at, r.offset_minutes),
                )?;
            }
        }
    }
    repo::detail(tx, &copy_id)
}

impl AppCore {
    /// Führt eine Schreiboperation in einer Transaktion aus und legt dafür einen
    /// Undo-Eintrag an, sofern sich der Zustand der betroffenen Aufgaben geändert hat.
    fn mutate<T>(
        &self,
        label: &str,
        touched: &[String],
        f: impl FnOnce(&Transaction<'_>, &mut Recorder) -> CoreResult<T>,
    ) -> CoreResult<T> {
        let (value, entry) = self.db.write(|tx| {
            let mut recorder = Recorder::begin(tx, touched)?;
            let value = f(tx, &mut recorder)?;
            Ok((value, recorder.finish(tx, label)?))
        })?;
        if let Some(entry) = entry {
            self.undo_stack().record(entry);
        }
        Ok(value)
    }

    pub fn get_task(&self, id: &str) -> CoreResult<TaskDetail> {
        self.db.read(|c| repo::detail(c, id))
    }

    pub fn create_task(&self, input: &UpsertTaskInput) -> CoreResult<TaskDetail> {
        self.create_task_at(input, Utc::now())
    }

    pub fn create_task_at(
        &self,
        input: &UpsertTaskInput,
        now: DateTime<Utc>,
    ) -> CoreResult<TaskDetail> {
        self.mutate("Aufgabe angelegt", &[], |tx, recorder| {
            let id = write_task(tx, None, input, now)?;
            recorder.created(&id);
            repo::detail(tx, &id)
        })
    }

    /// Legt eine Aufgabe aus einer Notiz an und verknüpft beide über `note_links`.
    /// Titel, Inhalt, Kategorie, Tags und optionaler Tagesbezug (`linked_date`) werden übernommen;
    /// `title` überschreibt den Notiztitel, sofern nicht leer.
    pub fn create_task_from_note(
        &self,
        note_id: &str,
        title: Option<&str>,
    ) -> CoreResult<TaskDetail> {
        if uuid::Uuid::parse_str(note_id).is_err() || note_id.len() != 36 {
            return Err(CoreError::validation("note_id", "Ungültige ID"));
        }
        let override_title = title
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string);

        self.mutate("Aufgabe aus Notiz", &[], |tx, recorder| {
            let note = notes_repo::get(tx, note_id)?;
            if note.links.len() >= MAX_NOTE_LINKS {
                return Err(CoreError::validation(
                    "links",
                    format!("Höchstens {MAX_NOTE_LINKS} Verknüpfungen"),
                ));
            }

            let category_name = match &note.category_id {
                Some(id) => labels::category_by_id(tx, id)?.map(|c| c.name),
                None => None,
            };
            let tags: Vec<String> = note.tags.iter().map(|t| t.name.clone()).collect();
            let description = note.content_md.trim();
            let input = UpsertTaskInput {
                title: override_title.unwrap_or_else(|| note.title.clone()),
                description_md: (!description.is_empty()).then(|| note.content_md.clone()),
                priority: None,
                category_name,
                tags,
                scheduled_date: note.linked_date.clone(),
                due_time: None,
                estimated_minutes: None,
                pinned: false,
                reminder_offsets: Vec::new(),
                reminder_date: None,
                reminder_time: None,
                recurrence: None,
                timezone: None,
            };

            let task_id = write_task(tx, None, &input, Utc::now())?;
            recorder.created(&task_id);

            let mut links: Vec<NoteLinkRef> = note
                .links
                .iter()
                .map(|l| NoteLinkRef {
                    item_type: l.item_type,
                    item_id: l.item_id.clone(),
                })
                .collect();
            links.push(NoteLinkRef {
                item_type: ItemType::Task,
                item_id: task_id.clone(),
            });
            let now = crate::db::now_utc_iso();
            notes_repo::set_links(tx, note_id, &links, &now)?;
            notes_repo::touch(tx, note_id, &now)?;

            repo::detail(tx, &task_id)
        })
    }

    pub fn update_task(&self, id: &str, input: &UpsertTaskInput) -> CoreResult<TaskDetail> {
        self.mutate("Aufgabe geändert", &[id.to_string()], |tx, _| {
            let existing = repo::require_row(tx, id)?;
            write_task(tx, Some(existing), input, Utc::now())?;
            repo::detail(tx, id)
        })
    }

    pub fn complete_task(&self, id: &str) -> CoreResult<CompleteTaskResult> {
        self.complete_task_at(id, Utc::now())
    }

    pub fn complete_task_at(&self, id: &str, now: DateTime<Utc>) -> CoreResult<CompleteTaskResult> {
        self.mutate("Aufgabe erledigt", &[id.to_string()], |tx, recorder| {
            let mut row = repo::require_row(tx, id)?;
            if TaskStatus::parse(&row.status).is_some_and(TaskStatus::is_closed) {
                return Ok(CompleteTaskResult {
                    task: repo::detail_from_row(tx, row)?,
                    next_task: None,
                });
            }
            let next_id = spawn_next_instance(tx, &row, now)?;
            if let Some(next) = &next_id {
                recorder.created(next);
            }
            let old_rule = row.recurrence_rule_id.take();
            row.status = TaskStatus::Done.as_str().to_string();
            row.completed_at = Some(rec::format_utc(now));
            row.updated_at = rec::format_utc(now);
            repo::update_row(tx, &row)?;
            repo::delete_open_reminders(tx, id)?;
            if let Some(rule) = old_rule {
                repo::delete_rule_if_orphan(tx, &rule)?;
            }
            Ok(CompleteTaskResult {
                task: repo::detail(tx, id)?,
                next_task: next_id.map(|n| repo::detail(tx, &n)).transpose()?,
            })
        })
    }

    pub fn reopen_task(&self, id: &str) -> CoreResult<TaskDetail> {
        self.mutate("Aufgabe wieder geöffnet", &[id.to_string()], |tx, _| {
            let mut row = repo::require_row(tx, id)?;
            row.status = TaskStatus::Open.as_str().to_string();
            row.completed_at = None;
            row.updated_at = rec::format_utc(Utc::now());
            repo::update_row(tx, &row)?;
            repo::detail(tx, id)
        })
    }

    /// Archivieren: offene Aufgaben werden als abgebrochen abgelegt, erledigte liegen
    /// bereits im Archiv.
    pub fn archive_task(&self, id: &str) -> CoreResult<TaskDetail> {
        self.mutate("Aufgabe archiviert", &[id.to_string()], |tx, _| {
            let mut row = repo::require_row(tx, id)?;
            if !TaskStatus::parse(&row.status).is_some_and(TaskStatus::is_closed) {
                let now = rec::format_utc(Utc::now());
                row.status = TaskStatus::Canceled.as_str().to_string();
                row.completed_at = Some(now.clone());
                row.updated_at = now;
                repo::update_row(tx, &row)?;
                repo::delete_open_reminders(tx, id)?;
            }
            repo::detail(tx, id)
        })
    }

    pub fn delete_task(&self, id: &str) -> CoreResult<()> {
        self.mutate("Aufgabe gelöscht", &[id.to_string()], |tx, _| {
            let row = repo::require_row(tx, id)?;
            repo::delete_row(tx, id)?;
            if let Some(rule) = row.recurrence_rule_id {
                repo::delete_rule_if_orphan(tx, &rule)?;
            }
            Ok(())
        })
    }

    pub fn duplicate_task(&self, id: &str) -> CoreResult<TaskDetail> {
        self.mutate("Aufgabe dupliziert", &[], |tx, recorder| {
            let detail = clone_task_row(tx, id, None, true, recorder)?;
            Ok(detail)
        })
    }

    /// Legt zusätzliche offene Instanzen derselben Aufgabe für die angegebenen
    /// Kalendertage an (ohne gemeinsame Wiederholungsregel). Die Quelle bleibt unverändert.
    pub fn schedule_task_dates(&self, id: &str, dates: &[String]) -> CoreResult<Vec<TaskDetail>> {
        if dates.is_empty() {
            return Err(CoreError::validation(
                "dates",
                "Mindestens ein Termin erforderlich",
            ));
        }
        let mut cleaned = Vec::new();
        for date in dates {
            let day = rec::parse_day("dates", date.trim())?;
            cleaned.push(day.to_string());
        }
        cleaned.sort();
        cleaned.dedup();

        self.mutate("Termine geplant", &[], |tx, recorder| {
            let source = repo::require_row(tx, id)?;
            let source_date = source.scheduled_date.clone();
            let mut created = Vec::new();
            for date in &cleaned {
                if source_date.as_deref() == Some(date.as_str()) {
                    continue;
                }
                created.push(clone_task_row(
                    tx,
                    id,
                    Some(date.as_str()),
                    false,
                    recorder,
                )?);
            }
            if created.is_empty() {
                return Err(CoreError::validation(
                    "dates",
                    "Keine neuen Termine (bereits vergeben oder identisch mit der Quelle)",
                ));
            }
            Ok(created)
        })
    }

    pub fn set_task_pinned(&self, id: &str, pinned: bool) -> CoreResult<TaskDetail> {
        let label = if pinned {
            "Aufgabe angeheftet"
        } else {
            "Anheftung gelöst"
        };
        self.mutate(label, &[id.to_string()], |tx, _| {
            let mut row = repo::require_row(tx, id)?;
            row.pinned = pinned;
            row.updated_at = rec::format_utc(Utc::now());
            repo::update_row(tx, &row)?;
            repo::detail(tx, id)
        })
    }

    /// Verschiebt die Aufgabe zwischen zwei Nachbarn (`prev_id` steht davor, `next_id`
    /// danach); beide `None` lassen die Position unverändert.
    pub fn reorder_task(
        &self,
        id: &str,
        prev_id: Option<&str>,
        next_id: Option<&str>,
    ) -> CoreResult<()> {
        self.mutate("Reihenfolge geändert", &[id.to_string()], |tx, _| {
            repo::require_row(tx, id)?;
            let order_of = |other: Option<&str>| -> CoreResult<Option<f64>> {
                other
                    .map(|o| repo::require_row(tx, o).map(|r| r.sort_order))
                    .transpose()
            };
            let target = match (order_of(prev_id)?, order_of(next_id)?) {
                (Some(p), Some(n)) => (p + n) / 2.0,
                (Some(p), None) => p + repo::SORT_STEP,
                (None, Some(n)) => n - repo::SORT_STEP,
                (None, None) => return Ok(()),
            };
            repo::set_sort_order(tx, id, target)
        })
    }

    pub fn add_subtask(&self, task_id: &str, title: &str) -> CoreResult<TaskDetail> {
        let title = clean_title(title)?;
        self.mutate(
            "Unteraufgabe hinzugefügt",
            &[task_id.to_string()],
            |tx, _| {
                repo::require_row(tx, task_id)?;
                let now = rec::format_utc(Utc::now());
                repo::insert_subtask(
                    tx,
                    &repo::SubtaskRow {
                        id: new_id(),
                        task_id: task_id.to_string(),
                        title,
                        is_done: false,
                        sort_order: repo::next_subtask_order(tx, task_id)?,
                        completed_at: None,
                        created_at: now.clone(),
                        updated_at: now,
                    },
                )?;
                repo::detail(tx, task_id)
            },
        )
    }

    pub fn update_subtask(
        &self,
        subtask_id: &str,
        title: Option<&str>,
        is_done: Option<bool>,
    ) -> CoreResult<TaskDetail> {
        let task_id = self
            .db
            .read(|c| repo::load_subtask(c, subtask_id))?
            .ok_or_else(|| CoreError::NotFound(format!("Unteraufgabe {subtask_id}")))?
            .task_id;
        let title = title.map(clean_title).transpose()?;
        self.mutate(
            "Unteraufgabe geändert",
            std::slice::from_ref(&task_id),
            |tx, _| {
                let mut sub = repo::load_subtask(tx, subtask_id)?
                    .ok_or_else(|| CoreError::NotFound(format!("Unteraufgabe {subtask_id}")))?;
                let now = rec::format_utc(Utc::now());
                if let Some(title) = title {
                    sub.title = title;
                }
                if let Some(done) = is_done {
                    if done != sub.is_done {
                        sub.is_done = done;
                        sub.completed_at = done.then(|| now.clone());
                    }
                }
                sub.updated_at = now;
                repo::update_subtask(tx, &sub)?;
                repo::detail(tx, &task_id)
            },
        )
    }

    pub fn delete_subtask(&self, subtask_id: &str) -> CoreResult<TaskDetail> {
        let task_id = self
            .db
            .read(|c| repo::load_subtask(c, subtask_id))?
            .ok_or_else(|| CoreError::NotFound(format!("Unteraufgabe {subtask_id}")))?
            .task_id;
        self.mutate(
            "Unteraufgabe gelöscht",
            std::slice::from_ref(&task_id),
            |tx, _| {
                repo::delete_subtask(tx, subtask_id)?;
                repo::detail(tx, &task_id)
            },
        )
    }

    pub fn undo_state(&self) -> UndoState {
        let stack = self.undo_stack();
        UndoState {
            can_undo: stack.undo_label().is_some(),
            can_redo: stack.redo_label().is_some(),
            undo_label: stack.undo_label().map(str::to_string),
            redo_label: stack.redo_label().map(str::to_string),
        }
    }

    pub fn undo(&self) -> CoreResult<Option<UndoOutcome>> {
        let Some(entry) = self.undo_stack().pop_undo() else {
            return Ok(None);
        };
        if let Err(err) = self.db.write(|tx| task_undo::undo_entry(tx, &entry)) {
            self.undo_stack().push_undo(entry);
            return Err(err);
        }
        let outcome = self.outcome(&entry);
        self.undo_stack().push_redo(entry);
        Ok(Some(UndoOutcome {
            state: self.undo_state(),
            ..outcome
        }))
    }

    pub fn redo(&self) -> CoreResult<Option<UndoOutcome>> {
        let Some(entry) = self.undo_stack().pop_redo() else {
            return Ok(None);
        };
        if let Err(err) = self.db.write(|tx| task_undo::redo_entry(tx, &entry)) {
            self.undo_stack().push_redo(entry);
            return Err(err);
        }
        let outcome = self.outcome(&entry);
        self.undo_stack().push_undo(entry);
        Ok(Some(UndoOutcome {
            state: self.undo_state(),
            ..outcome
        }))
    }

    fn outcome(&self, entry: &task_undo::UndoEntry) -> UndoOutcome {
        UndoOutcome {
            label: entry.label.clone(),
            task_ids: entry.task_ids(),
            state: UndoState {
                can_undo: false,
                can_redo: false,
                undo_label: None,
                redo_label: None,
            },
        }
    }
}

pub fn recurrence_input(spec: RecurrenceSpec) -> RecurrenceInput {
    RecurrenceInput {
        spec,
        anchor_mode: AnchorMode::Schedule,
        ends_at: None,
        max_occurrences: None,
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::core::models::{TaskFilter, TaskScope};
    use crate::core::task_models::QuickCaptureCommit;
    use crate::core::task_recurrence::{RecurrenceFrequency, RecurrenceSpec};

    fn core() -> (tempfile::TempDir, AppCore) {
        let dir = tempfile::tempdir().unwrap();
        let core = AppCore::open(dir.path()).unwrap();
        (dir, core)
    }

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, day, hour, minute, 0)
            .unwrap()
    }

    fn input(title: &str) -> UpsertTaskInput {
        UpsertTaskInput {
            title: title.to_string(),
            description_md: None,
            priority: None,
            category_name: None,
            tags: Vec::new(),
            scheduled_date: None,
            due_time: None,
            estimated_minutes: None,
            pinned: false,
            reminder_offsets: Vec::new(),
            reminder_date: None,
            reminder_time: None,
            recurrence: None,
            timezone: None,
        }
    }

    fn weekly_monday() -> RecurrenceInput {
        recurrence_input(RecurrenceSpec {
            frequency: RecurrenceFrequency::Weekly,
            interval: 1,
            by_weekday: vec!["MO".into()],
            by_monthday: None,
        })
    }

    fn open_tasks(core: &AppCore) -> Vec<crate::core::models::TaskSummary> {
        core.list_tasks(&TaskFilter::default()).unwrap()
    }

    #[test]
    fn create_stores_all_fields_with_local_time_converted_to_utc() {
        let (_dir, core) = core();
        let task = core
            .create_task_at(
                &UpsertTaskInput {
                    description_md: Some("Details".into()),
                    priority: Some(3),
                    category_name: Some("Arbeit".into()),
                    tags: vec!["Projekt".into(), "eilig".into()],
                    scheduled_date: Some("2026-12-02".into()),
                    due_time: Some("14:30".into()),
                    estimated_minutes: Some(45),
                    pinned: true,
                    reminder_offsets: vec![10, 60],
                    ..input("  Arzttermin  ")
                },
                at(1, 9, 0),
            )
            .unwrap();
        assert_eq!(task.title, "Arzttermin");
        assert_eq!(task.priority, 3);
        assert_eq!(task.category.as_ref().unwrap().name, "Arbeit");
        assert_eq!(task.tags.len(), 2);
        assert_eq!(task.due_at.as_deref(), Some("2026-12-02T13:30:00.000Z"));
        assert!(!task.due_is_all_day);
        assert!(task.pinned);
        let offsets: Vec<_> = task.reminders.iter().map(|r| r.offset_minutes).collect();
        assert_eq!(offsets, [Some(-60), Some(-10)]);
        assert_eq!(task.reminders[0].trigger_at, "2026-12-02T12:30:00.000Z");
        assert_eq!(task.reminders[1].trigger_at, "2026-12-02T13:20:00.000Z");
    }

    #[test]
    fn validation_errors() {
        let (_dir, core) = core();
        assert!(core.create_task(&input("   ")).is_err());
        let with_time = UpsertTaskInput {
            due_time: Some("10:00".into()),
            ..input("x")
        };
        assert!(core.create_task(&with_time).is_err());
        let bad_priority = UpsertTaskInput {
            priority: Some(4),
            ..input("x")
        };
        assert!(core.create_task(&bad_priority).is_err());
        let reminder_without_date = UpsertTaskInput {
            reminder_offsets: vec![5],
            ..input("x")
        };
        assert!(core.create_task(&reminder_without_date).is_err());
        let reminder_time_without_date = UpsertTaskInput {
            reminder_time: Some("10:00".into()),
            ..input("x")
        };
        assert!(core.create_task(&reminder_time_without_date).is_err());
        let bad_tz = UpsertTaskInput {
            timezone: Some("Mars/Base".into()),
            ..input("x")
        };
        assert!(core.create_task(&bad_tz).is_err());
        assert!(
            open_tasks(&core).is_empty(),
            "fehlgeschlagene Anlagen hinterlassen nichts"
        );
        assert!(matches!(core.get_task("nope"), Err(CoreError::NotFound(_))));
    }

    #[test]
    fn create_task_from_note_links_and_inherits_metadata() {
        use crate::core::models::{CategoryInput, ItemType, NoteCreateInput};

        let (_dir, core) = core();
        let cat = core
            .upsert_category(&CategoryInput {
                name: "Privat".into(),
                ..Default::default()
            })
            .unwrap();
        let note = core
            .create_note(&NoteCreateInput {
                title: "Einkaufsliste".into(),
                content_md: Some("- Milch\n- Brot".into()),
                category_id: Some(cat.id),
                tags: Some(vec!["einkauf".into()]),
                linked_date: Some("2026-12-03".into()),
                ..Default::default()
            })
            .unwrap();

        let task = core.create_task_from_note(&note.id, None).unwrap();
        assert_eq!(task.title, "Einkaufsliste");
        assert_eq!(task.description_md, "- Milch\n- Brot");
        assert_eq!(
            task.category.as_ref().map(|c| c.name.as_str()),
            Some("Privat")
        );
        assert_eq!(
            task.tags
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>(),
            ["einkauf"]
        );
        assert_eq!(task.scheduled_date.as_deref(), Some("2026-12-03"));

        let linked = core.list_linked_notes(ItemType::Task, &task.id).unwrap();
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].id, note.id);

        let refreshed = core.get_note(&note.id).unwrap();
        assert!(refreshed
            .links
            .iter()
            .any(|l| { l.item_type == ItemType::Task && l.item_id == task.id }));

        let renamed = core
            .create_task_from_note(&note.id, Some("  Milch holen  "))
            .unwrap();
        assert_eq!(renamed.title, "Milch holen");
        assert_eq!(core.get_note(&note.id).unwrap().links.len(), 2);

        assert!(matches!(
            core.create_task_from_note("kein-uuid", None),
            Err(CoreError::Validation { .. })
        ));
        assert!(matches!(
            core.create_task_from_note(&crate::db::new_id(), None),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn absolute_reminder_without_due_date() {
        let (_dir, core) = core();
        let task = core
            .create_task_at(
                &UpsertTaskInput {
                    reminder_date: Some("2026-12-10".into()),
                    reminder_time: Some("18:30".into()),
                    timezone: Some("Europe/Berlin".into()),
                    ..input("Anrufen")
                },
                at(3, 9, 0),
            )
            .unwrap();
        assert!(task.scheduled_date.is_none());
        assert_eq!(task.reminders.len(), 1);
        assert_eq!(task.reminders[0].offset_minutes, None);
        assert_eq!(task.reminders[0].trigger_at, "2026-12-10T17:30:00.000Z");
    }

    #[test]
    fn schedule_task_dates_creates_extra_instances() {
        let (_dir, core) = core();
        let source = core
            .create_task(&UpsertTaskInput {
                scheduled_date: Some("2026-12-03".into()),
                tags: vec!["arbeit".into()],
                ..input("Bericht")
            })
            .unwrap();
        let created = core
            .schedule_task_dates(
                &source.id,
                &[
                    "2026-12-05".into(),
                    "2026-12-03".into(),
                    "2026-12-08".into(),
                ],
            )
            .unwrap();
        assert_eq!(created.len(), 2);
        let mut dates: Vec<_> = created
            .iter()
            .map(|t| t.scheduled_date.clone().unwrap())
            .collect();
        dates.sort();
        assert_eq!(dates, ["2026-12-05", "2026-12-08"]);
        assert!(created.iter().all(|t| t.recurrence.is_none()));
        assert!(created.iter().all(|t| t.title == "Bericht"));
        assert_eq!(open_tasks(&core).len(), 3);
    }

    #[test]
    fn update_replaces_tags_reminders_and_drops_unused_rule() {
        let (_dir, core) = core();
        let created = core
            .create_task_at(
                &UpsertTaskInput {
                    tags: vec!["a".into()],
                    scheduled_date: Some("2026-12-07".into()),
                    reminder_offsets: vec![15],
                    recurrence: Some(weekly_monday()),
                    ..input("Wochenplanung")
                },
                at(1, 9, 0),
            )
            .unwrap();
        assert!(created.recurrence.is_some());
        let updated = core
            .update_task(
                &created.id,
                &UpsertTaskInput {
                    tags: vec!["b".into()],
                    ..input("Neu")
                },
            )
            .unwrap();
        assert_eq!(updated.title, "Neu");
        assert_eq!(updated.tags.len(), 1);
        assert_eq!(updated.tags[0].name, "b");
        assert!(updated.reminders.is_empty());
        assert!(updated.recurrence.is_none());
        let rules: i64 = core
            .db
            .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM recurrence_rules", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(rules, 0);
    }

    #[test]
    fn recurrence_without_date_starts_on_first_matching_day() {
        let (_dir, core) = core();
        let task = core
            .create_task(&UpsertTaskInput {
                recurrence: Some(weekly_monday()),
                ..input("Montags")
            })
            .unwrap();
        let date = task.scheduled_date.unwrap();
        let day = rec::parse_day("d", &date).unwrap();
        assert_eq!(chrono::Datelike::weekday(&day), chrono::Weekday::Mon);
    }

    #[test]
    fn completing_plain_task_archives_it() {
        let (_dir, core) = core();
        let task = core.create_task(&input("Einmalig")).unwrap();
        let result = core.complete_task_at(&task.id, at(1, 9, 0)).unwrap();
        assert_eq!(result.task.status, TaskStatus::Done);
        assert!(result.task.completed_at.is_some());
        assert!(result.next_task.is_none());
        assert!(open_tasks(&core).is_empty());
        let closed = core
            .list_tasks(&TaskFilter {
                scope: TaskScope::Closed,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(closed.len(), 1);

        let again = core.complete_task_at(&task.id, at(2, 9, 0)).unwrap();
        assert_eq!(
            again.task.completed_at, result.task.completed_at,
            "idempotent"
        );

        let reopened = core.reopen_task(&task.id).unwrap();
        assert_eq!(reopened.status, TaskStatus::Open);
        assert!(reopened.completed_at.is_none());
    }

    #[test]
    fn completing_recurring_task_creates_next_instance_and_undo_redo_roundtrip() {
        let (_dir, core) = core();
        let task = core
            .create_task_at(
                &UpsertTaskInput {
                    scheduled_date: Some("2026-12-07".into()),
                    due_time: Some("08:00".into()),
                    tags: vec!["plan".into()],
                    reminder_offsets: vec![15],
                    recurrence: Some(weekly_monday()),
                    ..input("Wochenplanung")
                },
                at(1, 9, 0),
            )
            .unwrap();
        core.add_subtask(&task.id, "Kalender prüfen").unwrap();
        let detail = core.get_task(&task.id).unwrap();
        core.update_subtask(&detail.subtasks[0].id, None, Some(true))
            .unwrap();

        let result = core.complete_task_at(&task.id, at(7, 8, 30)).unwrap();
        let next = result.next_task.expect("nächste Instanz");
        assert_eq!(result.task.status, TaskStatus::Done);
        assert!(
            result.task.recurrence.is_none(),
            "erledigte Instanz löst sich von der Serie"
        );
        assert_eq!(next.scheduled_date.as_deref(), Some("2026-12-14"));
        assert_eq!(next.due_at.as_deref(), Some("2026-12-14T07:00:00.000Z"));
        assert_eq!(next.status, TaskStatus::Open);
        assert_eq!(next.tags[0].name, "plan");
        assert_eq!(next.subtasks.len(), 1);
        assert!(!next.subtasks[0].is_done, "Unteraufgaben starten neu");
        assert_eq!(next.reminders[0].trigger_at, "2026-12-14T06:45:00.000Z");
        assert_eq!(next.recurrence.as_ref().unwrap().occurrence_count, 1);
        assert_eq!(open_tasks(&core).len(), 1);

        let undone = core.undo().unwrap().unwrap();
        assert_eq!(undone.label, "Aufgabe erledigt");
        assert!(undone.state.can_redo);
        let restored = core.get_task(&task.id).unwrap();
        assert_eq!(restored.status, TaskStatus::Open);
        assert!(restored.recurrence.is_some());
        assert_eq!(restored.recurrence.as_ref().unwrap().occurrence_count, 0);
        assert!(restored.subtasks[0].is_done);
        assert!(
            core.get_task(&next.id).is_err(),
            "Folgeinstanz verschwindet"
        );
        assert_eq!(restored.reminders.len(), 1);

        let redone = core.redo().unwrap().unwrap();
        assert!(redone.task_ids.contains(&next.id));
        assert_eq!(core.get_task(&task.id).unwrap().status, TaskStatus::Done);
        assert_eq!(core.get_task(&next.id).unwrap().due_at, next.due_at);
        assert!(core.redo().unwrap().is_none());
    }

    #[test]
    fn overdue_series_skips_to_the_future_and_completion_anchor_uses_today() {
        let (_dir, core) = core();
        let daily = RecurrenceInput {
            anchor_mode: AnchorMode::Schedule,
            ..recurrence_input(RecurrenceSpec::simple(RecurrenceFrequency::Daily))
        };
        let overdue = core
            .create_task_at(
                &UpsertTaskInput {
                    scheduled_date: Some("2026-11-20".into()),
                    recurrence: Some(daily.clone()),
                    ..input("Überfällig täglich")
                },
                at(1, 9, 0),
            )
            .unwrap();
        let next = core
            .complete_task_at(&overdue.id, at(1, 9, 0))
            .unwrap()
            .next_task
            .unwrap();
        assert_eq!(next.scheduled_date.as_deref(), Some("2026-12-02"));

        let by_completion = core
            .create_task_at(
                &UpsertTaskInput {
                    scheduled_date: Some("2026-11-20".into()),
                    recurrence: Some(RecurrenceInput {
                        spec: RecurrenceSpec {
                            interval: 3,
                            ..RecurrenceSpec::simple(RecurrenceFrequency::Daily)
                        },
                        anchor_mode: AnchorMode::Completion,
                        ..daily
                    }),
                    ..input("Pflanzen gießen")
                },
                at(1, 9, 0),
            )
            .unwrap();
        let next = core
            .complete_task_at(&by_completion.id, at(1, 9, 0))
            .unwrap()
            .next_task
            .unwrap();
        assert_eq!(next.scheduled_date.as_deref(), Some("2026-12-04"));
    }

    #[test]
    fn series_stops_at_max_occurrences_and_end_date() {
        let (_dir, core) = core();
        let limited = core
            .create_task_at(
                &UpsertTaskInput {
                    scheduled_date: Some("2026-12-01".into()),
                    recurrence: Some(RecurrenceInput {
                        max_occurrences: Some(2),
                        ..recurrence_input(RecurrenceSpec::simple(RecurrenceFrequency::Daily))
                    }),
                    ..input("Zweimal")
                },
                at(1, 9, 0),
            )
            .unwrap();
        let second = core
            .complete_task_at(&limited.id, at(1, 9, 0))
            .unwrap()
            .next_task
            .unwrap();
        assert!(core
            .complete_task_at(&second.id, at(2, 9, 0))
            .unwrap()
            .next_task
            .is_none());
        let rules: i64 = core
            .db
            .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM recurrence_rules", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(rules, 0, "beendete Serie räumt ihre Regel auf");

        let ending = core
            .create_task_at(
                &UpsertTaskInput {
                    scheduled_date: Some("2026-12-01".into()),
                    recurrence: Some(RecurrenceInput {
                        ends_at: Some("2026-12-02T12:00:00.000Z".into()),
                        ..recurrence_input(RecurrenceSpec::simple(RecurrenceFrequency::Daily))
                    }),
                    ..input("Bis morgen")
                },
                at(1, 9, 0),
            )
            .unwrap();
        let next = core
            .complete_task_at(&ending.id, at(1, 9, 0))
            .unwrap()
            .next_task
            .unwrap();
        assert!(core
            .complete_task_at(&next.id, at(2, 9, 0))
            .unwrap()
            .next_task
            .is_none());
    }

    #[test]
    fn completing_hourly_task_rolls_forward_by_hour() {
        let (_dir, core) = core();
        let task = core
            .create_task_at(
                &UpsertTaskInput {
                    scheduled_date: Some("2026-12-01".into()),
                    due_time: Some("10:00".into()),
                    recurrence: Some(recurrence_input(RecurrenceSpec::simple(
                        RecurrenceFrequency::Hourly,
                    ))),
                    ..input("Stündlich")
                },
                at(1, 9, 0),
            )
            .unwrap();
        assert_eq!(
            task.recurrence.as_ref().unwrap().spec.frequency,
            RecurrenceFrequency::Hourly
        );
        assert_eq!(
            task.recurrence.as_ref().unwrap().rrule_text,
            "FREQ=HOURLY;INTERVAL=1"
        );

        // `at` ist UTC: 09:05Z = 10:05 Berlin, knapp nach der Fälligkeit 10:00.
        let result = core.complete_task_at(&task.id, at(1, 9, 5)).unwrap();
        let next = result.next_task.expect("nächste stündliche Instanz");
        assert_eq!(next.scheduled_date.as_deref(), Some("2026-12-01"));
        // 10:00 Europe/Berlin → 09:00Z; +1h → 10:00Z
        assert_eq!(next.due_at.as_deref(), Some("2026-12-01T10:00:00.000Z"));
        assert!(!next.due_is_all_day);

        let every_2 = core
            .create_task_at(
                &UpsertTaskInput {
                    scheduled_date: Some("2026-12-01".into()),
                    due_time: Some("23:00".into()),
                    recurrence: Some(recurrence_input(RecurrenceSpec {
                        frequency: RecurrenceFrequency::Hourly,
                        interval: 2,
                        by_weekday: vec![],
                        by_monthday: None,
                    })),
                    ..input("Alle 2 Stunden")
                },
                at(1, 9, 0),
            )
            .unwrap();
        // 22:10Z = 23:10 Berlin, knapp nach 23:00.
        let crossed = core
            .complete_task_at(&every_2.id, at(1, 22, 10))
            .unwrap()
            .next_task
            .unwrap();
        assert_eq!(crossed.scheduled_date.as_deref(), Some("2026-12-02"));
        // 23:00 Berlin = 22:00Z; +2h → 00:00Z am 2.
        assert_eq!(crossed.due_at.as_deref(), Some("2026-12-02T00:00:00.000Z"));
    }

    #[test]
    fn delete_undo_redo_restores_everything() {
        let (_dir, core) = core();
        let task = core
            .create_task_at(
                &UpsertTaskInput {
                    tags: vec!["x".into()],
                    scheduled_date: Some("2026-12-05".into()),
                    reminder_offsets: vec![30],
                    recurrence: Some(recurrence_input(RecurrenceSpec::simple(
                        RecurrenceFrequency::Weekly,
                    ))),
                    ..input("Löschen")
                },
                at(1, 9, 0),
            )
            .unwrap();
        core.add_subtask(&task.id, "Schritt").unwrap();
        let before = core.get_task(&task.id).unwrap();

        core.delete_task(&task.id).unwrap();
        assert!(core.get_task(&task.id).is_err());
        let orphan_rules: i64 = core
            .db
            .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM recurrence_rules", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(orphan_rules, 0);

        core.undo().unwrap().unwrap();
        let mut after = core.get_task(&task.id).unwrap();
        after.updated_at = before.updated_at.clone();
        assert_eq!(after, before);

        core.redo().unwrap().unwrap();
        assert!(core.get_task(&task.id).is_err());

        core.undo().unwrap().unwrap();
        core.update_task(&task.id, &input("Anders")).unwrap();
        assert!(!core.undo_state().can_redo, "neue Aktion verwirft Redo");
        core.undo().unwrap().unwrap();
        assert_eq!(core.get_task(&task.id).unwrap().title, "Löschen");
        core.undo().unwrap().unwrap();
        core.undo().unwrap().unwrap();
        assert!(core.get_task(&task.id).is_err(), "Anlegen rückgängig");
        assert!(!core.undo_state().can_undo);
        assert!(core.undo().unwrap().is_none());
    }

    #[test]
    fn subtasks_pin_reorder_duplicate_and_archive() {
        let (_dir, core) = core();
        let a = core.create_task(&input("A")).unwrap();
        let b = core.create_task(&input("B")).unwrap();
        let c = core.create_task(&input("C")).unwrap();

        let with_sub = core.add_subtask(&a.id, "eins").unwrap();
        let with_sub = core.add_subtask(&with_sub.id, "zwei").unwrap();
        assert_eq!(with_sub.subtasks.len(), 2);
        let toggled = core
            .update_subtask(&with_sub.subtasks[0].id, None, Some(true))
            .unwrap();
        assert!(toggled.subtasks[0].completed_at.is_some());
        let renamed = core
            .update_subtask(&with_sub.subtasks[1].id, Some("zwei!"), None)
            .unwrap();
        assert_eq!(renamed.subtasks[1].title, "zwei!");
        let listed = open_tasks(&core)
            .into_iter()
            .find(|t| t.id == a.id)
            .unwrap();
        assert_eq!((listed.subtasks_done, listed.subtasks_total), (1, 2));
        let removed = core.delete_subtask(&with_sub.subtasks[0].id).unwrap();
        assert_eq!(removed.subtasks.len(), 1);
        assert!(core.add_subtask(&a.id, " ").is_err());

        let manual = |core: &AppCore| {
            core.list_tasks(&TaskFilter {
                sort: Some(crate::core::models::TaskSort::Manual),
                ..Default::default()
            })
            .unwrap()
            .into_iter()
            .map(|t| t.title)
            .collect::<Vec<_>>()
        };
        assert_eq!(manual(&core), ["A", "B", "C"]);
        core.reorder_task(&c.id, None, Some(&a.id)).unwrap();
        assert_eq!(manual(&core), ["C", "A", "B"]);
        core.reorder_task(&c.id, Some(&a.id), Some(&b.id)).unwrap();
        assert_eq!(manual(&core), ["A", "C", "B"]);
        core.reorder_task(&a.id, Some(&b.id), None).unwrap();
        assert_eq!(manual(&core), ["C", "B", "A"]);
        core.undo().unwrap();
        assert_eq!(manual(&core), ["A", "C", "B"]);

        core.set_task_pinned(&b.id, true).unwrap();
        assert_eq!(manual(&core)[0], "B");

        let copy = core.duplicate_task(&a.id).unwrap();
        assert_ne!(copy.id, a.id);
        assert_eq!(copy.subtasks.len(), 1);
        assert_ne!(copy.subtasks[0].id, with_sub.subtasks[1].id);
        let titles = manual(&core);
        let pos = |t: &str| titles.iter().position(|x| x == t).unwrap();
        assert_eq!(titles.iter().filter(|t| *t == "A").count(), 2);
        assert!(pos("A") < titles.len());

        let archived = core.archive_task(&a.id).unwrap();
        assert_eq!(archived.status, TaskStatus::Canceled);
        assert!(archived.completed_at.is_some());
        assert_eq!(open_tasks(&core).len(), 3);
    }

    fn commit(raw: &str) -> QuickCaptureCommit {
        QuickCaptureCommit {
            raw: raw.to_string(),
            now_iso: "2026-12-01T10:00:00+01:00".to_string(),
            timezone: "Europe/Berlin".to_string(),
            dismissed: Vec::new(),
            target_id: None,
            type_override: None,
        }
    }

    #[test]
    fn quick_capture_creates_tasks_events_and_notes() {
        let (_dir, core) = core();
        let n = core
            .submit_quick_input(&commit("Internetrechnung bezahlen"))
            .unwrap();
        assert_eq!(n.item_type, ItemType::Note);

        let t = core
            .submit_quick_input(&commit(
                "Aufgabe: Softwareprojekt weiterentwickeln #Projekt !hoch",
            ))
            .unwrap();
        let task = core.get_task(&t.id).unwrap();
        assert_eq!(task.title, "Softwareprojekt weiterentwickeln");
        assert_eq!(task.priority, 3);
        assert_eq!(task.tags[0].name, "projekt");

        let with_note = core
            .submit_quick_input(&commit(
                "Aufgabe: Release planen // Ablauf und Checkliste sammeln",
            ))
            .unwrap();
        let task = core.get_task(&with_note.id).unwrap();
        assert_eq!(task.title, "Release planen");
        assert_eq!(task.description_md, "Ablauf und Checkliste sammeln");

        let t = core
            .submit_quick_input(&commit("Jeden Montag 8 Uhr Wochenplanung"))
            .unwrap();
        let task = core.get_task(&t.id).unwrap();
        assert_eq!(task.scheduled_date.as_deref(), Some("2026-12-07"));
        assert_eq!(task.due_at.as_deref(), Some("2026-12-07T07:00:00.000Z"));
        assert_eq!(
            task.recurrence.unwrap().rrule_text,
            "FREQ=WEEKLY;INTERVAL=1;BYDAY=MO"
        );

        let t = core
            .submit_quick_input(&commit("In 30 Minuten E-Mails überprüfen"))
            .unwrap();
        let task = core.get_task(&t.id).unwrap();
        assert_eq!(task.title, "E-Mails überprüfen");
        assert_eq!(task.due_at.as_deref(), Some("2026-12-01T09:30:00.000Z"));

        let e = core
            .submit_quick_input(&commit("Termin: Zahnarzt morgen 14:30-15:15 @Privat"))
            .unwrap();
        assert_eq!(e.item_type, ItemType::Event);
        let (start, end, all_day): (String, String, bool) = core
            .db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT start_at, end_at, is_all_day FROM events WHERE id = ?1",
                    [&e.id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?)
            })
            .unwrap();
        assert_eq!(start, "2026-12-02T13:30:00.000Z");
        assert_eq!(end, "2026-12-02T14:15:00.000Z");
        assert!(!all_day);

        let n = core
            .submit_quick_input(&commit("Notiz: Idee für ein neues Musikvideo"))
            .unwrap();
        assert_eq!(n.item_type, ItemType::Note);
        let hits = core
            .search_global("Musikvideo", &Default::default())
            .unwrap();
        assert_eq!(hits.len(), 1);

        assert!(core.submit_quick_input(&commit("   ")).is_err());
    }

    #[test]
    fn quick_capture_type_override_saves_chosen_type() {
        let (_dir, core) = core();
        let mut as_note = commit("Rammstein Zwitter hat kein Video");
        as_note.type_override = Some(ItemType::Note);
        let n = core.submit_quick_input(&as_note).unwrap();
        assert_eq!(n.item_type, ItemType::Note);
        assert_eq!(n.title, "Rammstein Zwitter hat kein Video");

        let mut as_task = commit("Rammstein Zwitter hat kein Video");
        as_task.type_override = Some(ItemType::Task);
        let t = core.submit_quick_input(&as_task).unwrap();
        assert_eq!(t.item_type, ItemType::Task);
        let task = core.get_task(&t.id).unwrap();
        assert_eq!(task.title, "Rammstein Zwitter hat kein Video");
        assert!(task.scheduled_date.is_none());
    }

    #[test]
    fn quick_capture_edit_keeps_untouched_fields() {
        let (_dir, core) = core();
        let created = core
            .create_task_at(
                &UpsertTaskInput {
                    description_md: Some("Notizen".into()),
                    priority: Some(1),
                    category_name: Some("Arbeit".into()),
                    tags: vec!["alt".into()],
                    scheduled_date: Some("2026-12-02".into()),
                    due_time: Some("14:30".into()),
                    estimated_minutes: Some(30),
                    pinned: true,
                    reminder_offsets: vec![15],
                    recurrence: Some(weekly_monday()),
                    ..input("Bericht")
                },
                at(1, 9, 0),
            )
            .unwrap();
        let line = core.task_input_line(&created.id, "Europe/Berlin").unwrap();
        assert_eq!(
            line,
            "2026-12-02 14:30 jeden Montag Bericht @Arbeit #alt !niedrig"
        );

        let edited = format!("{line} #neu");
        let mut c = commit(&edited);
        c.target_id = Some(created.id.clone());
        core.submit_quick_input(&c).unwrap();
        let task = core.get_task(&created.id).unwrap();
        assert_eq!(task.title, "Bericht");
        assert_eq!(task.description_md, "Notizen");
        assert_eq!(task.estimated_minutes, Some(30));
        assert!(task.pinned);
        assert_eq!(task.priority, 1);
        assert_eq!(task.tags.len(), 2);
        assert_eq!(task.due_at.as_deref(), Some("2026-12-02T13:30:00.000Z"));
        assert_eq!(task.reminders.len(), 1, "Erinnerung bleibt erhalten");
        assert!(task.recurrence.is_some());

        let mut c = commit("Bericht fertig");
        c.target_id = Some(created.id.clone());
        core.submit_quick_input(&c).unwrap();
        let task = core.get_task(&created.id).unwrap();
        assert_eq!(task.title, "Bericht fertig");
        assert!(task.scheduled_date.is_none() && task.recurrence.is_none());
        assert!(task.category.is_none() && task.tags.is_empty());
        assert_eq!(task.description_md, "Notizen");

        let mut c = commit("Bericht fertig // Finale Notiz");
        c.target_id = Some(created.id.clone());
        core.submit_quick_input(&c).unwrap();
        let task = core.get_task(&created.id).unwrap();
        assert_eq!(task.description_md, "Finale Notiz");
    }
}
