use tauri::{AppHandle, State};

use super::task_cmds::emit;
use super::CmdResult;
use crate::core::models::ItemType;
use crate::core::nlp::{DismissedToken, ParsedCapturePreview};
use crate::core::task_models::{CreatedItemRef, QuickCaptureCommit};
use crate::core::AppCore;
use crate::events::DomainEntity;

#[tauri::command]
#[specta::specta]
pub async fn parse_quick_input(
    core: State<'_, AppCore>,
    raw: String,
    now_iso: String,
    dismissed: Vec<DismissedToken>,
    type_override: Option<ItemType>,
) -> CmdResult<ParsedCapturePreview> {
    Ok(core.parse_quick_input(&raw, &now_iso, &dismissed, type_override)?)
}

#[tauri::command]
#[specta::specta]
pub async fn submit_quick_input(
    app: AppHandle,
    core: State<'_, AppCore>,
    commit: QuickCaptureCommit,
) -> CmdResult<CreatedItemRef> {
    let created = core.submit_quick_input(&commit)?;
    let entity = match created.item_type {
        ItemType::Task => DomainEntity::Task,
        ItemType::Event => DomainEntity::Event,
        ItemType::Note => DomainEntity::Note,
        ItemType::Link => DomainEntity::Link,
    };
    emit(&app, entity, vec![created.id.clone()]);
    emit(&app, DomainEntity::Taxonomy, Vec::new());
    emit(&app, DomainEntity::Reminder, Vec::new());
    Ok(created)
}

#[tauri::command]
#[specta::specta]
pub async fn get_task_input_line(
    core: State<'_, AppCore>,
    id: String,
    timezone: String,
) -> CmdResult<String> {
    Ok(core.task_input_line(&id, &timezone)?)
}
