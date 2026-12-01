//! Integrationstests für Termine, Serien, Erinnerungen und ICS (gegen eine echte SQLite-DB).

use chrono::{DateTime, Duration, Utc};
use rusqlite::params;

use super::events_service::{iso, EventScope, UpsertEventInput};
use super::ics_service::IcsDuplicates;
use super::models::{EventStatus, ItemType};
use super::reminders_service::{self, ReminderStatus};
use super::AppCore;
use crate::db::{new_id, now_utc_iso};

fn open() -> (tempfile::TempDir, AppCore) {
    let dir = tempfile::tempdir().unwrap();
    let core = AppCore::open(dir.path()).unwrap();
    (dir, core)
}

fn input(title: &str, start: &str, end: &str) -> UpsertEventInput {
    UpsertEventInput {
        title: title.into(),
        description_md: String::new(),
        location: String::new(),
        category_id: None,
        color: None,
        start_at: start.into(),
        end_at: end.into(),
        is_all_day: false,
        timezone: "Europe/Berlin".into(),
        status: None,
        reminder_minutes: None,
        recurrence_rrule: None,
        tags: None,
    }
}

fn starts(core: &AppCore, from: &str, to: &str) -> Vec<String> {
    core.list_events_in_range(from, to)
        .unwrap()
        .into_iter()
        .map(|e| e.start_at)
        .collect()
}

/// Montag 09:00 Berlin, Serie beginnt vor der Zeitumstellung am 29.03.2026.
fn weekly_berlin(core: &AppCore) -> String {
    let mut i = input(
        "Stand-up",
        "2026-03-23T08:00:00.000Z",
        "2026-03-23T08:30:00.000Z",
    );
    i.recurrence_rrule = Some("FREQ=WEEKLY;BYDAY=MO".into());
    core.create_event(&i).unwrap().id
}

#[test]
fn single_event_crud_and_validation() {
    let (_d, core) = open();
    let mut i = input(
        "Zahnarzt",
        "2026-06-10T14:30:00.000Z",
        "2026-06-10T15:30:00.000Z",
    );
    i.location = "  Praxis ".into();
    i.color = Some("#3b82f6".into());
    let created = core.create_event(&i).unwrap();
    assert_eq!(created.location, "Praxis");
    assert_eq!(created.color.as_deref(), Some("#3B82F6"));

    assert_eq!(
        starts(
            &core,
            "2026-06-10T00:00:00.000Z",
            "2026-06-11T00:00:00.000Z"
        )
        .len(),
        1
    );
    assert!(starts(
        &core,
        "2026-06-11T00:00:00.000Z",
        "2026-06-12T00:00:00.000Z"
    )
    .is_empty());

    i.title = "Zahnarzt (neu)".into();
    let updated = core
        .update_event(&created.id, &i, EventScope::All, None)
        .unwrap();
    assert_eq!(updated.title, "Zahnarzt (neu)");

    core.delete_event(&created.id, EventScope::All, None)
        .unwrap();
    assert!(core.get_event(&created.id).is_err());

    let mut bad = i.clone();
    bad.end_at = "2026-06-10T13:00:00.000Z".into();
    assert!(core.create_event(&bad).is_err());
    bad = i.clone();
    bad.color = Some("rot".into());
    assert!(core.create_event(&bad).is_err());
    bad = i.clone();
    bad.timezone = "Mars/Olympus".into();
    assert!(core.create_event(&bad).is_err());
    bad = i.clone();
    bad.recurrence_rrule = Some("FREQ=SOMETIMES".into());
    assert!(core.create_event(&bad).is_err());
}

#[test]
fn weekly_series_keeps_wall_time_across_dst() {
    let (_d, core) = open();
    weekly_berlin(&core);
    let got = starts(
        &core,
        "2026-03-22T00:00:00.000Z",
        "2026-04-13T00:00:00.000Z",
    );
    assert_eq!(
        got,
        [
            "2026-03-23T08:00:00.000Z",
            "2026-03-30T07:00:00.000Z",
            "2026-04-06T07:00:00.000Z"
        ]
    );
    let events = core
        .list_events_in_range("2026-03-22T00:00:00.000Z", "2026-04-13T00:00:00.000Z")
        .unwrap();
    assert!(events.iter().all(|e| e.is_recurring && !e.is_exception));
}

