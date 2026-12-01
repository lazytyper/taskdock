use tauri::State;

use super::CmdResult;
use crate::core::models::{SearchFilter, SearchHit};
use crate::core::AppCore;

#[tauri::command]
#[specta::specta]
pub async fn search_global(
    core: State<'_, AppCore>,
    query: String,
    filter: SearchFilter,
) -> CmdResult<Vec<SearchHit>> {
    Ok(core.search_global(&query, &filter)?)
}
