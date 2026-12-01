use tauri::{AppHandle, State};

use super::note_cmds::emit_changed;
use super::CmdResult;
use crate::core::models::{Category, CategoryInput, TaxonomyBundle};
use crate::core::AppCore;
use crate::events::DomainEntity;

#[tauri::command]
#[specta::specta]
pub async fn list_taxonomy(core: State<'_, AppCore>) -> CmdResult<TaxonomyBundle> {
    Ok(core.list_taxonomy()?)
}

#[tauri::command]
#[specta::specta]
pub async fn upsert_category(
    app: AppHandle,
    core: State<'_, AppCore>,
    input: CategoryInput,
) -> CmdResult<Category> {
    let category = core.upsert_category(&input)?;
    emit_changed(&app, DomainEntity::Taxonomy, vec![category.id.clone()]);
    Ok(category)
}
