//! Fensterverwaltung: Normal-/Sidebar-Modus, Ein-/Ausblenden, Geometrie merken,
//! Rand-Einblenden und das vorgewärmte Quick-Capture-Fenster.

use std::time::Duration;

use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_specta::Event;

use super::state::DesktopState;
use crate::core::desktop::capabilities::FeatureSupport;
use crate::core::desktop::geometry::{
    edge_hit, fit_visible, logical_sidebar_width, monitor_id, pick_monitor, sidebar_rect,
    MonitorGeom, Rect,
};
use crate::core::desktop::window_settings::{
    DockSide, WindowMode, WindowSettings, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH,
};
use crate::core::settings::SettingsPatch;
use crate::core::AppCore;
use crate::events::{DomainChanged, DomainEntity, QuickCaptureOpened};

pub const MAIN: &str = "main";
pub const QUICK_CAPTURE: &str = "quick-capture";

const QUICK_CAPTURE_WIDTH: f64 = 620.0;
const QUICK_CAPTURE_MIN_HEIGHT: f64 = 96.0;
const QUICK_CAPTURE_MAX_HEIGHT: f64 = 560.0;
/// Fokusverlust direkt nach dem Einblenden ist meist ein Compositor-Artefakt, kein Nutzerwunsch.
const FOCUS_LOSS_GRACE: Duration = Duration::from_millis(600);
const GEOMETRY_DEBOUNCE: Duration = Duration::from_millis(500);
const APPLY_SUPPRESSION: Duration = Duration::from_millis(1200);

fn state(app: &AppHandle) -> tauri::State<'_, DesktopState> {
    app.state::<DesktopState>()
}

pub fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

fn window_settings(app: &AppHandle) -> WindowSettings {
    app.try_state::<AppCore>()
        .and_then(|core| core.get_settings().ok())
        .map(|s| s.window)
        .unwrap_or_default()
}

pub fn monitors(app: &AppHandle) -> Vec<MonitorGeom> {
    let primary = app.primary_monitor().ok().flatten();
    let list = app.available_monitors().unwrap_or_default();
    list.iter()
        .map(|m| {
            let pos = m.position();
            let size = m.size();
            let rect = Rect::new(pos.x, pos.y, size.width, size.height);
            let wa = m.work_area();
            let work = Rect::new(wa.position.x, wa.position.y, wa.size.width, wa.size.height);
            MonitorGeom {
                id: monitor_id(m.name().map(String::as_str), &rect),
                name: m.name().cloned(),
                rect,
                work_area: if work.width == 0 || work.height == 0 {
                    rect
                } else {
                    work
                },
                scale_factor: m.scale_factor(),
                primary: primary
                    .as_ref()
                    .is_some_and(|p| p.position() == m.position() && p.size() == m.size()),
            }
        })
        .collect()
}

fn window_center(win: &WebviewWindow) -> Option<(f64, f64)> {
    let pos = win.outer_position().ok()?;
    let size = win.outer_size().ok()?;
    Some((
        f64::from(pos.x) + f64::from(size.width) / 2.0,
        f64::from(pos.y) + f64::from(size.height) / 2.0,
    ))
}

/// Setzt den in den Einstellungen gewählten Modus um. Ändert sich nur eine Option
/// (z. B. „immer im Vordergrund“), bleibt die Fensterposition im Normalmodus unangetastet.
pub fn apply_window_mode(app: &AppHandle) {
    let Some(win) = main_window(app) else { return };
    let st = state(app);
    let settings = window_settings(app);
    let previous = st.applied_mode();
    st.set_window_settings(settings.clone());
    st.suppress_geometry_events(APPLY_SUPPRESSION);

    match settings.mode {
        WindowMode::Normal => {
            apply_normal(app, &win, &settings, previous != Some(WindowMode::Normal))
        }
        WindowMode::Sidebar => {
            if previous == Some(WindowMode::Normal) {
                save_normal_geometry(app, true);
            }
            apply_sidebar(app, &win, &settings);
        }
    }
    st.set_applied_mode(settings.mode);

    if st.capabilities.always_on_top != FeatureSupport::Unsupported {
        if let Err(err) = win.set_always_on_top(settings.always_on_top) {
            tracing::warn!(%err, "Immer-im-Vordergrund konnte nicht gesetzt werden");
        }
    }
}

