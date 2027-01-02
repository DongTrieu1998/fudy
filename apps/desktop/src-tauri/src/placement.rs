//! Where a note is drawn, and where a new one goes. No Tauri types, so that it can be tested.

use fudy_core::PlacedNote;

use crate::layers::LayerNote;

/// docs/04, "Bố cục": where the staircase of new notes starts and how it goes on.
const FIRST_SLOT: f64 = 48.0;
const STEP: f64 = 32.0;
const COLUMN: f64 = 268.0;
/// The room a new note needs to be whole.
const NOTE: (f64, f64) = (236.0, 180.0);
/// Closer than this in both axes, a note hides the slot.
const TAKEN_WITHIN: f64 = 16.0;
/// How much of a note's top left must be on the screen, so that it can be reached.
const VISIBLE: (f64, f64) = (180.0, 96.0);

/// A monitor and its work area, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// TODO(FUDY-66): whether the monitor's name stays the same with several monitors is unknown.
    pub key: String,
    pub origin: (i32, i32),
    pub size: (u32, u32),
    pub area_position: (i32, i32),
    pub area_size: (u32, u32),
    pub scale: f64,
    pub primary: bool,
}

impl Screen {
    /// The size of the work area in the pixels of the page.
    pub fn area(&self) -> (f64, f64) {
        (
            f64::from(self.area_size.0) / self.scale,
            f64::from(self.area_size.1) / self.scale,
        )
    }

    /// From the top left of the monitor to that of the work area, in logical pixels. Not zero
    /// when the taskbar is at the top or on the left.
    fn area_offset(&self) -> (f64, f64) {
        (
            f64::from(self.area_position.0 - self.origin.0) / self.scale,
            f64::from(self.area_position.1 - self.origin.1) / self.scale,
        )
    }

    fn holds(&self, (x, y): (f64, f64)) -> bool {
        let (left, top) = (f64::from(self.origin.0), f64::from(self.origin.1));
        x >= left
            && y >= top
            && x < left + f64::from(self.size.0)
            && y < top + f64::from(self.size.1)
    }
}

/// From a stored position, which counts from the monitor, to one in the work area, which is
/// what the page draws in. With [`to_monitor`], the only place that knows the difference.
fn to_area((x, y): (f64, f64), screen: &Screen) -> (f64, f64) {
    let (left, top) = screen.area_offset();
    (x - left, y - top)
}

/// The position to store for a point of the work area, in whole pixels.
pub fn to_monitor((x, y): (f64, f64), screen: &Screen) -> (i32, i32) {
    let (left, top) = screen.area_offset();
    // `as` saturates, and a screen is nowhere near the limits of `i32`.
    ((x + left).round() as i32, (y + top).round() as i32)
}

fn primary(screens: &[Screen]) -> usize {
    screens
        .iter()
        .position(|screen| screen.primary)
        .unwrap_or(0)
}

/// The screen under a point in physical pixels, else the primary one.
pub fn screen_at(screens: &[Screen], point: (f64, f64)) -> usize {
    screens
        .iter()
        .position(|screen| screen.holds(point))
        .unwrap_or_else(|| primary(screens))
}

/// The screen that shows a note, and the note as its page draws it. A note of a monitor that is
/// not there shows on the primary one; what is stored stays, so that it goes home later.
pub fn to_layer_note(placed: &PlacedNote, screens: &[Screen]) -> (usize, LayerNote) {
    let PlacedNote { note, layout } = placed;
    let index = screens
        .iter()
        .position(|screen| screen.key == layout.position.monitor_key)
        .unwrap_or_else(|| primary(screens));
    let stored = (f64::from(layout.position.x), f64::from(layout.position.y));
    let (x, y) = match screens.get(index) {
        Some(screen) => {
            let (x, y) = to_area(stored, screen);
            let (width, height) = screen.area();
            (
                x.clamp(0.0, (width - VISIBLE.0).max(0.0)),
                y.clamp(0.0, (height - VISIBLE.1).max(0.0)),
            )
        }
        None => stored,
    };
    let drawn = LayerNote {
        id: note.id.to_string(),
        x,
        y,
        width: f64::from(layout.size.width),
        height: layout.size.height,
        color: note.color,
        pinned: layout.pinned,
        title: note.title.clone(),
        body: note.body.clone(),
    };
    (index, drawn)
}

