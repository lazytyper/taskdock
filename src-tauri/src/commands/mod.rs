//! Dünne IPC-Adapter: validieren nichts selbst, delegieren an `AppCore` und
//! mappen `CoreError` → `IpcError`.

mod capture_cmds;
mod desktop_cmds;
mod event_cmds;
mod link_cmds;
mod note_cmds;
mod reminder_cmds;
mod search_cmds;
mod system_cmds;
mod task_cmds;
mod taxonomy_cmds;

use tauri_specta::{collect_commands, collect_events, Builder, ErrorHandlingMode};

use crate::error::IpcError;
use crate::events::{DomainChanged, QuickCaptureOpened, ReminderTriggered};

pub type CmdResult<T> = Result<T, IpcError>;

#[cfg(any(debug_assertions, test))]
pub const BINDINGS_HEADER: &str =
    "// AUTO-GENERIERT durch tauri-specta (src-tauri/src/commands/mod.rs) – nicht manuell bearbeiten.\n// Neu erzeugen: `pnpm bindings`";

pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .error_handling(ErrorHandlingMode::Result)
        .commands(collect_commands![
            system_cmds::health,
            system_cmds::get_settings,
            system_cmds::update_settings,
            desktop_cmds::get_desktop_status,
            desktop_cmds::list_monitors,
            desktop_cmds::check_shortcuts,
            desktop_cmds::toggle_window,
            desktop_cmds::hide_quick_capture,
            desktop_cmds::set_quick_capture_height,
            desktop_cmds::get_autostart,
            desktop_cmds::set_autostart,
            capture_cmds::parse_quick_input,
            capture_cmds::submit_quick_input,
            capture_cmds::get_task_input_line,
            task_cmds::list_tasks,
            task_cmds::get_task,
            task_cmds::create_task,
            task_cmds::create_task_from_note,
            task_cmds::update_task,
            task_cmds::complete_task,
            task_cmds::reopen_task,
            task_cmds::archive_task,
            task_cmds::delete_task,
            task_cmds::duplicate_task,
            task_cmds::schedule_task_dates,
            task_cmds::set_task_pinned,
            task_cmds::reorder_task,
            task_cmds::add_subtask,
            task_cmds::update_subtask,
            task_cmds::delete_subtask,
            task_cmds::get_undo_state,
            task_cmds::undo_last_change,
            task_cmds::redo_last_change,
            event_cmds::list_events_in_range,
            event_cmds::get_event,
            event_cmds::create_event,
            event_cmds::update_event,
            event_cmds::delete_event,
            event_cmds::import_ics_file,
            event_cmds::export_ics_file,
            event_cmds::system_time_zone,
            reminder_cmds::list_missed_reminders,
            reminder_cmds::list_pending_reminders,
            reminder_cmds::snooze_reminder,
            reminder_cmds::dismiss_reminder,
            note_cmds::list_notes,
            note_cmds::get_note,
            note_cmds::create_note,
            note_cmds::update_note,
            note_cmds::delete_note,
            note_cmds::set_note_category,
            note_cmds::set_note_tags,
            note_cmds::set_note_links,
            note_cmds::list_linked_notes,
            note_cmds::list_link_targets,
            link_cmds::list_links,
            link_cmds::get_link,
            link_cmds::create_link,
            link_cmds::update_link,
            link_cmds::delete_link,
            link_cmds::set_link_tags,
            link_cmds::set_link_relations,
            link_cmds::list_link_relation_targets,
            link_cmds::create_note_from_link,
            link_cmds::create_task_from_link,
            link_cmds::classify_link_url,
            taxonomy_cmds::list_taxonomy,
            taxonomy_cmds::upsert_category,
            search_cmds::search_global,
        ])
        .events(collect_events![
            DomainChanged,
            QuickCaptureOpened,
            ReminderTriggered
        ])
}

#[cfg(test)]
mod tests {
    use specta_typescript::Typescript;

    /// Erzeugt `src/lib/bindings.ts`. CI prüft per `git diff --exit-code`, dass die
    /// eingecheckten Bindings zum Rust-Code passen.
    #[test]
    fn export_bindings() {
        let target = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/bindings.ts");
        super::specta_builder()
            .export(Typescript::default().header(super::BINDINGS_HEADER), target)
            .expect("Bindings-Export fehlgeschlagen");
    }
}
