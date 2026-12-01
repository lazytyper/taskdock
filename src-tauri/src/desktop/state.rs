//! Geteilter Laufzeitzustand der Desktop-Integration (in Tauri als State verwaltet).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::core::desktop::capabilities::DesktopCapabilities;
use crate::core::desktop::status::{ShortcutRegistration, TrayState};
use crate::core::desktop::window_settings::{WindowMode, WindowSettings};

struct Inner {
    shortcuts: Vec<ShortcutRegistration>,
    applied_mode: Option<WindowMode>,
    suppress_until: Instant,
    main_shown: Instant,
    quick_capture_shown: Instant,
    window: WindowSettings,
}

pub struct DesktopState {
    pub capabilities: DesktopCapabilities,
    tray_active: AtomicBool,
    quitting: AtomicBool,
    generation: AtomicU64,
    inner: Mutex<Inner>,
}

impl DesktopState {
    pub fn new(capabilities: DesktopCapabilities) -> Self {
        let now = Instant::now();
        Self {
            capabilities,
            tray_active: AtomicBool::new(false),
            quitting: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            inner: Mutex::new(Inner {
                shortcuts: Vec::new(),
                applied_mode: None,
                suppress_until: now,
                main_shown: now,
                quick_capture_shown: now,
                window: WindowSettings::default(),
            }),
        }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn tray_active(&self) -> bool {
        self.tray_active.load(Ordering::Relaxed)
    }

    pub fn set_tray_active(&self, active: bool) {
        self.tray_active.store(active, Ordering::Relaxed);
    }

    pub fn tray_state(&self) -> TrayState {
        if self.tray_active() {
            TrayState::Active
        } else {
            TrayState::Unavailable
        }
    }

    pub fn quitting(&self) -> bool {
        self.quitting.load(Ordering::Relaxed)
    }

    pub fn set_quitting(&self) {
        self.quitting.store(true, Ordering::Relaxed);
    }

    /// Erhöht den Zähler für entprellte Aufgaben und gibt den neuen Wert zurück.
    pub fn bump_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    pub fn shortcuts(&self) -> Vec<ShortcutRegistration> {
        self.inner().shortcuts.clone()
    }

    pub fn set_shortcuts(&self, shortcuts: Vec<ShortcutRegistration>) {
        self.inner().shortcuts = shortcuts;
    }

    pub fn applied_mode(&self) -> Option<WindowMode> {
        self.inner().applied_mode
    }

    pub fn set_applied_mode(&self, mode: WindowMode) {
        self.inner().applied_mode = Some(mode);
    }

    /// Ignoriert Move/Resize-Ereignisse, die durch programmatische Änderungen entstehen.
    pub fn suppress_geometry_events(&self, duration: Duration) {
        self.inner().suppress_until = Instant::now() + duration;
    }

    pub fn geometry_events_suppressed(&self) -> bool {
        Instant::now() < self.inner().suppress_until
    }

    pub fn mark_main_shown(&self) {
        self.inner().main_shown = Instant::now();
    }

    pub fn main_shown_for(&self) -> Duration {
        self.inner().main_shown.elapsed()
    }

    pub fn mark_quick_capture_shown(&self) {
        self.inner().quick_capture_shown = Instant::now();
    }

    pub fn quick_capture_shown_for(&self) -> Duration {
        self.inner().quick_capture_shown.elapsed()
    }

    pub fn window_settings(&self) -> WindowSettings {
        self.inner().window.clone()
    }

    pub fn set_window_settings(&self, settings: WindowSettings) {
        self.inner().window = settings;
    }
}
