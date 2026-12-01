use tauri::State;

use super::CmdResult;
use crate::core::models::SearchHit;
use crate::core::AppCore;

#[tauri::command]
#[specta::specta]
pub async fn search_global(
    core: State<'_, AppCore>,
    query: String,
    limit: Option<u32>,
) -> CmdResult<Vec<SearchHit>> {
    Ok(core.search_global(&query, limit)?)
}