#[test]
fn edit_single_instance_creates_override() {
    let (_d, core) = open();
    let id = weekly_berlin(&core);
    let slot = "2026-03-30T07:00:00.000Z";
    let i = input(
        "Stand-up (später)",
        "2026-03-30T09:00:00.000Z",
        "2026-03-30T09:30:00.000Z",
    );
    let over = core
        .update_event(&id, &i, EventScope::This, Some(slot))
        .unwrap();
    assert_eq!(over.series_id.as_deref(), Some(id.as_str()));
    assert_eq!(over.original_start_at.as_deref(), Some(slot));

    let list = core
        .list_events_in_range("2026-03-22T00:00:00.000Z", "2026-04-13T00:00:00.000Z")
        .unwrap();
    let starts: Vec<_> = list.iter().map(|e| e.start_at.as_str()).collect();
    assert_eq!(
        starts,
        [
            "2026-03-23T08:00:00.000Z",
            "2026-03-30T09:00:00.000Z",
            "2026-04-06T07:00:00.000Z"
        ]
    );
    let moved = &list[1];
    assert!(moved.is_exception && !moved.is_recurring);
    assert_eq!(moved.title, "Stand-up (später)");
    assert_eq!(
        moved.recurrence_rrule.as_deref(),
        Some("FREQ=WEEKLY;BYDAY=MO")
    );

    let bogus = core.update_event(&id, &i, EventScope::This, Some("2026-03-31T07:00:00.000Z"));
    assert!(bogus.is_err());
    let missing = core.update_event(&id, &i, EventScope::This, None);
    assert!(missing.is_err());
}

#[test]
fn delete_instance_scopes() {
    let (_d, core) = open();
    let id = weekly_berlin(&core);
    core.delete_event(&id, EventScope::This, Some("2026-03-30T07:00:00.000Z"))
        .unwrap();
    assert_eq!(
        starts(
            &core,
            "2026-03-22T00:00:00.000Z",
            "2026-04-13T00:00:00.000Z"
        ),
        ["2026-03-23T08:00:00.000Z", "2026-04-06T07:00:00.000Z"]
    );

    let i = input("x", "2026-04-06T09:00:00.000Z", "2026-04-06T09:30:00.000Z");
    let over = core
        .update_event(&id, &i, EventScope::This, Some("2026-04-06T07:00:00.000Z"))
        .unwrap();
    core.delete_event(&over.id, EventScope::This, None).unwrap();
    assert_eq!(
        starts(
            &core,
            "2026-03-22T00:00:00.000Z",
            "2026-04-13T00:00:00.000Z"
        ),
        ["2026-03-23T08:00:00.000Z"],
        "gelöschte Einzelinstanz bleibt als Ausnahme gesperrt"
    );

    core.delete_event(&id, EventScope::All, None).unwrap();
    assert!(starts(
        &core,
        "2026-03-01T00:00:00.000Z",
        "2026-12-01T00:00:00.000Z"
    )
    .is_empty());
    let (rules, events): (i64, i64) = core
        .db
        .read(|c| {
            Ok((
                c.query_row("SELECT count(*) FROM recurrence_rules", [], |r| r.get(0))?,
                c.query_row("SELECT count(*) FROM events", [], |r| r.get(0))?,
            ))
        })
        .unwrap();
    assert_eq!(
        (rules, events),
        (0, 0),
        "Regel und Einzelinstanzen werden mitgelöscht"
    );
}