fn apply_normal(app: &AppHandle, win: &WebviewWindow, settings: &WindowSettings, transition: bool) {
    let _ = win.set_skip_taskbar(false);
    let _ = win.set_max_size(None::<LogicalSize<f64>>);
    let _ = win.set_min_size(Some(LogicalSize::new(900.0, 600.0)));
    let _ = win.set_resizable(true);
    if !transition {
        return;
    }
    let Some(core) = app.try_state::<AppCore>() else {
        return;
    };
    let saved = core.get_window_state().unwrap_or_default();
    let _ = win.unmaximize();
    if let Some(rect) = saved.normal {
        let positioning = state(app).capabilities.window_positioning;
        let target = if positioning {
            fit_visible(&rect, &monitors(app), settings.monitor.as_deref()).unwrap_or(rect)
        } else {
            rect
        };
        let _ = win.set_size(PhysicalSize::new(target.width, target.height));
        if positioning {
            let _ = win.set_position(PhysicalPosition::new(target.x, target.y));
        }
    }
    if saved.normal_maximized {
        let _ = win.maximize();
    }
}

/// Rahmen/Titelleiste des Fensters (Außen- minus Innengröße); 0, solange unbekannt.
fn frame_delta(win: &WebviewWindow) -> (i32, i32) {
    match (win.outer_size(), win.inner_size()) {
        (Ok(outer), Ok(inner)) => (
            outer.width.saturating_sub(inner.width) as i32,
            outer.height.saturating_sub(inner.height) as i32,
        ),
        _ => (0, 0),
    }
}

fn apply_sidebar(app: &AppHandle, win: &WebviewWindow, settings: &WindowSettings) {
    let _ = win.unmaximize();
    let _ = win.set_skip_taskbar(true);
    let _ = win.set_resizable(true);
    let _ = win.set_min_size(Some(LogicalSize::new(f64::from(SIDEBAR_MIN_WIDTH), 320.0)));
    let _ = win.set_max_size(Some(LogicalSize::new(
        f64::from(SIDEBAR_MAX_WIDTH),
        20_000.0,
    )));

    if state(app).capabilities.window_positioning {
        let ms = monitors(app);
        let target = pick_monitor(&ms, settings.monitor.as_deref(), window_center(win));
        if let Some(mon) = target {
            let rect = sidebar_rect(
                &mon.work_area,
                mon.scale_factor,
                settings.sidebar_width,
                settings.side,
            );
            // Die Sidebar soll samt Fensterrahmen in die Arbeitsfläche passen; die Einstellung
            // meint die Breite des Inhalts, `set_size` setzt die Innengröße.
            let (frame_w, frame_h) = frame_delta(win);
            let x = match settings.side {
                DockSide::Left => rect.x,
                DockSide::Right => rect.x - frame_w,
            };
            let _ = win.set_size(PhysicalSize::new(
                rect.width,
                rect.height.saturating_sub(frame_h as u32).max(1),
            ));
            let _ = win.set_position(PhysicalPosition::new(x, rect.y));
            return;
        }
    }
    // Wayland & Co.: Größe ist setzbar, die Position bestimmt der Compositor.
    let scale = win.scale_factor().unwrap_or(1.0);
    let height = win
        .inner_size()
        .map(|s| f64::from(s.height) / scale)
        .unwrap_or(800.0)
        .max(480.0);
    let _ = win.set_size(LogicalSize::new(f64::from(settings.sidebar_width), height));
}

/// Merkt Position/Größe des normalen Fensters. `force` ignoriert die Unterdrückung nach
/// programmatischen Änderungen (z. B. beim Verstecken oder Beenden).
pub fn save_normal_geometry(app: &AppHandle, force: bool) {
    let st = state(app);
    if st.applied_mode() != Some(WindowMode::Normal) || (!force && st.geometry_events_suppressed())
    {
        return;
    }
    let (Some(win), Some(core)) = (main_window(app), app.try_state::<AppCore>()) else {
        return;
    };
    if win.is_minimized().unwrap_or(false) {
        return;
    }
    let mut saved = core.get_window_state().unwrap_or_default();
    let maximized = win.is_maximized().unwrap_or(false);
    saved.normal_maximized = maximized;
    if !maximized {
        let Ok(size) = win.inner_size() else { return };
        if size.width < 200 || size.height < 150 {
            return;
        }
        let (x, y) = if st.capabilities.window_positioning {
            match win.outer_position() {
                Ok(p) => (p.x, p.y),
                Err(_) => return,
            }
        } else {
            (0, 0)
        };
        saved.normal = Some(Rect::new(x, y, size.width, size.height));
    }
    if let Err(err) = core.save_window_state(&saved) {
        tracing::warn!(%err, "Fensterzustand konnte nicht gespeichert werden");
    }
}

