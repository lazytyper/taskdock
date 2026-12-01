use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CmdResult;
use crate::core::models::HealthInfo;
use crate::core::settings::{AppSettings, SettingsPatch};
use crate::core::AppCore;
use crate::events::{DomainChanged, DomainEntity};

#[tauri::command]
#[specta::specta]
pub async fn health(core: State<'_, AppCore>) -> CmdResult<HealthInfo> {
    Ok(core.health()?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_settings(core: State<'_, AppCore>) -> CmdResult<AppSettings> {
    Ok(core.get_settings()?)
}

#[tauri::command]
#[specta::specta]
pub async fn update_settings(
    app: AppHandle,
    core: State<'_, AppCore>,
    patch: SettingsPatch,
) -> CmdResult<AppSettings> {
    let settings = core.update_settings(&patch)?;
    crate::desktop::apply_settings_patch(&app, &patch);
    let changed = patch
        .to_pairs()
        .map(|pairs| pairs.into_iter().map(|(k, _)| k.to_string()).collect())
        .unwrap_or_default();
    if let Err(err) = DomainChanged::new(DomainEntity::Settings, changed).emit(&app) {
        tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
    }
    Ok(settings)
}