#[test]
fn editing_whole_series_shifts_wall_clock_and_overrides() {
    let (_d, core) = open();
    let id = weekly_berlin(&core);
    let over_input = input(
        "Sonder",
        "2026-04-06T12:00:00.000Z",
        "2026-04-06T12:30:00.000Z",
    );
    core.update_event(
        &id,
        &over_input,
        EventScope::This,
        Some("2026-04-06T07:00:00.000Z"),
    )
    .unwrap();

    // Instanz nach der Umstellung (09:00 Berlin = 07:00Z) um eine Stunde nach hinten ziehen.
    let i = input(
        "Stand-up",
        "2026-03-30T08:00:00.000Z",
        "2026-03-30T08:30:00.000Z",
    );
    core.update_event(&id, &i, EventScope::All, Some("2026-03-30T07:00:00.000Z"))
        .unwrap();

    let list = core
        .list_events_in_range("2026-03-22T00:00:00.000Z", "2026-04-20T00:00:00.000Z")
        .unwrap();
    let starts: Vec<_> = list.iter().map(|e| e.start_at.as_str()).collect();
    assert_eq!(
        starts,
        [
            "2026-03-23T09:00:00.000Z",
            "2026-03-30T08:00:00.000Z",
            "2026-04-06T12:00:00.000Z",
            "2026-04-13T08:00:00.000Z"
        ],
        "Serie wandert um eine Wandzeit-Stunde (10:00 Berlin), die Einzelinstanz behält ihre Zeit"
    );
    let over = list.iter().find(|e| e.is_exception).unwrap();
    assert_eq!(
        over.original_start_at.as_deref(),
        Some("2026-04-06T08:00:00.000Z")
    );
}

#[test]
fn all_day_series_stays_on_local_midnight() {
    let (_d, core) = open();
    let mut i = input(
        "Müll",
        "2026-03-27T23:00:00.000Z",
        "2026-03-28T23:00:00.000Z",
    );
    i.is_all_day = true;
    i.recurrence_rrule = Some("FREQ=DAILY;COUNT=3".into());
    core.create_event(&i).unwrap();
    assert_eq!(
        starts(
            &core,
            "2026-03-27T00:00:00.000Z",
            "2026-04-05T00:00:00.000Z"
        ),
        [
            "2026-03-27T23:00:00.000Z",
            "2026-03-28T23:00:00.000Z",
            "2026-03-29T22:00:00.000Z"
        ]
    );
}

#[test]
fn removing_recurrence_turns_series_into_single_event() {
    let (_d, core) = open();
    let id = weekly_berlin(&core);
    let mut i = input(
        "Stand-up",
        "2026-03-23T08:00:00.000Z",
        "2026-03-23T08:30:00.000Z",
    );
    i.recurrence_rrule = Some(String::new());
    let updated = core.update_event(&id, &i, EventScope::All, None).unwrap();
    assert!(updated.recurrence_rrule.is_none());
    assert_eq!(
        starts(
            &core,
            "2026-03-01T00:00:00.000Z",
            "2026-05-01T00:00:00.000Z"
        )
        .len(),
        1
    );
}

// ---------------------------------------------------------------------------
// Erinnerungen
// ---------------------------------------------------------------------------

fn future(minutes: i64) -> String {
    iso(Utc::now() + Duration::minutes(minutes))
}

#[test]
fn event_reminder_fires_once_and_is_listed_pending() {
    let (_d, core) = open();
    let mut i = input("Meeting", &future(120), &future(150));
    i.reminder_minutes = Some(30);
    let ev = core.create_event(&i).unwrap();

    let pending = core.list_pending_reminders(10).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].item_type, ItemType::Event);
    assert_eq!(pending[0].item_id, ev.id);
    assert_eq!(pending[0].title, "Meeting");
    assert_eq!(pending[0].offset_minutes, Some(-30));
    assert_eq!(pending[0].item_at.as_deref(), Some(ev.start_at.as_str()));

    assert!(core
        .fire_due_reminders_at(Utc::now() + Duration::minutes(60))
        .unwrap()
        .is_empty());
    let fired = core
        .fire_due_reminders_at(Utc::now() + Duration::minutes(95))
        .unwrap();
    assert_eq!(fired.len(), 1);
    assert!(core
        .fire_due_reminders_at(Utc::now() + Duration::minutes(96))
        .unwrap()
        .is_empty());
    assert!(core.list_pending_reminders(10).unwrap().is_empty());
}