fn persist_sidebar_width(app: &AppHandle) {
    let st = state(app);
    if st.applied_mode() != Some(WindowMode::Sidebar) || st.geometry_events_suppressed() {
        return;
    }
    let (Some(win), Some(core)) = (main_window(app), app.try_state::<AppCore>()) else {
        return;
    };
    let Ok(size) = win.inner_size() else { return };
    let width = logical_sidebar_width(size.width, win.scale_factor().unwrap_or(1.0));
    let mut settings = st.window_settings();
    if settings.sidebar_width == width {
        return;
    }
    settings.sidebar_width = width;
    let patch = SettingsPatch {
        window: Some(settings),
        ..Default::default()
    };
    match core.update_settings(&patch) {
        Ok(_) => {
            if let Err(err) =
                DomainChanged::new(DomainEntity::Settings, vec!["window".into()]).emit(app)
            {
                tracing::warn!(%err, "domain:changed konnte nicht gesendet werden");
            }
            apply_window_mode(app);
        }
        Err(err) => tracing::warn!(%err, "Sidebar-Breite konnte nicht gespeichert werden"),
    }
}

/// Entprellt Move/Resize-Ereignisse und führt danach das Speichern aus.
fn schedule_geometry_settle(app: &AppHandle) {
    let generation = state(app).bump_generation();
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(GEOMETRY_DEBOUNCE);
        if state(&app).generation() != generation {
            return;
        }
        match state(&app).applied_mode() {
            Some(WindowMode::Normal) => save_normal_geometry(&app, false),
            Some(WindowMode::Sidebar) => persist_sidebar_width(&app),
            None => {}
        }
    });
}

/// Fokussiert Fenster und WebView; unter GTK holt `present` allein den Tastaturfokus nicht
/// in die WebView, sodass Eingabefelder sonst erst nach einem Klick tippbar wären.
fn focus_window(win: &WebviewWindow) {
    let _ = win.set_focus();
    let webview: &tauri::Webview = win.as_ref();
    let _ = webview.set_focus();
}

pub fn show_main(app: &AppHandle, focus: bool) {
    let Some(win) = main_window(app) else { return };
    let st = state(app);
    if st.applied_mode() == Some(WindowMode::Sidebar) {
        apply_window_mode(app);
    }
    st.mark_main_shown();
    let _ = win.show();
    let _ = win.unminimize();
    if focus {
        focus_window(&win);
    }
    if st.applied_mode() == Some(WindowMode::Sidebar) {
        refit_sidebar_when_mapped(app);
    }
}

/// Die Rahmengröße steht erst fest, wenn der Fenstermanager das Fenster dekoriert hat.
fn refit_sidebar_when_mapped(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        if state(&app).applied_mode() == Some(WindowMode::Sidebar) {
            apply_window_mode(&app);
        }
    });
}

pub fn hide_main(app: &AppHandle) {
    save_normal_geometry(app, true);
    if let Some(win) = main_window(app) {
        let _ = win.hide();
    }
}

/// Blendet ein bzw. aus. Mit `focus_aware` holt ein sichtbares, aber unfokussiertes
/// Fenster zuerst in den Vordergrund (Hotkey/CLI), statt es sofort zu verstecken.
pub fn toggle_main(app: &AppHandle, focus_aware: bool) {
    let Some(win) = main_window(app) else { return };
    let visible = win.is_visible().unwrap_or(false) && !win.is_minimized().unwrap_or(false);
    if !visible || (focus_aware && !win.is_focused().unwrap_or(true)) {
        show_main(app, true);
    } else {
        hide_main(app);
    }
}

pub fn quit_app(app: &AppHandle) {
    state(app).set_quitting();
    save_normal_geometry(app, true);
    app.exit(0);
}

pub fn attach_main_window_events(app: &AppHandle) {
    let Some(win) = main_window(app) else { return };
    let handle = app.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            let st = state(&handle);
            if st.quitting() {
                return;
            }
            if window_settings(&handle).close_to_tray && st.tray_active() {
                api.prevent_close();
                hide_main(&handle);
            } else {
                quit_app(&handle);
            }
        }
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            if !state(&handle).geometry_events_suppressed() {
                schedule_geometry_settle(&handle);
            }
        }
        WindowEvent::Focused(false) => {
            let st = state(&handle);
            let settings = st.window_settings();
            if settings.mode == WindowMode::Sidebar
                && settings.auto_hide
                && st.main_shown_for() > FOCUS_LOSS_GRACE
            {
                hide_main(&handle);
            }
        }
        _ => {}
    });
}

