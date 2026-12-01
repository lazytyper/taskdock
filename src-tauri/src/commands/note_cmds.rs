use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CmdResult;
use crate::core::models::{
    ItemType, LinkedItem, NoteCreateInput, NoteDetail, NoteFilter, NoteLinkRef, NotePatch,
    NoteSummary,
};
use crate::core::AppCore;
use crate::events::{DomainChanged, DomainEntity};

pub(super) fn emit_changed(app: &AppHandle, entity: DomainEntity, ids: Vec<String>) {
    if let Err(err) = DomainChanged::new(entity, ids).emit(app) {
        tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
    }
}

fn note_changed(app: &AppHandle, note: NoteDetail) -> NoteDetail {
    emit_changed(app, DomainEntity::Note, vec![note.id.clone()]);
    note
}

#[tauri::command]
#[specta::specta]
pub async fn list_notes(
    core: State<'_, AppCore>,
    filter: NoteFilter,
) -> CmdResult<Vec<NoteSummary>> {
    Ok(core.list_notes(&filter)?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_note(core: State<'_, AppCore>, id: String) -> CmdResult<NoteDetail> {
    Ok(core.get_note(&id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn create_note(
    app: AppHandle,
    core: State<'_, AppCore>,
    input: NoteCreateInput,
) -> CmdResult<NoteDetail> {
    let note = core.create_note(&input)?;
    if !note.tags.is_empty() || note.category_id.is_some() {
        emit_changed(&app, DomainEntity::Taxonomy, Vec::new());
    }
    Ok(note_changed(&app, note))
}

#[tauri::command]
#[specta::specta]
pub async fn update_note(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    patch: NotePatch,
) -> CmdResult<NoteDetail> {
    Ok(note_changed(&app, core.update_note(&id, &patch)?))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_note(app: AppHandle, core: State<'_, AppCore>, id: String) -> CmdResult<()> {
    core.delete_note(&id)?;
    emit_changed(&app, DomainEntity::Note, vec![id]);
    emit_changed(&app, DomainEntity::Taxonomy, Vec::new());
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_note_category(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    category_id: Option<String>,
) -> CmdResult<NoteDetail> {
    let note = core.set_note_category(&id, category_id.as_deref())?;
    emit_changed(&app, DomainEntity::Taxonomy, Vec::new());
    Ok(note_changed(&app, note))
}

#[tauri::command]
#[specta::specta]
pub async fn set_note_tags(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    tags: Vec<String>,
) -> CmdResult<NoteDetail> {
    let note = core.set_note_tags(&id, &tags)?;
    emit_changed(&app, DomainEntity::Taxonomy, Vec::new());
    Ok(note_changed(&app, note))
}

#[tauri::command]
#[specta::specta]
pub async fn set_note_links(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    links: Vec<NoteLinkRef>,
) -> CmdResult<NoteDetail> {
    Ok(note_changed(&app, core.set_note_links(&id, &links)?))
}

#[tauri::command]
#[specta::specta]
pub async fn list_linked_notes(
    core: State<'_, AppCore>,
    item_type: ItemType,
    item_id: String,
) -> CmdResult<Vec<NoteSummary>> {
    Ok(core.list_linked_notes(item_type, &item_id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn list_link_targets(
    core: State<'_, AppCore>,
    query: String,
    limit: Option<u32>,
) -> CmdResult<Vec<LinkedItem>> {
    Ok(core.list_link_targets(&query, limit)?)
}
