//! Tauri-/OS-spezifische Integration: App-Start, State-Wiring.

use tauri::Manager;
use tracing_subscriber::EnvFilter;

mod reminder_worker;

use crate::commands;
use crate::core::AppCore;

fn init_tracing() {
    let filter = EnvFilter::try_from_env("TASKDOCK_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

pub fn run() {
    init_tracing();
    let builder = commands::specta_builder();

    #[cfg(debug_assertions)]
    if let Err(err) = builder.export(
        specta_typescript::Typescript::default().header(commands::BINDINGS_HEADER),
        concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/bindings.ts"),
    ) {
        tracing::warn!(%err, "TypeScript-Bindings konnten nicht exportiert werden");
    }

    tauri::Builder::default()
<<<<<<< HEAD
        .plugin(tauri_plugin_opener::init())
=======
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
>>>>>>> 0c4a450 (IPC-Commands, Reminder-Scheduler, Benachrichtigungen, Dialoge, Bindings)
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            let data_dir = app.path().app_data_dir()?;
            tracing::info!(path = %data_dir.display(), "Öffne Datenbank");
            let core = AppCore::open(&data_dir).inspect_err(|err| {
                tracing::error!(%err, "Datenbank konnte nicht geöffnet werden");
            })?;
            app.manage(core);
            reminder_worker::spawn(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("TaskDock konnte nicht gestartet werden");
}
