use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CmdResult;
use crate::core::reminders_service::ReminderDto;
use crate::core::AppCore;
use crate::events::{DomainChanged, DomainEntity};

fn announce(app: &AppHandle, id: &str) {
    if let Err(err) = DomainChanged::new(DomainEntity::Reminder, vec![id.to_string()]).emit(app) {
        tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
    }
}

/// Vor dem App-Start fällig gewordene, noch offene Erinnerungen (Aufgaben und Termine).
#[tauri::command]
#[specta::specta]
pub async fn list_missed_reminders(core: State<'_, AppCore>) -> CmdResult<Vec<ReminderDto>> {
    Ok(core.list_missed_reminders()?)
}

#[tauri::command]
#[specta::specta]
pub async fn list_pending_reminders(
    core: State<'_, AppCore>,
    limit: Option<u32>,
) -> CmdResult<Vec<ReminderDto>> {
    Ok(core.list_pending_reminders(limit.unwrap_or(50))?)
}

#[tauri::command]
#[specta::specta]
pub async fn snooze_reminder(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    minutes: Option<u32>,
) -> CmdResult<ReminderDto> {
    let reminder = core.snooze_reminder(&id, minutes)?;
    announce(&app, &id);
    Ok(reminder)
}

#[tauri::command]
#[specta::specta]
pub async fn dismiss_reminder(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
) -> CmdResult<()> {
    core.dismiss_reminder(&id)?;
    announce(&app, &id);
    Ok(())
}
