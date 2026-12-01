//! Reiner Domänenkern – darf keine `tauri`-Abhängigkeit importieren.

pub mod desktop;
pub mod models;
pub mod nlp;
mod notes_service;
pub mod quick_capture;
pub mod settings;
pub mod task_models;
pub mod task_recurrence;
pub mod task_undo;
pub mod tasks_service;
mod taxonomy_service;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use chrono::DateTime;

use crate::db::{self, DbManager};
use crate::error::{CoreError, CoreResult};
use models::{
    EventSummary, HealthInfo, NoteFilter, NoteSummary, SearchHit, TaskFilter, TaskSummary,
};
use nlp::ParsedCapturePreview;
use settings::{AppSettings, SettingsPatch};

const MAX_SEARCH_RESULTS: u32 = 50;
const KEY_WINDOW_STATE: &str = "window_state";

pub struct AppCore {
    db: DbManager,
    undo: Mutex<task_undo::UndoStack>,
}

impl AppCore {
    pub fn open(data_dir: &Path) -> CoreResult<Self> {
        Ok(Self {
            db: DbManager::open_in_dir(data_dir)?,
            undo: Mutex::new(task_undo::UndoStack::default()),
        })
    }

    fn undo_stack(&self) -> MutexGuard<'_, task_undo::UndoStack> {
        self.undo
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn health(&self) -> CoreResult<HealthInfo> {
        let (sqlite_version, fts5) = self.db.read(|c| {
            Ok(c.query_row(
                "SELECT sqlite_version(), sqlite_compileoption_used('ENABLE_FTS5')",
                [],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)),
            )?)
        })?;
        Ok(HealthInfo {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            schema_version: self.db.schema_version(),
            sqlite_version,
            fts5_available: fts5,
            db_path: self.db.path().display().to_string(),
            os: std::env::consts::OS.to_string(),
        })
    }

    pub fn get_settings(&self) -> CoreResult<AppSettings> {
        self.db.read(db::settings_repo::load)
    }

    pub fn update_settings(&self, patch: &SettingsPatch) -> CoreResult<AppSettings> {
        if let Some(bindings) = &patch.shortcuts {
            if let Some(first) = desktop::shortcuts::validate(bindings).first() {
                return Err(CoreError::validation("shortcuts", first.to_string()));
            }
        }
        self.db.write(|tx| {
            db::settings_repo::apply_patch(tx, patch)?;
            db::settings_repo::load(tx)
        })
    }

    /// Zuletzt gemerkter Fensterzustand (Position/Größe des normalen Fensters).
    pub fn get_window_state(&self) -> CoreResult<desktop::window_settings::WindowState> {
        let json = self
            .db
            .read(|c| db::settings_repo::load_json(c, KEY_WINDOW_STATE))?;
        Ok(json
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }

    pub fn save_window_state(
        &self,
        state: &desktop::window_settings::WindowState,
    ) -> CoreResult<()> {
        let json = serde_json::to_string(state)?;
        self.db
            .write(|tx| db::settings_repo::store_json(tx, KEY_WINDOW_STATE, &json))
    }

    pub fn list_tasks(&self, filter: &TaskFilter) -> CoreResult<Vec<TaskSummary>> {
        if let Some(date) = &filter.scheduled_until {
            validate_date("scheduled_until", date)?;
        }
        if let Some(ts) = &filter.due_before {
            validate_timestamp("due_before", ts)?;
        }
        self.db.read(|c| db::tasks_repo::list(c, filter))
    }

    pub fn list_events_in_range(
        &self,
        range_start: &str,
        range_end: &str,
    ) -> CoreResult<Vec<EventSummary>> {
        validate_timestamp("range_start", range_start)?;
        validate_timestamp("range_end", range_end)?;
        if range_end < range_start {
            return Err(CoreError::validation(
                "range_end",
                "Ende liegt vor dem Beginn",
            ));
        }
        self.db
            .read(|c| db::events_repo::list_in_range(c, range_start, range_end))
    }

    pub fn list_notes(&self, filter: &NoteFilter) -> CoreResult<Vec<NoteSummary>> {
        self.db.read(|c| db::notes_repo::list(c, filter))
    }

    pub fn search_global(
        &self,
        query: &str,
        filter: &models::SearchFilter,
    ) -> CoreResult<Vec<SearchHit>> {
        let limit = filter
            .limit
            .unwrap_or(MAX_SEARCH_RESULTS)
            .clamp(1, MAX_SEARCH_RESULTS);
        if let Some(ts) = &filter.date_from {
            validate_timestamp("date_from", ts)?;
        }
        if let Some(ts) = &filter.date_to {
            validate_timestamp("date_to", ts)?;
        }
        self.db
            .read(|c| db::search_repo::search(c, query, filter, limit))
    }

    /// `now_iso` ist ein RFC-3339-Zeitstempel mit lokalem Offset; dessen Kalendertag
    /// dient als Bezug für relative Angaben wie „morgen“.
    pub fn parse_quick_input(
        &self,
        raw: &str,
        now_iso: &str,
        dismissed: &[nlp::DismissedToken],
    ) -> CoreResult<ParsedCapturePreview> {
        let now = parse_local_now(now_iso)?;
        Ok(nlp::parse_with(raw, now, dismissed))
    }
}

