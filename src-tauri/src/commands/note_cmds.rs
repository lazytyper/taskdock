use tauri::State;

use super::CmdResult;
use crate::core::models::{NoteFilter, NoteSummary};
use crate::core::AppCore;

#[tauri::command]
#[specta::specta]
pub async fn list_notes(
    core: State<'_, AppCore>,
    filter: NoteFilter,
) -> CmdResult<Vec<NoteSummary>> {
    Ok(core.list_notes(&filter)?)
}
