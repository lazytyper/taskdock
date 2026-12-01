//! Dünne IPC-Adapter: validieren nichts selbst, delegieren an `AppCore` und
//! mappen `CoreError` → `IpcError`.

mod capture_cmds;
mod event_cmds;
mod note_cmds;
mod reminder_cmds;
mod search_cmds;
mod system_cmds;
mod task_cmds;
mod taxonomy_cmds;

use tauri_specta::{collect_commands, collect_events, Builder, ErrorHandlingMode};

use crate::error::IpcError;
use crate::events::{DomainChanged, ReminderTriggered};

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
            capture_cmds::parse_quick_input,
            task_cmds::list_tasks,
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
            taxonomy_cmds::list_taxonomy,
            taxonomy_cmds::upsert_category,
            search_cmds::search_global,
        ])
        .events(collect_events![DomainChanged, ReminderTriggered])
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
