//! Pure geometry for widget placement across monitors with mixed DPI.
//!
//! Persisted rects are *logical* pixels relative to their monitor's top-left corner;
//! window APIs work in *physical* virtual-screen pixels.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }

    fn distance_sq_to(&self, px: f64, py: f64) -> f64 {
        let dx = (self.x - px).max(0.0).max(px - (self.x + self.w));
        let dy = (self.y - py).max(0.0).max(py - (self.y + self.h));
        dx * dx + dy * dy
    }
}

/// Physical geometry of one monitor.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorGeom {
    pub name: String,
    /// Full monitor bounds, physical.
    pub bounds: Rect,
    /// Work area (without taskbar), physical.
    pub work: Rect,
    pub scale: f64,
}

/// Monitor-relative logical rect -> physical virtual-screen rect, kept inside the work area.
pub fn to_physical(rel: Rect, mon: &MonitorGeom) -> Rect {
    let s = mon.scale;
    let w = (rel.w * s).round().min(mon.work.w).max(1.0);
    let h = (rel.h * s).round().min(mon.work.h).max(1.0);
    let x = (mon.bounds.x + rel.x * s).round();
    let y = (mon.bounds.y + rel.y * s).round();
    let x = x.clamp(mon.work.x, mon.work.x + mon.work.w - w);
    let y = y.clamp(mon.work.y, mon.work.y + mon.work.h - h);
    Rect::new(x, y, w, h)
}

/// Physical virtual-screen rect -> logical rect relative to `mon`.
pub fn to_relative(phys: Rect, mon: &MonitorGeom) -> Rect {
    let s = mon.scale;
    Rect::new(
        (phys.x - mon.bounds.x) / s,
        (phys.y - mon.bounds.y) / s,
        phys.w / s,
        phys.h / s,
    )
}

pub fn snap(v: f64, grid: f64) -> f64 {
    if grid <= 1.0 {
        v.round()
    } else {
        (v / grid).round() * grid
    }
}

/// Snap position and size to the grid, never shrinking below `grid`.
pub fn snap_rect(r: Rect, grid: f64) -> Rect {
    Rect::new(
        snap(r.x, grid),
        snap(r.y, grid),
        snap(r.w, grid).max(grid),
        snap(r.h, grid).max(grid),
    )
}

/// Monitor containing the point, else the nearest one.
pub fn pick_monitor(monitors: &[MonitorGeom], px: f64, py: f64) -> Option<usize> {
    monitors
        .iter()
        .position(|m| m.bounds.contains(px, py))
        .or_else(|| {
            monitors
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    a.1.bounds
                        .distance_sq_to(px, py)
                        .total_cmp(&b.1.bounds.distance_sq_to(px, py))
                })
                .map(|(i, _)| i)
        })
}

