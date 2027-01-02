//! Joins the database, the placement of notes and their layers.

use std::sync::Once;
use std::thread;

use fudy_core::{Command, CommandError, Layout, NewNote, NoteState, Outcome, Position, SessionId};
use fudy_platform::overlay;
use fudy_store::StoreError;
use rfd::{MessageDialog, MessageLevel};
use tauri::{AppHandle, Manager, Runtime};

use crate::layers::{self, LayerNote, Layers};
use crate::logs;
use crate::notes::{self, Database, Notes};
use crate::placement::{self, Screen};
use crate::text::text;

pub const UNREADABLE_TITLE_TEXT: &str = "notes.unreadable.title";
pub const UNREADABLE_TEXT: &str = "notes.unreadable";
pub const UNAVAILABLE_TITLE_TEXT: &str = "notes.unavailable.title";
pub const UNAVAILABLE_TEXT: &str = "notes.unavailable";

/// The monitors, the primary one first. Only for the main thread, and never while holding the
/// database: the main thread may be waiting for it.
pub fn screens<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<Screen>, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let primary = app.primary_monitor().map_err(|e| e.to_string())?;
    let mut screens: Vec<Screen> = monitors
        .iter()
        .map(|monitor| {
            let area = monitor.work_area();
            Screen {
                key: monitor.name().cloned().unwrap_or_default(),
                origin: (monitor.position().x, monitor.position().y),
                size: (monitor.size().width, monitor.size().height),
                area_position: (area.position.x, area.position.y),
                area_size: (area.size.width, area.size.height),
                scale: monitor.scale_factor(),
                primary: primary
                    .as_ref()
                    .is_some_and(|p| p.position() == monitor.position()),
            }
        })
        .collect();
    screens.sort_by_key(|screen| !screen.primary);
    if screens.is_empty() {
        return Err("no monitor found".to_owned());
    }
    Ok(screens)
}

/// Whether notes can be shown here. Says once in the log when they cannot.
fn supported() -> bool {
    static SAID: Once = Once::new();
    if !overlay::SUPPORTED {
        SAID.call_once(|| {
            logs::error("layers.unsupported", &"note layers are not supported here");
        });
    }
    overlay::SUPPORTED
}

/// The notes that are on screen, by screen, each screen from the bottom note to the top one,
/// and the number of notes that cannot be read.
fn notes_on_screen(
    core: &Notes,
    screens: &[Screen],
) -> Result<(Vec<Vec<LayerNote>>, u32), StoreError> {
    let mut list = core.notes(NoteState::Live)?;
    list.notes.retain(|placed| placed.layout.on_screen);
    list.notes
        .sort_by_key(|placed| (placed.layout.z_order, placed.note.id));
    let mut by_screen = vec![Vec::new(); screens.len()];
    for placed in &list.notes {
        let (index, note) = placement::to_layer_note(placed, screens);
        if let Some(notes) = by_screen.get_mut(index) {
            notes.push(note);
        }
    }
    Ok((by_screen, list.unreadable))
}

/// The database part of a new note: the next color and the next free place on that screen.
/// `occupied` holds the corners of the notes that the screen shows.
fn create_on(
    core: &mut Notes,
    session: SessionId,
    screen: &Screen,
    occupied: &[(f64, f64)],
) -> Result<Outcome, CommandError<StoreError>> {
    let color = core.next_color().map_err(CommandError::Store)?;
    let slot = placement::next_slot(occupied, screen.area());
    let (x, y) = placement::to_monitor(slot, screen);
    let note = NewNote {
        title: String::new(),
        body: String::new(),
        color,
        layout: Layout {
            on_screen: true,
            position: Position {
                monitor_key: screen.key.clone(),
                x,
                y,
            },
            ..Default::default()
        },
    };
    notes::execute(core, session, Command::Create(note), None)
}

fn show_warning(title: String, message: String) {
    thread::spawn(move || {
        MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title(title)
            .set_description(message)
            .show();
    });
}

/// Tells the user that some notes are missing, without holding anything up.
fn warn_unreadable(count: u32) {
    let (Ok(title), Ok(message)) = (text(UNREADABLE_TITLE_TEXT), text(UNREADABLE_TEXT)) else {
        return;
    };
    show_warning(title, message.replace("{count}", &count.to_string()));
}

/// Tells the user that none of the notes could be read, without holding anything up.
fn warn_unavailable() {
    let (Ok(title), Ok(message)) = (text(UNAVAILABLE_TITLE_TEXT), text(UNAVAILABLE_TEXT)) else {
        return;
    };
    show_warning(title, message);
}

/// Shows the notes that were on screen, and the empty layers that wait for new ones. Call from
/// the main thread, once.
pub fn open_notes(app: &AppHandle) {
    if !supported() {
        return;
    }
    let screens = match screens(app) {
        Ok(screens) => screens,
        Err(error) => {
            logs::error("layers.screens", &error);
            return;
        }
    };
    let Some(database) = app.try_state::<Database>() else {
        return;
    };
    let app = app.clone();
    database.spawn(move |core, _| {
        let (by_screen, unreadable) = notes_on_screen(core, &screens).unwrap_or_else(|error| {
            // The layers still open, empty: new notes need them.
            logs::error("layers.notes", &error);
            warn_unavailable();
            Default::default()
        });
        if unreadable > 0 {
            let detail = format!("{unreadable} notes could not be read");
            logs::error("store.corrupt", &detail);
            warn_unreadable(unreadable);
        }
        // Under the database lock, so that no new note comes between the list and the layers.
        if let Err(error) = layers::open(&app, screens, by_screen) {
            logs::error("layers.open", &error);
        }
    });
}

