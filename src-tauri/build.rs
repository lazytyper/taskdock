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
            "parse_quick_input",
            "list_tasks",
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