/// Find a free monitor-relative logical slot of size `w`x`h`, scanning rows from the
/// top-left of the work area. Falls back to the work-area origin when the screen is full.
pub fn find_free_slot(mon: &MonitorGeom, taken: &[Rect], w: f64, h: f64, grid: f64) -> Rect {
    let grid = grid.max(1.0);
    let gap = grid;
    let s = mon.scale;
    let area = Rect::new(
        (mon.work.x - mon.bounds.x) / s,
        (mon.work.y - mon.bounds.y) / s,
        mon.work.w / s,
        mon.work.h / s,
    );
    let start_x = snap(area.x + gap, grid).max(area.x);
    let start_y = snap(area.y + gap, grid).max(area.y);
    let mut y = start_y;
    while y + h <= area.y + area.h {
        let mut x = start_x;
        while x + w <= area.x + area.w {
            let candidate = Rect::new(x, y, w, h);
            let padded = Rect::new(x - gap / 2.0, y - gap / 2.0, w + gap, h + gap);
            if !taken.iter().any(|t| t.intersects(&padded)) {
                return candidate;
            }
            x += grid;
        }
        y += grid;
    }
    Rect::new(start_x, start_y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primary() -> MonitorGeom {
        // 2560x1600 @150%, taskbar 72px at the bottom.
        MonitorGeom {
            name: "\\\\.\\DISPLAY1".into(),
            bounds: Rect::new(0.0, 0.0, 2560.0, 1600.0),
            work: Rect::new(0.0, 0.0, 2560.0, 1528.0),
            scale: 1.5,
        }
    }

    fn above() -> MonitorGeom {
        // 4K @100% placed above the primary.
        MonitorGeom {
            name: "\\\\.\\DISPLAY3".into(),
            bounds: Rect::new(0.0, -2160.0, 3840.0, 2160.0),
            work: Rect::new(0.0, -2160.0, 3840.0, 2160.0),
            scale: 1.0,
        }
    }

    #[test]
    fn relative_physical_round_trip_on_scaled_monitor() {
        let m = primary();
        let rel = Rect::new(40.0, 60.0, 200.0, 120.0);
        let phys = to_physical(rel, &m);
        assert_eq!(phys, Rect::new(60.0, 90.0, 300.0, 180.0));
        assert_eq!(to_relative(phys, &m), rel);
    }

    #[test]
    fn relative_physical_on_negative_origin_monitor() {
        let m = above();
        let rel = Rect::new(100.0, 100.0, 300.0, 300.0);
        let phys = to_physical(rel, &m);
        assert_eq!(phys, Rect::new(100.0, -2060.0, 300.0, 300.0));
        assert_eq!(to_relative(phys, &m), rel);
    }

    #[test]
    fn to_physical_clamps_into_work_area() {
        let m = primary();
        // Saved on a bigger screen: far off to the right and below the taskbar.
        let phys = to_physical(Rect::new(5000.0, 1050.0, 200.0, 200.0), &m);
        assert_eq!(phys.x, 2560.0 - 300.0);
        assert_eq!(phys.y, 1528.0 - 300.0);
        // Oversized widget is shrunk to the work area.
        let big = to_physical(Rect::new(0.0, 0.0, 4000.0, 4000.0), &m);
        assert_eq!((big.w, big.h), (2560.0, 1528.0));
    }

    #[test]
    fn snapping() {
        assert_eq!(snap(29.0, 20.0), 20.0);
        assert_eq!(snap(31.0, 20.0), 40.0);
        assert_eq!(snap(-29.0, 20.0), -20.0);
        assert_eq!(snap(12.4, 0.0), 12.0);
        let r = snap_rect(Rect::new(9.0, 11.0, 5.0, 231.0), 20.0);
        assert_eq!(r, Rect::new(0.0, 20.0, 20.0, 240.0));
    }

    #[test]
    fn picks_containing_or_nearest_monitor() {
        let ms = [primary(), above()];
        assert_eq!(pick_monitor(&ms, 100.0, 100.0), Some(0));
        assert_eq!(pick_monitor(&ms, 100.0, -100.0), Some(1));
        // Right of the primary, below the 4K one: nearest is the primary.
        assert_eq!(pick_monitor(&ms, 3000.0, 800.0), Some(0));
        assert_eq!(pick_monitor(&[], 0.0, 0.0), None);
    }

    #[test]
    fn free_slot_avoids_existing_widgets() {
        let m = primary();
        let first = find_free_slot(&m, &[], 200.0, 200.0, 20.0);
        assert_eq!((first.x, first.y), (20.0, 20.0));
        let second = find_free_slot(&m, &[first], 200.0, 200.0, 20.0);
        assert!(!second.intersects(&first));
        assert_eq!(second.y, 20.0);
        assert!(second.x >= first.x + first.w + 20.0);
    }

    #[test]
    fn free_slot_falls_back_when_full() {
        let m = primary();
        let all = Rect::new(0.0, 0.0, 10_000.0, 10_000.0);
        let r = find_free_slot(&m, &[all], 200.0, 200.0, 20.0);
        assert_eq!((r.x, r.y), (20.0, 20.0));
    }
}