/// The places of new notes, in order: diagonals from the top, each further right. There is
/// always the first one, however small the area is.
fn staircase((width, height): (f64, f64)) -> Vec<(f64, f64)> {
    let mut slots = vec![(FIRST_SLOT, FIRST_SLOT)];
    let mut column = FIRST_SLOT;
    let mut step = 0.0;
    loop {
        step += 1.0;
        let mut slot = (column + step * STEP, FIRST_SLOT + step * STEP);
        if slot.1 + NOTE.1 > height {
            column += COLUMN;
            step = 0.0;
            slot = (column, FIRST_SLOT);
        }
        if slot.0 + NOTE.0 > width {
            return slots;
        }
        slots.push(slot);
    }
}

/// Where the next new note goes, in the work area: the first free slot, or, when all are taken,
/// the one with the fewest notes. `occupied` holds the top left corners of the notes there.
pub fn next_slot(occupied: &[(f64, f64)], area: (f64, f64)) -> (f64, f64) {
    staircase(area)
        .into_iter()
        // The first of the equal ones, so a free slot is found in order.
        .min_by_key(|slot| {
            occupied
                .iter()
                .filter(|note| {
                    (note.0 - slot.0).abs() <= TAKEN_WITHIN
                        && (note.1 - slot.1).abs() <= TAKEN_WITHIN
                })
                .count()
        })
        .unwrap_or((FIRST_SLOT, FIRST_SLOT))
}

#[cfg(test)]
mod tests {
    use fudy_core::{Height, Layout, Note, NoteId, NoteState, PaperColor, Position, Size};
    use uuid::Uuid;

    use super::*;

    /// 1920 x 1080 with a taskbar of 60 px at the top, at 150%.
    fn taskbar_on_top() -> Screen {
        Screen {
            key: "first".into(),
            origin: (0, 0),
            size: (1920, 1080),
            area_position: (0, 60),
            area_size: (1920, 1020),
            scale: 1.5,
            primary: true,
        }
    }

    /// To the left of the primary one, with its taskbar on the left.
    fn second() -> Screen {
        Screen {
            key: "second".into(),
            origin: (-1920, 0),
            size: (1920, 1080),
            area_position: (-1860, 0),
            area_size: (1860, 1080),
            scale: 1.0,
            primary: false,
        }
    }

    fn placed(monitor_key: &str, x: i32, y: i32) -> PlacedNote {
        PlacedNote {
            note: Note {
                id: NoteId(Uuid::nil()),
                title: "title".into(),
                body: "body".into(),
                color: PaperColor::Sage,
                state: NoteState::Live,
                is_private: false,
                rev: 1,
                created_at: 0,
                updated_at: 0,
                trashed_at: None,
            },
            layout: Layout {
                on_screen: true,
                position: Position {
                    monitor_key: monitor_key.into(),
                    x,
                    y,
                },
                size: Size {
                    width: 236,
                    height: Height::Auto,
                },
                ..Default::default()
            },
        }
    }

    #[test]
    fn positions_convert_both_ways_with_a_taskbar_at_the_top() {
        // F-NOTE-01/A2
        let screen = taskbar_on_top();
        // 60 physical pixels are 40 logical ones at 150%.
        assert_eq!(to_monitor((48.0, 48.0), &screen), (48, 88));
        assert_eq!(to_area((48.0, 88.0), &screen), (48.0, 48.0));
        let (index, note) = to_layer_note(&placed("first", 48, 88), &[screen]);
        assert_eq!((index, note.x, note.y), (0, 48.0, 48.0));
        assert_eq!(to_monitor((48.0, 48.0), &second()), (108, 48));
    }

