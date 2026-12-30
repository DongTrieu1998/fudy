//! Where the notes go. Pure arithmetic, so it can be unit tested without a screen.
//!
//! Sizes and offsets are in logical (CSS) pixels, monitor rectangles in physical pixels.

use std::collections::BTreeMap;

/// Size of the paper, the same as `.note` in `scene.css`.
const PAPER: (f64, f64) = (240.0, 200.0);
/// Transparent space around the paper, just enough for its shadow to fade out.
pub const MARGIN_LEFT: f64 = 10.0;
pub const MARGIN_TOP: f64 = 4.0;
const MARGIN_RIGHT: f64 = 22.0;
const MARGIN_BOTTOM: f64 = 28.0;
/// Size of a note window in approach A: the paper and its margins.
pub const WINDOW: (f64, f64) = (
    PAPER.0 + MARGIN_LEFT + MARGIN_RIGHT,
    PAPER.1 + MARGIN_TOP + MARGIN_BOTTOM,
);

/// Where a dragged note window goes, so that the point it was grabbed by stays
/// under the pointer. The pointer is in physical pixels; `grab` is in CSS pixels
/// of the window and `ratio` is how many physical pixels one of those is.
pub fn dragged_to(pointer: (f64, f64), grab: (f64, f64), ratio: f64) -> (i32, i32) {
    let along = |pointer: f64, grab: f64| (pointer - grab * ratio).round() as i32;
    (along(pointer.0, grab.0), along(pointer.1, grab.1))
}

/// The work area of a monitor.
#[derive(Clone, Copy, Debug)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

impl WorkArea {
    pub fn logical_size(&self) -> (f64, f64) {
        (
            f64::from(self.width) / self.scale,
            f64::from(self.height) / self.scale,
        )
    }
}

/// Where one note goes: the top left corner of its window, margins included,
/// relative to the work area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub note: u32,
    pub monitor: usize,
    pub x: f64,
    pub y: f64,
}

impl Placement {
    /// The same corner on the desktop, in physical pixels.
    pub fn physical_origin(&self, area: &WorkArea) -> (i32, i32) {
        // Rounding down keeps a note at the far edge inside the work area.
        (
            area.x + (self.x * area.scale).floor() as i32,
            area.y + (self.y * area.scale).floor() as i32,
        )
    }
}

/// Deals the notes to the monitors in turn and lays out each monitor's share.
pub fn arrange(count: u32, areas: &[WorkArea]) -> Vec<Placement> {
    let mut placements = Vec::new();
    for (monitor, area) in areas.iter().enumerate() {
        let notes: Vec<u32> = (0..count)
            .filter(|note| *note as usize % areas.len() == monitor)
            .collect();
        let positions = grid(notes.len(), area.logical_size());
        for (note, (x, y)) in notes.into_iter().zip(positions) {
            placements.push(Placement {
                note,
                monitor,
                x,
                y,
            });
        }
    }
    placements
}

/// The monitors that got a note, each with its share. A monitor without one
/// needs no overlay.
pub fn by_monitor(placements: &[Placement]) -> BTreeMap<usize, Vec<Placement>> {
    let mut shares: BTreeMap<usize, Vec<Placement>> = BTreeMap::new();
    for placement in placements {
        shares
            .entry(placement.monitor)
            .or_default()
            .push(*placement);
    }
    shares
}

/// Distance between neighbours when `cells` windows share `room`: a whole window
/// if they fit side by side, less if they have to overlap.
fn step(cells: usize, room: f64, window: f64) -> f64 {
    if cells < 2 {
        window
    } else {
        ((room - window) / (cells - 1) as f64).clamp(0.0, window)
    }
}

