//! Reine Geometrie für Sidebar-Andocken, Monitorwahl und Wiederherstellen gemerkter
//! Fensterpositionen. Alle Werte sind physische Pixel im virtuellen Desktop-Koordinatensystem.

use serde::{Deserialize, Serialize};
use specta::Type;

use super::window_settings::{clamp_sidebar_width, DockSide};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= f64::from(self.x)
            && py >= f64::from(self.y)
            && px < self.right() as f64
            && py < self.bottom() as f64
    }

    /// Schnittfläche als (Breite, Höhe); `None` bei leerem Schnitt.
    fn intersection_size(&self, other: &Rect) -> Option<(i64, i64)> {
        let left = i64::from(self.x).max(i64::from(other.x));
        let top = i64::from(self.y).max(i64::from(other.y));
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > left && bottom > top).then_some((right - left, bottom - top))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct MonitorGeom {
    pub id: String,
    pub name: Option<String>,
    /// Gesamte Monitorfläche.
    pub rect: Rect,
    /// Nutzbare Fläche ohne Panels/Docks (Fallback: `rect`).
    pub work_area: Rect,
    pub scale_factor: f64,
    pub primary: bool,
}

/// Stabile Kennung eines Monitors: der Name, sonst Größe und Ursprung.
pub fn monitor_id(name: Option<&str>, rect: &Rect) -> String {
    match name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => name.to_string(),
        None => format!("{}x{}@{},{}", rect.width, rect.height, rect.x, rect.y),
    }
}

/// Wählt den Ziel-Monitor: bevorzugte Kennung → Monitor am Ankerpunkt → primär → erster.
pub fn pick_monitor<'a>(
    monitors: &'a [MonitorGeom],
    preferred: Option<&str>,
    anchor: Option<(f64, f64)>,
) -> Option<&'a MonitorGeom> {
    preferred
        .and_then(|id| monitors.iter().find(|m| m.id == id))
        .or_else(|| anchor.and_then(|(x, y)| monitors.iter().find(|m| m.rect.contains(x, y))))
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())
}

/// Rechteck der angedockten Sidebar: volle Höhe der Arbeitsfläche am linken/rechten Rand.
pub fn sidebar_rect(work: &Rect, scale_factor: f64, width_logical: u32, side: DockSide) -> Rect {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let wanted = (f64::from(clamp_sidebar_width(width_logical)) * scale).round() as u32;
    let width = wanted.min(work.width).max(1);
    let x = match side {
        DockSide::Left => work.x,
        DockSide::Right => (work.right() - i64::from(width)) as i32,
    };
    Rect::new(x, work.y, width, work.height)
}

/// Rechnet die physische Breite einer Sidebar zurück in logische Pixel (begrenzt).
pub fn logical_sidebar_width(physical_width: u32, scale_factor: f64) -> u32 {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    clamp_sidebar_width((f64::from(physical_width) / scale).round() as u32)
}

const MIN_VISIBLE_WIDTH: i64 = 100;
const TITLE_STRIP_HEIGHT: u32 = 40;

/// Stellt sicher, dass ein gemerktes Fenster erreichbar ist (z. B. nach dem Abziehen eines
/// Monitors). Liegt die Titelleiste nicht mindestens `100 px` breit auf einem Monitor, wird das
/// Fenster auf dem bevorzugten bzw. primären Monitor zentriert; zu große Fenster werden
/// auf die Arbeitsfläche begrenzt. `None`, wenn keine Monitore bekannt sind.
pub fn fit_visible(
    saved: &Rect,
    monitors: &[MonitorGeom],
    preferred: Option<&str>,
) -> Option<Rect> {
    let target = pick_monitor(monitors, preferred, None)?;
    let strip = Rect::new(
        saved.x,
        saved.y,
        saved.width,
        TITLE_STRIP_HEIGHT.min(saved.height),
    );
    let reachable = monitors.iter().any(|m| {
        strip
            .intersection_size(&m.work_area)
            .is_some_and(|(w, h)| w >= MIN_VISIBLE_WIDTH.min(i64::from(saved.width)) && h >= 1)
    });
    let work = &target.work_area;
    if reachable {
        let owner = monitors
            .iter()
            .find(|m| strip.intersection_size(&m.work_area).is_some())
            .map_or(work, |m| &m.work_area);
        let mut fitted = *saved;
        fitted.width = fitted.width.min(owner.width);
        fitted.height = fitted.height.min(owner.height);
        return Some(fitted);
    }
    let width = saved.width.min(work.width);
    let height = saved.height.min(work.height);
    Some(Rect::new(
        work.x + ((work.width - width) / 2) as i32,
        work.y + ((work.height - height) / 2) as i32,
        width,
        height,
    ))
}