/// Hintergrund-Thread: blendet die ausgeblendete Sidebar ein, sobald der Mauszeiger kurz
/// am Dock-Rand verweilt. Nur wo die Mausposition global lesbar ist (nicht unter Wayland).
pub fn spawn_edge_watcher(app: &AppHandle) {
    const TICK: Duration = Duration::from_millis(100);
    const IDLE_TICK: Duration = Duration::from_millis(500);
    const DWELL_TICKS: u8 = 3;

    let app = app.clone();
    std::thread::spawn(move || {
        let mut armed = false;
        let mut dwell = 0u8;
        loop {
            let st = state(&app);
            let settings = st.window_settings();
            let enabled = st.capabilities.edge_reveal
                && settings.mode == WindowMode::Sidebar
                && settings.edge_reveal
                && !st.quitting();
            if !enabled {
                armed = false;
                dwell = 0;
                std::thread::sleep(IDLE_TICK);
                continue;
            }
            std::thread::sleep(TICK);
            let Some(win) = main_window(&app) else {
                continue;
            };
            if win.is_visible().unwrap_or(true) {
                armed = false;
                dwell = 0;
                continue;
            }
            let Ok(cursor) = app.cursor_position() else {
                continue;
            };
            let ms = monitors(&app);
            let Some(mon) = pick_monitor(&ms, settings.monitor.as_deref(), window_center(&win))
            else {
                continue;
            };
            let edge = Rect::new(
                mon.rect.x,
                mon.work_area.y,
                mon.rect.width,
                mon.work_area.height,
            );
            if edge_hit((cursor.x, cursor.y), &edge, settings.side, 2) {
                if armed {
                    dwell += 1;
                    if dwell >= DWELL_TICKS {
                        armed = false;
                        dwell = 0;
                        show_main(&app, true);
                    }
                }
            } else {
                armed = true;
                dwell = 0;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Quick Capture
// ---------------------------------------------------------------------------

/// Erzeugt das Eingabefenster unsichtbar im Voraus, damit das Einblenden ohne
/// WebView-Kaltstart auskommt.
pub fn ensure_quick_capture(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(win) = app.get_webview_window(QUICK_CAPTURE) {
        return Ok(win);
    }
    let win = WebviewWindowBuilder::new(app, QUICK_CAPTURE, WebviewUrl::App("index.html".into()))
        .title("TaskDock – Schnelleingabe")
        .inner_size(QUICK_CAPTURE_WIDTH, 150.0)
        .resizable(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .build()?;
    let handle = app.clone();
    win.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            if state(&handle).quick_capture_shown_for() > FOCUS_LOSS_GRACE {
                hide_quick_capture(&handle);
            }
        }
    });
    Ok(win)
}

pub fn open_quick_capture(app: &AppHandle) {
    let win = match ensure_quick_capture(app) {
        Ok(win) => win,
        Err(err) => {
            tracing::error!(%err, "Quick-Capture-Fenster konnte nicht erstellt werden");
            return;
        }
    };
    let st = state(app);
    if st.capabilities.window_positioning {
        place_quick_capture(app, &win);
    }
    st.mark_quick_capture_shown();
    let _ = win.show();
    focus_window(&win);
    if let Err(err) = QuickCaptureOpened::default().emit_to(app, QUICK_CAPTURE) {
        tracing::warn!(%err, "quick-capture:opened konnte nicht gesendet werden");
    }
}

fn place_quick_capture(app: &AppHandle, win: &WebviewWindow) {
    let ms = monitors(app);
    let cursor = app.cursor_position().ok().map(|p| (p.x, p.y));
    let preferred = window_settings(app).monitor;
    let target = match cursor {
        Some(_) => pick_monitor(&ms, None, cursor),
        None => pick_monitor(&ms, preferred.as_deref(), None),
    };
    let Some(mon) = target else { return };
    let work = &mon.work_area;
    // `outer_size` ist bei einem noch nie gezeigten Fenster unzuverlässig, daher die Sollbreite.
    let width = (QUICK_CAPTURE_WIDTH * mon.scale_factor).round() as i64;
    let x = i64::from(work.x) + (i64::from(work.width) - width) / 2;
    let y = i64::from(work.y) + i64::from(work.height) / 5;
    let _ = win.set_position(PhysicalPosition::new(x as i32, y as i32));
}

pub fn hide_quick_capture(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(QUICK_CAPTURE) {
        let _ = win.hide();
    }
}

pub fn set_quick_capture_height(app: &AppHandle, height: f64) {
    if let Some(win) = app.get_webview_window(QUICK_CAPTURE) {
        let height = height.clamp(QUICK_CAPTURE_MIN_HEIGHT, QUICK_CAPTURE_MAX_HEIGHT);
        tracing::debug!(height, "Quick-Capture-Höhe");
        let _ = win.set_size(LogicalSize::new(QUICK_CAPTURE_WIDTH, height));
    }
}