/// Picks the grid in which the windows overlap the least.
fn grid(count: usize, (width, height): (f64, f64)) -> Vec<(f64, f64)> {
    let mut best = (f64::MIN, 1, (0.0, 0.0));
    for columns in 1..=count {
        let step_x = step(columns, width, WINDOW.0);
        let step_y = step(count.div_ceil(columns), height, WINDOW.1);
        let visible = (step_x / WINDOW.0).min(step_y / WINDOW.1);
        // `>=` prefers more columns among equals, so rows fill from left to right.
        if visible >= best.0 {
            best = (visible, columns, (step_x, step_y));
        }
    }
    let (_, columns, (step_x, step_y)) = best;
    (0..count)
        .map(|i| ((i % columns) as f64 * step_x, (i / columns) as f64 * step_y))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i32, y: i32, width: u32, height: u32, scale: f64) -> WorkArea {
        WorkArea {
            x,
            y,
            width,
            height,
            scale,
        }
    }

    fn assert_inside(placements: &[Placement], areas: &[WorkArea]) {
        for p in placements {
            let a = &areas[p.monitor];
            let (x, y) = p.physical_origin(a);
            let right = f64::from(x) + WINDOW.0 * a.scale;
            let bottom = f64::from(y) + WINDOW.1 * a.scale;
            assert!(x >= a.x && y >= a.y, "{p:?} starts outside {a:?}");
            assert!(
                right <= f64::from(a.x) + f64::from(a.width) + 0.01
                    && bottom <= f64::from(a.y) + f64::from(a.height) + 0.01,
                "{p:?} ends outside {a:?}"
            );
        }
    }

    /// The smallest distance between two notes on a monitor, along the axis
    /// that separates them best.
    fn closest_pair(placements: &[Placement]) -> f64 {
        let mut closest = f64::MAX;
        for (i, a) in placements.iter().enumerate() {
            for b in &placements[i + 1..] {
                if a.monitor == b.monitor {
                    closest = closest.min((a.x - b.x).abs().max((a.y - b.y).abs()));
                }
            }
        }
        closest
    }

    #[test]
    fn one_note_sits_in_the_corner() {
        let areas = [area(0, 0, 1920, 1040, 1.0)];
        let placements = arrange(1, &areas);
        assert_eq!(placements.len(), 1);
        assert_inside(&placements, &areas);
    }

    #[test]
    fn ten_notes_do_not_touch_on_a_large_screen() {
        let areas = [area(0, 0, 1920, 1040, 1.0)];
        let placements = arrange(10, &areas);
        assert_eq!(placements.len(), 10);
        assert!(closest_pair(&placements) >= WINDOW.1);
        assert_inside(&placements, &areas);
    }

    #[test]
    fn thirty_notes_keep_a_visible_strip_each() {
        for areas in [
            [area(0, 0, 1920, 1040, 1.0)],
            [area(0, 0, 1024, 720, 1.0)],
            [area(0, 0, 800, 560, 1.0)],
        ] {
            let placements = arrange(30, &areas);
            assert_eq!(placements.len(), 30);
            // More than the title row of the note underneath stays in sight.
            assert!(closest_pair(&placements) >= 50.0, "{areas:?}");
            assert_inside(&placements, &areas);
        }
    }

    #[test]
    fn a_screen_smaller_than_a_note_still_gets_every_note() {
        let placements = arrange(10, &[area(0, 0, 200, 150, 1.0)]);
        assert_eq!(placements.len(), 10);
        assert!(placements.iter().all(|p| p.x == 0.0 && p.y == 0.0));
    }

    #[test]
    fn monitor_left_of_and_above_the_primary_one() {
        let areas = [area(-2560, -300, 2560, 1400, 1.0)];
        let placements = arrange(10, &areas);
        assert_eq!(placements[0].physical_origin(&areas[0]), (-2560, -300));
        assert_inside(&placements, &areas);
    }

    #[test]
    fn scaled_monitors_are_laid_out_in_logical_pixels() {
        for scale in [1.0, 1.5, 2.0] {
            let areas = [area(0, 0, 1920, 1040, scale)];
            let placements = arrange(30, &areas);
            assert_inside(&placements, &areas);
            let widest = placements.iter().map(|p| p.x).fold(0.0, f64::max);
            // The notes spread over the logical width, not the physical one.
            assert!(
                widest > 1920.0 / scale - 2.0 * WINDOW.0 && widest <= 1920.0 / scale - WINDOW.0
            );
        }
    }

    #[test]
    fn a_monitor_without_notes_gets_no_share() {
        let areas = [area(0, 0, 1920, 1040, 1.0), area(1920, 0, 1920, 1040, 1.0)];
        let shares = by_monitor(&arrange(1, &areas));
        assert_eq!(shares.keys().copied().collect::<Vec<_>>(), [0]);
        assert_eq!(by_monitor(&arrange(3, &areas))[&1].len(), 1);
    }

    #[test]
    fn notes_are_dealt_to_the_monitors_in_turn() {
        let areas = [area(0, 0, 1920, 1040, 1.5), area(-1280, 0, 1280, 1000, 1.0)];
        let placements = arrange(5, &areas);
        assert_eq!(placements.iter().filter(|p| p.monitor == 0).count(), 3);
        assert_eq!(placements.iter().filter(|p| p.monitor == 1).count(), 2);
        assert_inside(&placements, &areas);
    }

    #[test]
    fn a_dragged_window_keeps_the_grab_point_under_the_pointer() {
        assert_eq!(dragged_to((700.0, 300.0), (130.0, 100.0), 1.0), (570, 200));
        assert_eq!(dragged_to((700.0, 300.0), (130.0, 100.0), 1.5), (505, 150));
        // A monitor left of or above the primary one has negative coordinates.
        assert_eq!(dragged_to((-500.0, -20.0), (14.0, 8.0), 2.0), (-528, -36));
    }
}
