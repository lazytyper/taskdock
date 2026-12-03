use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CmdResult;
use crate::core::models::{
    LinkCategory, LinkCreateInput, LinkDetail, LinkFilter, LinkPatch, LinkRelationRef, LinkSummary,
    LinkedItem, NoteDetail,
};
use crate::core::task_models::TaskDetail;
use crate::core::AppCore;
use crate::events::{DomainChanged, DomainEntity};

fn emit(app: &AppHandle, entity: DomainEntity, ids: Vec<String>) {
    if let Err(err) = DomainChanged::new(entity, ids).emit(app) {
        tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
    }
}

fn link_changed(app: &AppHandle, link: LinkDetail) -> LinkDetail {
    emit(app, DomainEntity::Link, vec![link.id.clone()]);
    link
}

#[tauri::command]
#[specta::specta]
pub async fn list_links(
    core: State<'_, AppCore>,
    filter: LinkFilter,
) -> CmdResult<Vec<LinkSummary>> {
    Ok(core.list_links(&filter)?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_link(core: State<'_, AppCore>, id: String) -> CmdResult<LinkDetail> {
    Ok(core.get_link(&id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn create_link(
    app: AppHandle,
    core: State<'_, AppCore>,
    input: LinkCreateInput,
) -> CmdResult<LinkDetail> {
    let link = core.create_link(&input)?;
    if !link.tags.is_empty() {
        emit(&app, DomainEntity::Taxonomy, Vec::new());
    }
    Ok(link_changed(&app, link))
}

#[tauri::command]
#[specta::specta]
pub async fn update_link(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    patch: LinkPatch,
) -> CmdResult<LinkDetail> {
    Ok(link_changed(&app, core.update_link(&id, &patch)?))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_link(app: AppHandle, core: State<'_, AppCore>, id: String) -> CmdResult<()> {
    core.delete_link(&id)?;
    emit(&app, DomainEntity::Link, vec![id]);
    emit(&app, DomainEntity::Taxonomy, Vec::new());
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_link_tags(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    tags: Vec<String>,
) -> CmdResult<LinkDetail> {
    let link = core.set_link_tags(&id, &tags)?;
    emit(&app, DomainEntity::Taxonomy, Vec::new());
    Ok(link_changed(&app, link))
}

#[tauri::command]
#[specta::specta]
pub async fn set_link_relations(
    app: AppHandle,
    core: State<'_, AppCore>,
    id: String,
    relations: Vec<LinkRelationRef>,
) -> CmdResult<LinkDetail> {
    Ok(link_changed(
        &app,
        core.set_link_relations(&id, &relations)?,
    ))
}

#[tauri::command]
#[specta::specta]
pub async fn list_link_relation_targets(
    core: State<'_, AppCore>,
    query: String,
    limit: Option<u32>,
) -> CmdResult<Vec<LinkedItem>> {
    Ok(core.list_link_relation_targets(&query, limit)?)
}

#[tauri::command]
#[specta::specta]
pub async fn create_note_from_link(
    app: AppHandle,
    core: State<'_, AppCore>,
    link_id: String,
) -> CmdResult<NoteDetail> {
    let note = core.create_note_from_link(&link_id)?;
    emit(&app, DomainEntity::Note, vec![note.id.clone()]);
    emit(&app, DomainEntity::Link, vec![link_id]);
    emit(&app, DomainEntity::Taxonomy, Vec::new());
    Ok(note)
}

#[tauri::command]
#[specta::specta]
pub async fn create_task_from_link(
    app: AppHandle,
    core: State<'_, AppCore>,
    link_id: String,
) -> CmdResult<TaskDetail> {
    let task = core.create_task_from_link(&link_id)?;
    emit(&app, DomainEntity::Task, vec![task.id.clone()]);
    emit(&app, DomainEntity::Link, vec![link_id]);
    emit(&app, DomainEntity::Taxonomy, Vec::new());
    Ok(task)
}

#[tauri::command]
#[specta::specta]
pub async fn classify_link_url(core: State<'_, AppCore>, url: String) -> CmdResult<LinkCategory> {
    Ok(core.classify_link_url(&url)?)
}