    #[test]
    fn a_note_keeps_everything_that_the_page_shows() {
        let (_, note) = to_layer_note(&placed("first", 100, 100), &[taskbar_on_top()]);
        assert_eq!(note.id, Uuid::nil().to_string());
        assert_eq!((note.width, note.height), (236.0, Height::Auto));
        assert_eq!((note.color, note.pinned), (PaperColor::Sage, true));
        assert_eq!((&*note.title, &*note.body), ("title", "body"));
    }

    #[test]
    fn a_note_of_a_missing_monitor_shows_on_the_primary_one() {
        let screens = [second(), taskbar_on_top()];
        assert_eq!(to_layer_note(&placed("second", 200, 100), &screens).0, 0);
        assert_eq!(to_layer_note(&placed("gone", 200, 100), &screens).0, 1);
    }

    #[test]
    fn a_note_outside_the_area_is_brought_in() {
        let screens = [taskbar_on_top()];
        let (_, far) = to_layer_note(&placed("first", 5000, 5000), &screens);
        // The area is 1280 x 680 logical pixels.
        assert_eq!((far.x, far.y), (1280.0 - 180.0, 680.0 - 96.0));
        let (_, before) = to_layer_note(&placed("first", -500, -500), &screens);
        assert_eq!((before.x, before.y), (0.0, 0.0));

        let tiny = Screen {
            area_size: (100, 50),
            ..taskbar_on_top()
        };
        let (_, note) = to_layer_note(&placed("first", 500, 500), &[tiny]);
        assert_eq!((note.x, note.y), (0.0, 0.0));
    }

    #[test]
    fn the_screen_of_a_point_counts_the_taskbar() {
        let screens = [taskbar_on_top(), second()];
        assert_eq!(screen_at(&screens, (10.0, 10.0)), 0);
        assert_eq!(screen_at(&screens, (-1900.0, 500.0)), 1);
        assert_eq!(screen_at(&screens, (-1.0, 0.0)), 1);
        assert_eq!(screen_at(&screens, (5000.0, 5000.0)), 0);
        assert_eq!(screen_at(&[second(), taskbar_on_top()], (9000.0, 0.0)), 1);
    }

    fn fill(count: usize, area: (f64, f64)) -> Vec<(f64, f64)> {
        let mut taken = Vec::new();
        for _ in 0..count {
            taken.push(next_slot(&taken, area));
        }
        taken
    }

    #[test]
    fn five_notes_in_a_row_are_staggered() {
        // F-NOTE-05/A2
        assert_eq!(
            fill(5, (1280.0, 680.0)),
            [
                (48.0, 48.0),
                (80.0, 80.0),
                (112.0, 112.0),
                (144.0, 144.0),
                (176.0, 176.0)
            ]
        );
    }

    #[test]
    fn the_staircase_goes_on_at_the_top_further_right() {
        // Three steps fit in this height: 48, 80 and 112.
        assert_eq!(
            fill(5, (1280.0, 300.0))[3..],
            [(316.0, 48.0), (348.0, 80.0)]
        );
    }

    #[test]
    fn a_freed_slot_is_used_again() {
        let area = (1280.0, 680.0);
        let mut taken = fill(5, area);
        let freed = taken.remove(1);
        assert_eq!(next_slot(&taken, area), freed);
        // A note that was nudged still holds its slot.
        assert_eq!(next_slot(&[(64.0, 32.0)], area), (80.0, 80.0));
        assert_eq!(next_slot(&[(65.0, 48.0)], area), (48.0, 48.0));
    }

    #[test]
    fn a_full_screen_takes_the_slot_with_the_fewest_notes() {
        let area = (600.0, 280.0);
        let slots = staircase(area);
        let all = fill(slots.len(), area);
        assert_eq!(all, slots);
        assert_eq!(next_slot(&all, area), slots[0]);
        let mut twice = all.clone();
        twice.push(slots[0]);
        assert_eq!(next_slot(&twice, area), slots[1]);
    }

    #[test]
    fn a_very_small_area_still_has_a_slot() {
        for area in [(0.0, 0.0), (100.0, 100.0), (2000.0, 10.0), (10.0, 2000.0)] {
            assert_eq!(next_slot(&[], area), (48.0, 48.0));
            next_slot(&[(48.0, 48.0)], area);
        }
    }
}
