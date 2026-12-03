//! Tauri-/OS-spezifische Integration: App-Start, State-Wiring, Fenster, Tray, Hotkeys.

mod hotkeys;
mod platform;
mod state;
mod tray;
mod windows;

use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;
use tracing_subscriber::EnvFilter;

mod reminder_worker;

use crate::commands;
use crate::core::desktop::capabilities::{DisplayServer, FeatureSupport};
use crate::core::desktop::cli::{self, CliAction, CliRequest};
use crate::core::desktop::status::DesktopStatus;
use crate::core::desktop::webview_compat;
use crate::core::settings::SettingsPatch;
use crate::core::AppCore;

pub use state::DesktopState;
pub use windows::{
    hide_quick_capture, monitors, open_quick_capture, set_quick_capture_height, toggle_main,
};

fn init_tracing() {
    let filter = EnvFilter::try_from_env("TASKDOCK_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

/// Führt CLI-Aktionen in der laufenden Instanz aus. Ohne Aktion wird das Hauptfenster
/// nach vorn geholt (zweiter Start der App).
fn handle_cli(app: &AppHandle, request: &CliRequest) {
    for flag in &request.unknown {
        tracing::warn!(flag, "Unbekanntes Kommandozeilen-Argument ignoriert");
    }
    if request.actions.is_empty() {
        if !request.autostart {
            windows::show_main(app, true);
        }
        return;
    }
    for action in &request.actions {
        match action {
            CliAction::ToggleSidebar => windows::toggle_main(app, true),
            CliAction::QuickCapture => windows::open_quick_capture(app),
            CliAction::ShowMain => windows::show_main(app, true),
        }
    }
}

/// Wendet geänderte Einstellungen auf Fenster, Hotkeys und Tray an.
pub fn apply_settings_patch(app: &AppHandle, patch: &SettingsPatch) {
    if patch.window.is_some() {
        windows::apply_window_mode(app);
    }
    if patch.shortcuts.is_some() {
        hotkeys::register_all(app);
    }
    if patch.locale.is_some() {
        tray::refresh_labels(app);
    }
}

pub fn status(app: &AppHandle) -> DesktopStatus {
    let state = app.state::<DesktopState>();
    DesktopStatus {
        capabilities: state.capabilities.clone(),
        tray: state.tray_state(),
        shortcuts: state.shortcuts(),
    }
}

fn apply_webview_compat(capabilities: &crate::core::desktop::capabilities::DesktopCapabilities) {
    let nvidia = platform::nvidia_likely();
    let actions = webview_compat::plan(capabilities.display_server, nvidia, |key| {
        std::env::var(key).ok()
    });
    if actions.is_empty() {
        return;
    }
    webview_compat::apply(&actions);
    for action in &actions {
        tracing::info!(
            key = action.key,
            value = action.value,
            reason = action.reason,
            nvidia_likely = nvidia,
            "WebView-Kompatibilität gesetzt"
        );
    }
}

fn print_startup_failure(err: &tauri::Error, display_server: DisplayServer) {
    tracing::error!(%err, "TaskDock konnte nicht gestartet werden");
    eprintln!("error: TaskDock konnte nicht gestartet werden: {err}");
    if matches!(
        display_server,
        DisplayServer::Wayland | DisplayServer::Xwayland
    ) {
        eprintln!(
            "Hinweis: Unter Wayland beendet WebKitGTK bei manchen GPU-Treibern (v. a. NVIDIA)\n\
             die App abrupt (oft während der WebView-Erzeugung, ohne Rust-Panic).\n\
             Vite-/esbuild-Meldungen und „page reload bindings.ts“ sind Folgen, keine Ursache.\n\
             Erneut versuchen mit:\n\
               WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri:dev\n\
               WEBKIT_DISABLE_COMPOSITING_MODE=1 pnpm tauri:dev\n\
               TASKDOCK_FORCE_X11=1 pnpm tauri:dev\n\
             oder: GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 pnpm tauri:dev"
        );
    }
}

/// Schreibt `bindings.ts` nur bei inhaltlicher Änderung – verhindert Vite-Full-Reload
/// beim jedem Dev-Start und die irreführende Korrelation mit dem WebView-Crash.
#[cfg(debug_assertions)]
fn export_bindings_if_changed(specta: &tauri_specta::Builder<tauri::Wry>) {
    use std::fs;
    use std::path::PathBuf;

    let path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../src/lib/bindings.ts"
    ));
    let tmp = path.with_extension("ts.exporting");
    let typescript = specta_typescript::Typescript::default().header(commands::BINDINGS_HEADER);
    if let Err(err) = specta.export(typescript, &tmp) {
        tracing::warn!(%err, "TypeScript-Bindings konnten nicht exportiert werden");
        let _ = fs::remove_file(&tmp);
        return;
    }
    let new_bytes = match fs::read(&tmp) {
        Ok(b) => b,
        Err(err) => {
            tracing::warn!(%err, "Exportierte Bindings konnten nicht gelesen werden");
            return;
        }
    };
    let unchanged = fs::read(&path).is_ok_and(|old| old == new_bytes);
    if unchanged {
        let _ = fs::remove_file(&tmp);
        tracing::debug!(path = %path.display(), "TypeScript-Bindings unverändert");
        return;
    }
    if let Err(err) = fs::rename(&tmp, &path) {
        tracing::warn!(%err, "TypeScript-Bindings konnten nicht aktualisiert werden");
        let _ = fs::remove_file(&tmp);
        return;
    }
    tracing::info!(path = %path.display(), "TypeScript-Bindings aktualisiert");
}

