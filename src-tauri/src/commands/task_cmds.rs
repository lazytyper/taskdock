use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CmdResult;
use crate::core::models::{TaskFilter, TaskSummary};
use crate::core::task_models::{
    CompleteTaskResult, TaskDetail, UndoOutcome, UndoState, UpsertTaskInput,
};
use crate::core::AppCore;
use crate::events::{DomainChanged, DomainEntity};

pub(super) fn emit(app: &AppHandle, entity: DomainEntity, ids: Vec<String>) {
    if let Err(err) = DomainChanged::new(entity, ids).emit(app) {
        tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
    }
}

/// Aufgaben ändern auch Kategorien/Tags (werden bei Bedarf angelegt) und Erinnerungen.
fn emit_task_changed(app: &AppHandle, ids: Vec<String>) {
    emit(app, DomainEntity::Task, ids);
    emit(app, DomainEntity::Taxonomy, Vec::new());
    emit(app, DomainEntity::Reminder, Vec::new());
}

#[tauri::command]
#[specta::specta]
pub async fn list_tasks(
    core: State<'_, AppCore>,
    filter: TaskFilter,
) -> CmdResult<Vec<TaskSummary>> {
    Ok(core.list_tasks(&filter)?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_task(core: State<'_, AppCore>, id: String) -> CmdResult<TaskDetail> {
    Ok(core.get_task(&id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn create_task(
    app: AppHandle,
    core: State<'_, AppCore>,
    input: UpsertTaskInput,
) -> CmdResult<TaskDetail> {
    let task = core.create_task(&input)?;
    emit_task_changed(&app, vec![task.id.clone()]);
    Ok(task)
}

/// Neue Aufgabe aus einer Notiz; legt die `note_links`-Relation atomar an.
#[tauri::command]
#[specta::specta]
pub async fn create_task_from_note(
    app: AppHandle,
    core: State<'_, AppCore>,
    note_id: String,
    title: Option<String>,
) -> CmdResult<TaskDetail> {
    let task = core.create_task_from_note(&note_id, title.as_deref())?;
    emit_task_changed(&app, vec![task.id.clone()]);
    emit(&app, DomainEntity::Note, vec![note_id]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn update_task(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    input: UpsertTaskInput,
) -> CmdResult<TaskDetail> {
    let task = core.update_task(&id, &input)?;
    emit_task_changed(&app, vec![id]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn complete_task(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
) -> CmdResult<CompleteTaskResult> {
    let result = core.complete_task(&id)?;
    let mut ids = vec![id];
    ids.extend(result.next_task.iter().map(|t| t.id.clone()));
    emit_task_changed(&app, ids);
    Ok(result)
}

#[tauri::command]
#[specta::specta]
pub async fn reopen_task(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
) -> CmdResult<TaskDetail> {
    let task = core.reopen_task(&id)?;
    emit_task_changed(&app, vec![id]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn archive_task(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
) -> CmdResult<TaskDetail> {
    let task = core.archive_task(&id)?;
    emit_task_changed(&app, vec![id]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_task(app: AppHandle, core: State<'_, AppCore>, id: String) -> CmdResult<()> {
    core.delete_task(&id)?;
    emit_task_changed(&app, vec![id]);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn duplicate_task(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
) -> CmdResult<TaskDetail> {
    let task = core.duplicate_task(&id)?;
    emit_task_changed(&app, vec![task.id.clone()]);
    Ok(task)
}

/// Zusätzliche offene Instanzen für manuell gewählte Termine (ohne gemeinsame Serie).
#[tauri::command]
#[specta::specta]
pub async fn schedule_task_dates(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    dates: Vec<String>,
) -> CmdResult<Vec<TaskDetail>> {
    let created = core.schedule_task_dates(&id, &dates)?;
    let mut ids: Vec<String> = created.iter().map(|t| t.id.clone()).collect();
    ids.push(id);
    emit_task_changed(&app, ids);
    Ok(created)
}

#[tauri::command]
#[specta::specta]
pub async fn set_task_pinned(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    pinned: bool,
) -> CmdResult<TaskDetail> {
    let task = core.set_task_pinned(&id, pinned)?;
    emit(&app, DomainEntity::Task, vec![id]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn reorder_task(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    prev_id: Option<String>,
    next_id: Option<String>,
) -> CmdResult<()> {
    core.reorder_task(&id, prev_id.as_deref(), next_id.as_deref())?;
    emit(&app, DomainEntity::Task, vec![id]);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn add_subtask(
    app: AppHandle,
    core: State<'_, AppCore>,
    task_id: String,
    title: String,
) -> CmdResult<TaskDetail> {
    let task = core.add_subtask(&task_id, &title)?;
    emit(&app, DomainEntity::Task, vec![task_id]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn update_subtask(
    app: AppHandle,
    core: State<'_, AppCore>,
    subtask_id: String,
    title: Option<String>,
    is_done: Option<bool>,
) -> CmdResult<TaskDetail> {
    let task = core.update_subtask(&subtask_id, title.as_deref(), is_done)?;
    emit(&app, DomainEntity::Task, vec![task.id.clone()]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_subtask(
    app: AppHandle,
    core: State<'_, AppCore>,
    subtask_id: String,
) -> CmdResult<TaskDetail> {
    let task = core.delete_subtask(&subtask_id)?;
    emit(&app, DomainEntity::Task, vec![task.id.clone()]);
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn get_undo_state(core: State<'_, AppCore>) -> CmdResult<UndoState> {
    Ok(core.undo_state())
}

#[tauri::command]
#[specta::specta]
pub async fn undo_last_change(
    app: AppHandle,
    core: State<'_, AppCore>,
) -> CmdResult<Option<UndoOutcome>> {
    let outcome = core.undo()?;
    if let Some(o) = &outcome {
        emit_task_changed(&app, o.task_ids.clone());
    }
    Ok(outcome)
}

#[tauri::command]
#[specta::specta]
pub async fn redo_last_change(
    app: AppHandle,
    core: State<'_, AppCore>,
) -> CmdResult<Option<UndoOutcome>> {
    let outcome = core.redo()?;
    if let Some(o) = &outcome {
        emit_task_changed(&app, o.task_ids.clone());
    }
    Ok(outcome)
}
