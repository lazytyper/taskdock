use tauri::State;

use super::CmdResult;
use crate::core::models::{TaskFilter, TaskSummary};
use crate::core::AppCore;

#[tauri::command]
#[specta::specta]
pub async fn list_tasks(
    core: State<'_, AppCore>,
    filter: TaskFilter,
) -> CmdResult<Vec<TaskSummary>> {
    Ok(core.list_tasks(&filter)?)
}
