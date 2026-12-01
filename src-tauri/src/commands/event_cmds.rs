use tauri::State;

use super::CmdResult;
use crate::core::models::EventSummary;
use crate::core::AppCore;

#[tauri::command]
#[specta::specta]
pub async fn list_events_in_range(
    core: State<'_, AppCore>,
    range_start: String,
    range_end: String,
) -> CmdResult<Vec<EventSummary>> {
    Ok(core.list_events_in_range(&range_start, &range_end)?)
}