#[test]
fn reminder_is_dropped_when_event_moves_into_the_past_or_is_canceled() {
    let (_d, core) = open();
    let mut i = input("Meeting", &future(120), &future(150));
    i.reminder_minutes = Some(15);
    let ev = core.create_event(&i).unwrap();
    assert_eq!(core.list_pending_reminders(10).unwrap().len(), 1);

    i.status = Some(EventStatus::Canceled);
    core.update_event(&ev.id, &i, EventScope::All, None)
        .unwrap();
    assert!(core.list_pending_reminders(10).unwrap().is_empty());

    i.status = None;
    i.reminder_minutes = None;
    core.update_event(&ev.id, &i, EventScope::All, None)
        .unwrap();
    assert!(core.list_pending_reminders(10).unwrap().is_empty());
}

#[test]
fn recurring_event_reminder_advances_to_next_instance() {
    let (_d, core) = open();
    let start =
        DateTime::from_timestamp_millis((Utc::now() + Duration::minutes(60)).timestamp_millis())
            .unwrap();
    let mut i = input("Täglich", &iso(start), &iso(start + Duration::minutes(15)));
    i.timezone = "UTC".into();
    i.recurrence_rrule = Some("FREQ=DAILY".into());
    i.reminder_minutes = Some(10);
    core.create_event(&i).unwrap();

    let first = core.list_pending_reminders(10).unwrap();
    assert_eq!(first.len(), 1);
    core.fire_due_reminders_at(start).unwrap();
    let next = core.list_pending_reminders(10).unwrap();
    assert_eq!(next.len(), 1);
    assert_ne!(next[0].id, first[0].id);
    let trigger = DateTime::parse_from_rfc3339(&next[0].trigger_at).unwrap();
    assert_eq!(
        trigger.with_timezone(&Utc),
        start + Duration::days(1) - Duration::minutes(10)
    );
}

#[test]
fn missed_reminders_snooze_and_dismiss() {
    let (_d, core) = open();
    let mut i = input("Verpasst", &future(60), &future(90));
    i.reminder_minutes = Some(5);
    core.create_event(&i).unwrap();
    let past = iso(Utc::now() - Duration::minutes(20));
    core.db
        .write(|tx| {
            tx.execute("UPDATE reminders SET trigger_at = ?1", [&past])?;
            Ok(())
        })
        .unwrap();

    let missed = core.list_missed_reminders().unwrap();
    assert_eq!(missed.len(), 1);
    assert!(
        core.fire_due_reminders().unwrap().is_empty(),
        "verpasste werden nicht erneut gefeuert"
    );

    let snoozed = core.snooze_reminder(&missed[0].id, Some(15)).unwrap();
    assert_eq!(snoozed.status, ReminderStatus::Snoozed);
    assert!(core.list_missed_reminders().unwrap().is_empty());
    assert!(core.snooze_reminder(&missed[0].id, Some(0)).is_err());

    core.dismiss_reminder(&missed[0].id).unwrap();
    assert!(core.list_pending_reminders(10).unwrap().is_empty());
    assert!(core.snooze_reminder(&missed[0].id, None).is_err());
}

#[test]
fn reminders_api_is_generic_for_tasks() {
    let (_d, core) = open();
    let task_id = new_id();
    let now = now_utc_iso();
    let due = Utc::now() + Duration::hours(3);
    core.db
        .write(|tx| {
            tx.execute(
                "INSERT INTO tasks (id, title, created_at, updated_at) VALUES (?1, 'Steuer', ?2, ?2)",
                params![task_id, now],
            )?;
            reminders_service::set_relative(tx, ItemType::Task, &task_id, due, 60, Utc::now())
        })
        .unwrap();

    let pending = core.list_pending_reminders(10).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].item_type, ItemType::Task);
    assert_eq!(pending[0].title, "Steuer");

    let fired = core.fire_due_reminders_at(due).unwrap();
    assert_eq!(fired.len(), 1);

    core.db
        .write(|tx| {
            reminders_service::set_relative(
                tx,
                ItemType::Task,
                &task_id,
                due + Duration::days(1),
                0,
                Utc::now(),
            )?;
            reminders_service::clear(tx, ItemType::Task, &task_id)
        })
        .unwrap();
    assert!(core.list_pending_reminders(10).unwrap().is_empty());
}