/// Berührt der Mauszeiger den Dock-Rand der Arbeitsfläche (`threshold` Pixel breit)?
pub fn edge_hit(cursor: (f64, f64), work: &Rect, side: DockSide, threshold: u32) -> bool {
    let (cx, cy) = cursor;
    let in_vertical_range = cy >= f64::from(work.y) && cy < work.bottom() as f64;
    if !in_vertical_range {
        return false;
    }
    let t = f64::from(threshold.max(1));
    match side {
        DockSide::Left => cx >= f64::from(work.x) - 1.0 && cx < f64::from(work.x) + t,
        DockSide::Right => cx >= work.right() as f64 - t && cx < work.right() as f64 + 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(id: &str, x: i32, w: u32, primary: bool) -> MonitorGeom {
        let rect = Rect::new(x, 0, w, 1080);
        MonitorGeom {
            id: id.into(),
            name: Some(id.into()),
            rect,
            work_area: Rect::new(x, 30, w, 1050),
            scale_factor: 1.0,
            primary,
        }
    }

    #[test]
    fn sidebar_docks_right_and_left_on_work_area() {
        let work = Rect::new(1920, 30, 1920, 1050);
        let right = sidebar_rect(&work, 1.0, 340, DockSide::Right);
        assert_eq!(right, Rect::new(1920 + 1920 - 340, 30, 340, 1050));
        let left = sidebar_rect(&work, 1.5, 300, DockSide::Left);
        assert_eq!(left, Rect::new(1920, 30, 450, 1050));
    }

    #[test]
    fn sidebar_width_is_clamped() {
        let work = Rect::new(0, 0, 1000, 800);
        assert_eq!(sidebar_rect(&work, 1.0, 5, DockSide::Left).width, 280);
        assert_eq!(sidebar_rect(&work, 1.0, 5000, DockSide::Left).width, 440);
        let tiny = Rect::new(0, 0, 200, 800);
        assert_eq!(sidebar_rect(&tiny, 1.0, 340, DockSide::Right).width, 200);
        assert_eq!(logical_sidebar_width(900, 2.0), 440);
        assert_eq!(logical_sidebar_width(700, 2.0), 350);
    }

    #[test]
    fn pick_monitor_priorities() {
        let ms = [mon("A", 0, 1920, true), mon("B", 1920, 1920, false)];
        assert_eq!(pick_monitor(&ms, Some("B"), None).unwrap().id, "B");
        assert_eq!(
            pick_monitor(&ms, Some("weg"), Some((2000.0, 10.0)))
                .unwrap()
                .id,
            "B"
        );
        assert_eq!(
            pick_monitor(&ms, None, Some((99999.0, 0.0))).unwrap().id,
            "A"
        );
        assert!(pick_monitor(&[], None, None).is_none());
        let no_primary = [mon("X", 0, 800, false)];
        assert_eq!(pick_monitor(&no_primary, None, None).unwrap().id, "X");
    }

    #[test]
    fn monitor_id_prefers_name() {
        let r = Rect::new(10, 20, 800, 600);
        assert_eq!(monitor_id(Some("DP-1"), &r), "DP-1");
        assert_eq!(monitor_id(Some(" "), &r), "800x600@10,20");
        assert_eq!(monitor_id(None, &r), "800x600@10,20");
    }

    #[test]
    fn fit_visible_keeps_reachable_and_rescues_lost_windows() {
        let ms = [mon("A", 0, 1920, true)];
        let ok = Rect::new(100, 100, 1200, 780);
        assert_eq!(fit_visible(&ok, &ms, None), Some(ok));

        // Auf einem inzwischen getrennten zweiten Monitor gespeichert.
        let lost = Rect::new(2500, 200, 1200, 780);
        assert_eq!(
            fit_visible(&lost, &ms, None),
            Some(Rect::new(360, 165, 1200, 780))
        );

        // Zu groß für den Monitor.
        let huge = Rect::new(0, 30, 5000, 4000);
        let fitted = fit_visible(&huge, &ms, None).unwrap();
        assert_eq!((fitted.width, fitted.height), (1920, 1050));

        // Nur ein schmaler Rand ragt noch hinein → unerreichbar.
        let sliver = Rect::new(1900, 100, 1200, 780);
        assert_eq!(
            fit_visible(&sliver, &ms, None),
            Some(Rect::new(360, 165, 1200, 780))
        );
        assert_eq!(fit_visible(&ok, &[], None), None);
    }

    #[test]
    fn edge_hit_detects_dock_edge() {
        let work = Rect::new(0, 30, 1920, 1050);
        assert!(edge_hit((1919.0, 500.0), &work, DockSide::Right, 2));
        assert!(!edge_hit((1700.0, 500.0), &work, DockSide::Right, 2));
        assert!(!edge_hit((1919.0, 10.0), &work, DockSide::Right, 2));
        assert!(edge_hit((0.0, 500.0), &work, DockSide::Left, 2));
        assert!(!edge_hit((0.0, 500.0), &work, DockSide::Right, 2));
    }
}
