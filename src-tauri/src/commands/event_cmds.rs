use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_specta::Event;

use super::CmdResult;
use crate::core::events_service::{system_timezone, EventDetail, EventScope, UpsertEventInput};
use crate::core::ics_service::{IcsDuplicates, IcsImportReport};
use crate::core::models::EventSummary;
use crate::core::AppCore;
use crate::error::{CoreError, IpcError};
use crate::events::{DomainChanged, DomainEntity};

fn io_err(message: impl Into<String>) -> IpcError {
    CoreError::Io(std::io::Error::other(message.into())).into()
}

fn announce(app: &AppHandle, ids: Vec<String>) {
    for (entity, ids) in [
        (DomainEntity::Event, ids.clone()),
        (DomainEntity::Reminder, ids),
        (DomainEntity::Taxonomy, Vec::new()),
    ] {
        if let Err(err) = DomainChanged::new(entity, ids).emit(app) {
            tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn list_events_in_range(
    core: State<'_, AppCore>,
    range_start: String,
    range_end: String,
) -> CmdResult<Vec<EventSummary>> {
    Ok(core.list_events_in_range(&range_start, &range_end)?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_event(core: State<'_, AppCore>, id: String) -> CmdResult<EventDetail> {
    Ok(core.get_event(&id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn create_event(
    app: AppHandle,
    core: State<'_, AppCore>,
    input: UpsertEventInput,
) -> CmdResult<EventDetail> {
    let created = core.create_event(&input)?;
    announce(&app, vec![created.id.clone()]);
    Ok(created)
}

/// `occurrence_start_at` ist bei `scope = this` für Instanzen einer Serie erforderlich
/// (Beginn der Instanz vor der Änderung); bei `all` optional als Bezugsinstanz.
#[tauri::command]
#[specta::specta]
pub async fn update_event(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    input: UpsertEventInput,
    scope: EventScope,
    occurrence_start_at: Option<String>,
) -> CmdResult<EventDetail> {
    let updated = core.update_event(&id, &input, scope, occurrence_start_at.as_deref())?;
    announce(&app, vec![updated.id.clone(), id]);
    Ok(updated)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_event(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    scope: EventScope,
    occurrence_start_at: Option<String>,
) -> CmdResult<()> {
    core.delete_event(&id, scope, occurrence_start_at.as_deref())?;
    announce(&app, vec![id]);
    Ok(())
}

/// Öffnet den nativen Dateidialog (Rust-seitig, ohne Dateisystem-Capability im Frontend),
/// liest die gewählte `.ics`-Datei und importiert sie. `None`, wenn der Dialog abgebrochen wurde.
#[tauri::command]
#[specta::specta]
pub async fn import_ics_file(
    app: AppHandle,
    core: State<'_, AppCore>,
    replace_existing: bool,
) -> CmdResult<Option<IcsImportReport>> {
    let picked = app
        .dialog()
        .file()
        .add_filter("iCalendar", &["ics", "ical"])
        .blocking_pick_file();
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| io_err(e.to_string()))?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| io_err(format!("Datei konnte nicht gelesen werden: {e}")))?;
    let duplicates = if replace_existing {
        IcsDuplicates::Replace
    } else {
        IcsDuplicates::Skip
    };
    let report = core.import_ics(&text, &system_timezone(), duplicates)?;
    announce(&app, Vec::new());
    Ok(Some(report))
}

/// Exportiert alle Termine in eine vom Nutzer gewählte Datei; liefert den Dateinamen.
#[tauri::command]
#[specta::specta]
pub async fn export_ics_file(
    app: AppHandle,
    core: State<'_, AppCore>,
) -> CmdResult<Option<String>> {
    let text = core.export_ics()?;
    let target = app
        .dialog()
        .file()
        .add_filter("iCalendar", &["ics"])
        .set_file_name("taskdock.ics")
        .blocking_save_file();
    let Some(target) = target else {
        return Ok(None);
    };
    let path = target.into_path().map_err(|e| io_err(e.to_string()))?;
    std::fs::write(&path, text)
        .map_err(|e| io_err(format!("Datei konnte nicht geschrieben werden: {e}")))?;
    Ok(path.file_name().map(|n| n.to_string_lossy().into_owned()))
}

#[tauri::command]
#[specta::specta]
pub async fn system_time_zone() -> CmdResult<String> {
    Ok(system_timezone())
}
