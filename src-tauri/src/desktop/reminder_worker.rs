//! Reminder-Scheduler: ein einzelner Thread, der bis zur nächsten fälligen Erinnerung
//! schläft (Condvar, durch Schreibzugriffe weckbar) und höchstens alle 60 s nachsieht,
//! damit Standby/Zeitsprünge nur kurz auffallen. Ohne offene Erinnerungen ruht er länger.

use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_specta::Event;

use crate::core::reminders_service::{missed_summary_text, notification_text, ReminderDto};
use crate::core::settings::Locale;
use crate::core::AppCore;
use crate::events::{DomainChanged, DomainEntity, ReminderTriggered};

const MAX_SLEEP: Duration = Duration::from_secs(60);
const IDLE_SLEEP: Duration = Duration::from_secs(15 * 60);

pub fn spawn(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("reminder-scheduler".into())
        .spawn(move || run(&app));
    if let Err(err) = spawned {
        tracing::error!(%err, "Reminder-Scheduler konnte nicht gestartet werden");
    }
}

fn locale(core: &AppCore) -> Locale {
    core.get_settings().map(|s| s.locale).unwrap_or(Locale::De)
}

fn show(app: &AppHandle, title: &str, body: &str) {
    if let Err(err) = app.notification().builder().title(title).body(body).show() {
        tracing::warn!(%err, "Benachrichtigung konnte nicht angezeigt werden");
    }
}

fn run(app: &AppHandle) {
    let core = app.state::<AppCore>();
    let waker = core.reminder_waker();

    if let Err(err) = core.prune_finished_reminders() {
        tracing::warn!(%err, "Alte Erinnerungen konnten nicht aufgeräumt werden");
    }
    match core.list_missed_reminders() {
        Ok(missed) if !missed.is_empty() => {
            let (title, body) = missed_summary_text(locale(&core), &missed);
            show(app, &title, &body);
        }
        Ok(_) => {}
        Err(err) => tracing::warn!(%err, "Verpasste Erinnerungen konnten nicht gelesen werden"),
    }

    loop {
        match core.fire_due_reminders() {
            Ok(fired) if !fired.is_empty() => deliver(app, &core, &fired),
            Ok(_) => {}
            Err(err) => tracing::warn!(%err, "Fällige Erinnerungen konnten nicht gelesen werden"),
        }
        let sleep = match core.next_reminder_trigger() {
            Ok(Some(next)) => (next - Utc::now())
                .to_std()
                .unwrap_or(Duration::ZERO)
                .min(MAX_SLEEP),
            Ok(None) => IDLE_SLEEP,
            Err(err) => {
                tracing::warn!(%err, "Nächste Erinnerung unbekannt");
                MAX_SLEEP
            }
        };
        waker.wait(sleep);
    }
}

fn deliver(app: &AppHandle, core: &AppCore, fired: &[ReminderDto]) {
    let locale = locale(core);
    for reminder in fired {
        let (title, body) = notification_text(locale, reminder);
        show(app, &title, &body);
        if let Err(err) = (ReminderTriggered {
            reminder: reminder.clone(),
        })
        .emit(app)
        {
            tracing::warn!(%err, "reminder:triggered konnte nicht gesendet werden");
        }
    }
    let ids = fired.iter().map(|r| r.id.clone()).collect();
    if let Err(err) = DomainChanged::new(DomainEntity::Reminder, ids).emit(app) {
        tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
    }
}