#[test]
fn next_trigger_drives_scheduler_sleep() {
    let (_d, core) = open();
    assert!(core.next_reminder_trigger().unwrap().is_none());
    let mut i = input("A", &future(100), &future(110));
    i.reminder_minutes = Some(20);
    core.create_event(&i).unwrap();
    let next = core.next_reminder_trigger().unwrap().unwrap();
    let in_minutes = (next - Utc::now()).num_minutes();
    assert!((79..=80).contains(&in_minutes), "{in_minutes}");
}

// ---------------------------------------------------------------------------
// ICS
// ---------------------------------------------------------------------------

const GOOGLE: &str = include_str!("../../tests/fixtures/google_calendar.ics");
const OUTLOOK: &str = include_str!("../../tests/fixtures/outlook_export.ics");

#[test]
fn imports_google_calendar_sample() {
    let (_d, core) = open();
    let report = core
        .import_ics(GOOGLE, "Europe/Berlin", IcsDuplicates::Skip)
        .unwrap();
    assert_eq!(
        (report.created, report.skipped),
        (3, 0),
        "{:?}",
        report.warnings
    );

    let list = core
        .list_events_in_range("2026-03-22T00:00:00.000Z", "2026-04-20T00:00:00.000Z")
        .unwrap();
    let got: Vec<_> = list
        .iter()
        .map(|e| (e.title.as_str(), e.start_at.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("Daily-ish Stand-up", "2026-03-23T08:00:00.000Z"),
            ("Daily-ish Stand-up", "2026-03-30T07:00:00.000Z"),
            // 06.04. per EXDATE entfernt, 13.04. durch RECURRENCE-ID verschoben
            ("Stand-up (verschoben)", "2026-04-13T09:00:00.000Z"),
        ]
    );
    let series = &list[0];
    assert_eq!(
        series.description_md,
        "Kurzer Abgleich\nmit dem Team, ohne Folien"
    );
    assert_eq!(series.location, "Raum 4, 2. OG");
    assert_eq!(series.reminder_minutes, Some(10));

    let day = core
        .list_events_in_range("2026-04-30T00:00:00.000Z", "2026-05-02T00:00:00.000Z")
        .unwrap();
    assert_eq!(day.len(), 1);
    assert!(day[0].is_all_day);
    assert_eq!(day[0].start_at, "2026-04-30T22:00:00.000Z");
    assert_eq!(day[0].end_at, "2026-05-01T22:00:00.000Z");

    let tentative = core
        .list_events_in_range("2026-06-10T00:00:00.000Z", "2026-06-11T00:00:00.000Z")
        .unwrap();
    assert_eq!(tentative[0].status, EventStatus::Tentative);

    let again = core
        .import_ics(GOOGLE, "Europe/Berlin", IcsDuplicates::Skip)
        .unwrap();
    assert_eq!((again.created, again.skipped), (0, 3));
    let replaced = core
        .import_ics(GOOGLE, "Europe/Berlin", IcsDuplicates::Replace)
        .unwrap();
    assert_eq!((replaced.created, replaced.replaced), (0, 3));
    let count: i64 = core
        .db
        .read(|c| Ok(c.query_row("SELECT count(*) FROM events", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(
        count, 4,
        "Master + Override + 2 weitere Termine, keine Duplikate"
    );
}

#[test]
fn imports_outlook_sample_with_fallbacks() {
    let (_d, core) = open();
    let report = core
        .import_ics(OUTLOOK, "Europe/Berlin", IcsDuplicates::Skip)
        .unwrap();
    assert_eq!(report.created, 3, "{:?}", report.warnings);
    assert_eq!(report.skipped, 1, "Termin ohne DTSTART wird übersprungen");
    assert!(report.warnings.iter().any(|w| w.contains("ohne DTSTART")));
    assert!(report
        .warnings
        .iter()
        .any(|w| w.contains("Erster Montag im Monat")));

    let jan = core
        .list_events_in_range("2026-01-01T00:00:00.000Z", "2026-02-01T00:00:00.000Z")
        .unwrap();
    let got: Vec<_> = jan
        .iter()
        .map(|e| (e.title.as_str(), e.start_at.as_str(), e.end_at.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                "Erster Montag im Monat",
                "2026-01-05T09:00:00.000Z",
                "2026-01-05T09:30:00.000Z"
            ),
            (
                "Quartalsplanung",
                "2026-01-15T12:00:00.000Z",
                "2026-01-15T14:00:00.000Z"
            ),
            (
                "Schwebender Termin mit Dauer",
                "2026-01-20T07:00:00.000Z",
                "2026-01-20T08:30:00.000Z"
            ),
        ]
    );
    assert!(
        !jan[0].is_recurring,
        "nicht unterstützte RRULE → Einzeltermin"
    );
}

#[test]
fn export_import_roundtrip_preserves_series_exceptions_and_overrides() {
    let (_d, source) = open();
    let mut i = input(
        "Stand-up",
        "2026-03-23T08:00:00.000Z",
        "2026-03-23T08:30:00.000Z",
    );
    i.recurrence_rrule = Some("FREQ=WEEKLY;BYDAY=MO;COUNT=6".into());
    i.reminder_minutes = Some(15);
    i.color = Some("#EF4444".into());
    i.description_md = "Zeile 1\nZeile 2; mit, Sonderzeichen".into();
    let id = source.create_event(&i).unwrap().id;
    source
        .delete_event(&id, EventScope::This, Some("2026-04-06T07:00:00.000Z"))
        .unwrap();
    let moved = input(
        "Stand-up (später)",
        "2026-04-13T10:00:00.000Z",
        "2026-04-13T10:30:00.000Z",
    );
    source
        .update_event(
            &id,
            &moved,
            EventScope::This,
            Some("2026-04-13T07:00:00.000Z"),
        )
        .unwrap();
    let mut allday = input(
        "Urlaub",
        "2026-07-19T22:00:00.000Z",
        "2026-07-22T22:00:00.000Z",
    );
    allday.is_all_day = true;
    source.create_event(&allday).unwrap();

    let text = source.export_ics().unwrap();
    assert!(text.contains("RRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=6"));
    assert!(text.contains("EXDATE;TZID=Europe/Berlin:20260406T090000"));
    assert!(text.contains("RECURRENCE-ID;TZID=Europe/Berlin:20260413T090000"));
    assert!(text.contains("DTSTART;VALUE=DATE:20260720"));
    assert!(text.contains("DTEND;VALUE=DATE:20260723"));
    assert!(text.lines().all(|l| l.len() <= 76));

    let (_d2, target) = open();
    let report = target
        .import_ics(&text, "Europe/Berlin", IcsDuplicates::Skip)
        .unwrap();
    assert_eq!(
        (report.created, report.skipped),
        (2, 0),
        "{:?}",
        report.warnings
    );

    let range = ("2026-03-01T00:00:00.000Z", "2026-08-01T00:00:00.000Z");
    let a = source.list_events_in_range(range.0, range.1).unwrap();
    let b = target.list_events_in_range(range.0, range.1).unwrap();
    let key = |e: &super::models::EventSummary| {
        (
            e.title.clone(),
            e.start_at.clone(),
            e.end_at.clone(),
            e.color.clone(),
            e.reminder_minutes,
            e.description_md.clone(),
        )
    };
    assert_eq!(
        a.iter().map(key).collect::<Vec<_>>(),
        b.iter().map(key).collect::<Vec<_>>()
    );
    assert_eq!(
        a.len(),
        6,
        "COUNT=6 minus Ausnahme (Override ersetzt, nicht addiert) + Urlaub"
    );
}

#[test]
fn oversized_or_garbage_input_is_rejected_gracefully() {
    let (_d, core) = open();
    let report = core
        .import_ics(
            "das ist keine ICS-Datei",
            "Europe/Berlin",
            IcsDuplicates::Skip,
        )
        .unwrap();
    assert_eq!((report.created, report.skipped), (0, 0));
    assert!(core
        .import_ics(GOOGLE, "Nowhere/Land", IcsDuplicates::Skip)
        .is_err());
    let huge = "x".repeat(11 * 1024 * 1024);
    assert!(core.import_ics(&huge, "UTC", IcsDuplicates::Skip).is_err());
}

#[test]
fn categories_and_tags_for_events() {
    use super::models::CategoryInput;

    let (_d, core) = open();
    let category = core
        .upsert_category(&CategoryInput {
            id: None,
            name: "Arbeit".into(),
            color: Some("#3B82F6".into()),
        })
        .unwrap();

    let mut i = input(
        "Stand-up",
        "2026-03-23T08:00:00.000Z",
        "2026-03-23T08:30:00.000Z",
    );
    i.recurrence_rrule = Some("FREQ=WEEKLY;BYDAY=MO".into());
    i.category_id = Some(category.id.clone());
    i.tags = Some(vec!["Team".into(), "wöchentlich".into()]);
    let master = core.create_event(&i).unwrap();
    assert_eq!(master.category_id.as_deref(), Some(category.id.as_str()));
    assert_eq!(master.tags.len(), 2);

    let range = ("2026-03-22T00:00:00.000Z", "2026-04-13T00:00:00.000Z");
    let list = core.list_events_in_range(range.0, range.1).unwrap();
    assert!(list.iter().all(|e| e.tags.len() == 2));

    let slot = "2026-03-30T07:00:00.000Z";
    let mut single = input(
        "Stand-up (später)",
        "2026-03-30T09:00:00.000Z",
        "2026-03-30T09:30:00.000Z",
    );
    single.category_id = Some(category.id.clone());
    let over = core
        .update_event(&master.id, &single, EventScope::This, Some(slot))
        .unwrap();
    assert_eq!(
        over.tags
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        ["Team", "wöchentlich"],
        "neue Einzelinstanz erbt die Tags der Serie"
    );

    let mut retag = i.clone();
    retag.tags = Some(vec!["Team".into()]);
    core.update_event(
        &master.id,
        &retag,
        EventScope::All,
        Some("2026-03-23T08:00:00.000Z"),
    )
    .unwrap();
    assert_eq!(core.get_event(&master.id).unwrap().tags.len(), 1);
    assert_eq!(
        core.get_event(&over.id).unwrap().tags.len(),
        2,
        "Einzelinstanz behält ihre eigenen Tags"
    );

    let mut keep = i.clone();
    keep.tags = None;
    keep.title = "Stand-up!".into();
    core.update_event(
        &master.id,
        &keep,
        EventScope::All,
        Some("2026-03-23T08:00:00.000Z"),
    )
    .unwrap();
    assert_eq!(
        core.get_event(&master.id).unwrap().tags.len(),
        1,
        "None lässt Tags unverändert"
    );

    let mut bad = i.clone();
    bad.recurrence_rrule = None;
    bad.category_id = Some("gibt-es-nicht".into());
    assert!(core.create_event(&bad).is_err());
    bad.category_id = None;
    bad.tags = Some(vec!["#".into()]);
    assert!(core.create_event(&bad).is_err());

    core.delete_event(&master.id, EventScope::All, None)
        .unwrap();
    let left: i64 = core
        .db
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM item_tags WHERE item_type = 'event' AND item_id = ?1",
                [&master.id],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(left, 0);
}
