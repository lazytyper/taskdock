fn main() {
    // include_dir! verfolgt Dateiänderungen auf stable nicht selbst.
    println!("cargo:rerun-if-changed=migrations");

    #[cfg(feature = "desktop")]
    {
        // Jeder App-Command muss hier registriert sein, damit Tauri dafür eine
        // `allow-<command>`-Permission erzeugt. Freigegeben wird er erst über
        // eine Capability in `capabilities/`.
        let manifest = tauri_build::AppManifest::new().commands(&[
            "health",
            "get_settings",
            "update_settings",
            "get_desktop_status",
            "list_monitors",
            "check_shortcuts",
            "toggle_window",
            "hide_quick_capture",
            "set_quick_capture_height",
            "get_autostart",
            "set_autostart",
            "parse_quick_input",
            "submit_quick_input",
            "get_task_input_line",
            "list_tasks",
            "get_task",
            "create_task",
            "create_task_from_note",
            "update_task",
            "complete_task",
            "reopen_task",
            "archive_task",
            "delete_task",
            "duplicate_task",
            "set_task_pinned",
            "reorder_task",
            "add_subtask",
            "update_subtask",
            "delete_subtask",
            "get_undo_state",
            "undo_last_change",
            "redo_last_change",
            "list_events_in_range",
            "get_event",
            "create_event",
            "update_event",
            "delete_event",
            "import_ics_file",
            "export_ics_file",
            "system_time_zone",
            "list_missed_reminders",
            "list_pending_reminders",
            "snooze_reminder",
            "dismiss_reminder",
            "list_notes",
            "get_note",
            "create_note",
            "update_note",
            "delete_note",
            "set_note_category",
            "set_note_tags",
            "set_note_links",
            "list_linked_notes",
            "list_link_targets",
            "list_taxonomy",
            "upsert_category",
            "search_global",
        ]);
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
            .expect("tauri-build fehlgeschlagen");
    }
}