pub fn run() {
    init_tracing();
    let capabilities = platform::detect_capabilities();
    tracing::info!(display_server = ?capabilities.display_server, "Desktop-Sitzung erkannt");
    // Vor Builder/WebView: Wayland-/NVIDIA-Workarounds (sonst stirbt der Prozess oft still).
    apply_webview_compat(&capabilities);
    let display_server = capabilities.display_server;
    let startup = cli::parse_args(std::env::args());
    let specta = commands::specta_builder();

    #[cfg(debug_assertions)]
    export_bindings_if_changed(&specta);

    tracing::info!("Baue Tauri-Shell (WebView-Init)…");
    let mut builder = tauri::Builder::default()
        // Muss als erstes Plugin registriert werden.
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            tracing::info!("Start an laufende TaskDock-Instanz übergeben");
            handle_cli(app, &cli::parse_args(argv));
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![cli::FLAG_AUTOSTART]),
        ));
    // Unter Wayland gibt es keine globalen Hotkeys; das Plugin würde dort nur eine
    // wirkungslose X11-Verbindung aufbauen.
    if capabilities.global_shortcuts != FeatureSupport::Unsupported {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }

    let app = match builder
        .manage(DesktopState::new(capabilities))
        .invoke_handler(specta.invoke_handler())
        .setup(move |app| {
            specta.mount_events(app);
            let data_dir = app.path().app_data_dir()?;
            tracing::info!(path = %data_dir.display(), "Öffne Datenbank");
            let core = AppCore::open(&data_dir).inspect_err(|err| {
                tracing::error!(%err, "Datenbank konnte nicht geöffnet werden");
            })?;
            app.manage(core);
            reminder_worker::spawn(app.handle().clone());

            let handle = app.handle().clone();
            let tray_active = tray::setup(&handle);
            handle.state::<DesktopState>().set_tray_active(tray_active);

            windows::apply_window_mode(&handle);
            windows::attach_main_window_events(&handle);
            windows::spawn_edge_watcher(&handle);
            if let Err(err) = windows::ensure_quick_capture(&handle) {
                tracing::warn!(%err, "Quick-Capture-Fenster konnte nicht vorgewärmt werden");
            }
            hotkeys::register_all(&handle);

            // Autostart startet im Tray, sofern es einen gibt; sonst wäre die App unsichtbar.
            let start_hidden = startup.autostart && tray_active;
            let mut request = startup.clone();
            request.autostart = start_hidden;
            if request.actions.is_empty() && !start_hidden {
                windows::show_main(&handle, true);
            } else {
                handle_cli(&handle, &request);
            }
            tracing::info!("Desktop-Setup abgeschlossen");
            Ok(())
        })
        .build(tauri::generate_context!())
    {
        Ok(app) => {
            tracing::info!("Tauri-Shell bereit, Event-Loop startet");
            app
        }
        Err(err) => {
            print_startup_failure(&err, display_server);
            std::process::exit(1);
        }
    };

    app.run(|app, event| {
        if let RunEvent::ExitRequested { .. } = event {
            windows::save_normal_geometry(app, true);
        }
    });
}

/// Aktueller Autostart-Zustand; `None`, wenn er sich nicht ermitteln lässt.
pub fn autostart_enabled(app: &AppHandle) -> Option<bool> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().ok()
}

pub fn set_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|err| err.to_string())
}
