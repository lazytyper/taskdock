use tauri::State;

use super::CmdResult;
use crate::core::nlp::ParsedCapturePreview;
use crate::core::AppCore;

#[tauri::command]
#[specta::specta]
pub async fn parse_quick_input(
    core: State<'_, AppCore>,
    raw: String,
    now_iso: String,
) -> CmdResult<ParsedCapturePreview> {
    Ok(core.parse_quick_input(&raw, &now_iso)?)
}
