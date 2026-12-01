//! Dünne IPC-Adapter: validieren nichts selbst, delegieren an `AppCore` und
//! mappen `CoreError` → `IpcError`.

mod capture_cmds;
mod event_cmds;
mod note_cmds;
mod search_cmds;
mod system_cmds;
mod task_cmds;

use tauri_specta::{collect_commands, collect_events, Builder, ErrorHandlingMode};

use crate::error::IpcError;
use crate::events::DomainChanged;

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
            note_cmds::list_notes,
            search_cmds::search_global,
        ])
        .events(collect_events![DomainChanged])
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