/// Puts a new note on the screen that holds the pointer, ready to type in. Call from the main
/// thread.
pub fn new_note(app: &AppHandle) {
    if !supported() {
        return;
    }
    // Before the database work: see `screens`.
    let pointer = app.cursor_position().map(|p| (p.x, p.y));
    let connected = screens(app);
    let Some(database) = app.try_state::<Database>() else {
        return;
    };
    let app = app.clone();
    database.spawn(move |core, session| {
        // The screens that the layers cover: a monitor that came later has no layer yet.
        let layers = app.state::<Layers>();
        let screens = match layers.screens().map_or(connected, Ok) {
            Ok(screens) => screens,
            Err(error) => {
                logs::error("layers.screens", &error);
                return;
            }
        };
        let index = match pointer {
            Ok(point) => placement::screen_at(&screens, point),
            Err(_) => 0,
        };
        let Some(screen) = screens.get(index) else {
            return;
        };
        // All under one lock, so that two quick clicks get different colors and places.
        match create_on(core, session, screen, &layers.positions(index)) {
            Ok(outcome) => {
                if let Some(event) = &outcome.event {
                    notes::announce(&app, event);
                }
                let (index, note) = placement::to_layer_note(&outcome.note, &screens);
                layers::add(&app, index, note, true);
            }
            Err(error) => {
                let code = error.code();
                match error {
                    CommandError::Store(cause) => logs::error(code, &cause),
                    _ => logs::error(code, &"a new note was refused"),
                };
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use fudy_core::{Height, LayoutChange, PaperColor};

    use super::*;
    use crate::data;

    fn screens() -> Vec<Screen> {
        // A taskbar at the top, at 150%, so that stored and drawn positions differ.
        vec![Screen {
            key: "first".into(),
            origin: (0, 0),
            size: (1920, 1080),
            area_position: (0, 70),
            area_size: (1920, 1010),
            scale: 1.5,
            primary: true,
        }]
    }

    fn session() -> SessionId {
        SessionId("session".into())
    }

    /// The database part of `new_note`, with the positions that the layers would hold.
    fn new_notes(folder: &Path, count: usize) -> Vec<LayerNote> {
        let mut core = data::open(folder).unwrap();
        let screens = screens();
        let mut shown: Vec<LayerNote> = Vec::new();
        for _ in 0..count {
            let occupied: Vec<_> = shown.iter().map(|note| (note.x, note.y)).collect();
            let outcome = create_on(&mut core, session(), &screens[0], &occupied).unwrap();
            shown.push(placement::to_layer_note(&outcome.note, &screens).1);
        }
        shown
    }

    fn reopened(folder: &Path) -> Vec<LayerNote> {
        let core = data::open(folder).unwrap();
        let (mut by_screen, unreadable) = notes_on_screen(&core, &screens()).unwrap();
        assert_eq!(unreadable, 0);
        by_screen.remove(0)
    }

    #[test]
    fn notes_are_the_same_after_reopening() {
        // F-NOTE-01/A2
        let folder = tempfile::tempdir().unwrap();
        let shown = new_notes(folder.path(), 3);

        assert_eq!(reopened(folder.path()), shown);
        for note in &shown {
            assert_eq!((note.width, note.height), (236.0, Height::Auto));
            assert!(note.pinned);
        }
    }

    #[test]
    fn five_new_notes_have_five_colors_and_places() {
        // F-NOTE-05/A2
        let folder = tempfile::tempdir().unwrap();
        let shown = new_notes(folder.path(), 5);

        let colors: Vec<_> = shown.iter().map(|note| note.color).collect();
        assert_eq!(
            colors,
            [
                PaperColor::Cream,
                PaperColor::Peach,
                PaperColor::Sage,
                PaperColor::Powder,
                PaperColor::Ivory
            ]
        );
        for (index, note) in shown.iter().enumerate() {
            for other in &shown[index + 1..] {
                assert!(other.x - note.x > 16.0 && other.y - note.y > 16.0);
            }
        }
    }

    #[test]
    fn only_notes_on_screen_are_shown_from_the_bottom_one_up() {
        let folder = tempfile::tempdir().unwrap();
        let shown = new_notes(folder.path(), 3);
        let mut core = data::open(folder.path()).unwrap();
        let id = |index: usize| shown[index].id.parse().unwrap();
        let raise = Command::ChangeLayout {
            id: id(0),
            change: LayoutChange {
                z_order: Some(5),
                ..Default::default()
            },
        };
        notes::execute(&mut core, session(), raise, None).unwrap();
        let take_down = Command::TakeDown { id: id(1) };
        notes::execute(&mut core, session(), take_down, None).unwrap();
        drop(core);

        let ids: Vec<_> = reopened(folder.path()).into_iter().map(|n| n.id).collect();
        assert_eq!(ids, [shown[2].id.clone(), shown[0].id.clone()]);
    }
}