fn parse_local_now(now_iso: &str) -> CoreResult<chrono::NaiveDateTime> {
    DateTime::parse_from_rfc3339(now_iso)
        .map(|now| now.naive_local())
        .map_err(|e| CoreError::validation("now_iso", e.to_string()))
}

fn validate_date(field: &str, value: &str) -> CoreResult<()> {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| CoreError::validation(field, "Erwartet YYYY-MM-DD"))
}

/// Zeitstempel müssen UTC mit `Z` sein, damit Textvergleiche in SQLite chronologisch stimmen.
fn validate_timestamp(field: &str, value: &str) -> CoreResult<()> {
    let ok = value.ends_with('Z') && DateTime::parse_from_rfc3339(value).is_ok();
    if ok {
        Ok(())
    } else {
        Err(CoreError::validation(field, "Erwartet ISO-8601 UTC (…Z)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_roundtrip_health_settings_and_validation() {
        let dir = tempfile::tempdir().unwrap();
        let core = AppCore::open(dir.path()).unwrap();

        let health = core.health().unwrap();
        assert_eq!(
            health.schema_version,
            db::migrator::embedded().unwrap().last().unwrap().version
        );
        assert!(health.fts5_available);

        let updated = core
            .update_settings(&SettingsPatch {
                locale: Some(settings::Locale::En),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(updated.locale, settings::Locale::En);
        assert_eq!(core.get_settings().unwrap(), updated);

        let bad = SettingsPatch {
            shortcuts: Some(vec![
                desktop::shortcuts::ShortcutBinding {
                    action: desktop::shortcuts::ShortcutAction::ToggleWindow,
                    accelerator: Some("Ctrl+K".into()),
                },
                desktop::shortcuts::ShortcutBinding {
                    action: desktop::shortcuts::ShortcutAction::FocusCapture,
                    accelerator: Some("Ctrl+K".into()),
                },
            ]),
            ..Default::default()
        };
        assert!(matches!(
            core.update_settings(&bad),
            Err(CoreError::Validation { .. })
        ));

        let state = desktop::window_settings::WindowState {
            normal: Some(desktop::geometry::Rect::new(10, 20, 1200, 780)),
            normal_maximized: false,
        };
        assert_eq!(core.get_window_state().unwrap(), Default::default());
        core.save_window_state(&state).unwrap();
        assert_eq!(core.get_window_state().unwrap(), state);

        assert!(core.list_tasks(&TaskFilter::default()).unwrap().is_empty());
        assert!(core
            .list_events_in_range("2026-01-01T00:00:00.000Z", "2026-02-01T00:00:00.000Z")
            .unwrap()
            .is_empty());
        assert!(matches!(
            core.list_events_in_range("2026-01-01", "2026-02-01T00:00:00Z"),
            Err(CoreError::Validation { .. })
        ));
        assert!(core.parse_quick_input("x", "kein datum", &[]).is_err());
        let preview = core
            .parse_quick_input("Arzt morgen", "2026-12-31T23:30:00+01:00", &[])
            .unwrap();
        assert_eq!(preview.date.as_deref(), Some("2027-01-01"));
    }

    /// Die Schichtregel „Core/DB kennen kein Tauri“ wird hier maschinell geprüft.
    #[test]
    fn core_and_db_do_not_depend_on_tauri() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        // Zur Laufzeit zusammengesetzt, damit dieser Test sich nicht selbst findet.
        let path_needle = ["tau", "ri::"].concat();
        let use_needle = ["use tau", "ri"].concat();
        let mut stack = vec![root.join("core"), root.join("db"), root.join("error.rs")];
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            } else if path.extension().is_some_and(|e| e == "rs") {
                let src = std::fs::read_to_string(&path).unwrap();
                assert!(
                    !src.contains(&path_needle) && !src.contains(&use_needle),
                    "{} importiert tauri",
                    path.display()
                );
            }
        }
    }
}
