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
            "list_notes",
            "search_global",
        ]);
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
            .expect("tauri-build fehlgeschlagen");
    }
}
