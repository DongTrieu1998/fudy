//! The note windows of both approaches.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use tauri::ipc::Channel;

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

use crate::args::Approach;
use crate::click_through;
use crate::layout::{self, WorkArea};

pub const NOTE_PREFIX: &str = "note-";
const OVERLAY_PREFIX: &str = "overlay-";

/// A note and the position of its paper inside its window.
pub type Note = (u32, f64, f64);

/// What each open note window has to draw, and who wants to know when they close.
#[derive(Default)]
pub struct Scene {
    /// The latest request to open or close. An opening that is no longer the
    /// latest stops and removes its windows, so Esc or a second click in the
    /// middle of it leaves nothing behind. It also makes window labels unique.
    latest: AtomicU64,
    /// Never emptied: a window of a superseded opening may still ask for its notes.
    notes: Mutex<HashMap<String, Vec<Note>>>,
    /// Why the notes are about to close, if something failed.
    failure: Mutex<Option<String>>,
    /// The control window's ear: `None` for closed, or what went wrong.
    watcher: Mutex<Option<Channel<Option<String>>>>,
}

/// A window that is planned but not yet built.
pub struct Plan {
    pub label: String,
    area: WorkArea,
    /// Physical position and logical size.
    position: (i32, i32),
    size: (f64, f64),
}

impl Scene {
    /// Decides which windows to open and what each one shows. Nothing is created
    /// yet, so the caller can start waiting for them first.
    pub fn plan(
        &self,
        app: &AppHandle,
        approach: Approach,
        count: u32,
        request: u64,
    ) -> Result<Vec<Plan>, String> {
        let mut monitors = app.available_monitors().map_err(|e| e.to_string())?;
        let primary = app.primary_monitor().map_err(|e| e.to_string())?;
        // The primary monitor gets the first note.
        monitors.sort_by_key(|m| {
            primary
                .as_ref()
                .is_none_or(|p| p.position() != m.position())
        });
        let areas: Vec<WorkArea> = monitors
            .iter()
            .map(|monitor| {
                let area = monitor.work_area();
                WorkArea {
                    x: area.position.x,
                    y: area.position.y,
                    width: area.size.width,
                    height: area.size.height,
                    scale: monitor.scale_factor(),
                }
            })
            .collect();
        if areas.is_empty() {
            return Err("no monitor found".to_string());
        }
        let placements = layout::arrange(count, &areas);

        let mut notes = self.notes.lock().map_err(|e| e.to_string())?;
        let mut plans = Vec::new();
        match approach {
            Approach::Windows => {
                for p in &placements {
                    let label = format!("{NOTE_PREFIX}{request}-{}", p.note);
                    let area = areas[p.monitor];
                    notes.insert(
                        label.clone(),
                        vec![(p.note, layout::MARGIN_LEFT, layout::MARGIN_TOP)],
                    );
                    plans.push(Plan {
                        label,
                        area,
                        position: p.physical_origin(&area),
                        size: layout::WINDOW,
                    });
                }
            }
            Approach::Overlay => {
                for (monitor, share) in layout::by_monitor(&placements) {
                    let label = format!("{OVERLAY_PREFIX}{request}-{monitor}");
                    let area = areas[monitor];
                    let paper = |p: &layout::Placement| {
                        (p.note, p.x + layout::MARGIN_LEFT, p.y + layout::MARGIN_TOP)
                    };
                    notes.insert(label.clone(), share.iter().map(paper).collect());
                    plans.push(Plan {
                        label,
                        area,
                        // The work area, so the taskbar and panels stay usable.
                        position: (area.x, area.y),
                        size: area.logical_size(),
                    });
                }
            }
        }
        Ok(plans)
    }

    pub fn notes_of(&self, label: &str) -> Option<Vec<Note>> {
        self.notes.lock().ok()?.get(label).cloned()
    }

    /// Starts a new request, which supersedes any opening still under way.
    pub fn request(&self) -> u64 {
        self.latest.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_latest(&self, request: u64) -> bool {
        self.latest.load(Ordering::SeqCst) == request
    }

    /// Stops the opening of `request`. False if a later request has already taken
    /// over; checking and stopping are one step, so none can slip in between.
    pub fn cancel(&self, request: u64) -> bool {
        self.latest
            .compare_exchange(request, request + 1, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn watch(&self, watcher: Channel<Option<String>>) {
        if let Ok(mut slot) = self.watcher.lock() {
            *slot = Some(watcher);
        }
    }

    /// Records, or with `None` forgets, why the notes are closing.
    pub fn set_failure(&self, message: Option<String>) {
        if let Ok(mut failure) = self.failure.lock() {
            *failure = message;
        }
    }

    /// Tells the control window that the last note window is gone.
    pub fn report_closed(&self) -> tauri::Result<()> {
        let failure = self.failure.lock().ok().and_then(|mut f| f.take());
        match self.watcher.lock().ok().as_deref() {
            Some(Some(watcher)) => watcher.send(failure),
            _ => Ok(()),
        }
    }
}

/// Creates the planned windows. `focus` gives them the keyboard, for Esc.
/// On failure none of the planned windows is left open.
pub fn open(app: &AppHandle, plans: &[Plan], focus: bool, request: u64) -> tauri::Result<()> {
    let scene = app.state::<Scene>();
    let built = plans
        .iter()
        .take_while(|_| scene.is_latest(request))
        .try_for_each(|plan| build(app, plan, focus));
    if let Err(error) = built {
        // Only its own windows: those of a later request must stay.
        close(app, |other| other == request)?;
        if scene.is_latest(request) {
            scene.set_failure(Some(error.to_string()));
        }
        return Err(error);
    }
    // A close that came while a window was being built did not see that window.
    if !scene.is_latest(request) {
        close(app, |other| other == request)?;
    }
    Ok(())
}

fn build(app: &AppHandle, plan: &Plan, focus: bool) -> tauri::Result<()> {
    let (x, y) = plan.position;
    let (width, height) = plan.size;
    let scale = plan.area.scale;
    let window = WebviewWindowBuilder::new(app, &plan.label, WebviewUrl::App("scene.html".into()))
        .title("Fudy P0: note")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .resizable(false)
        // Win+Up still would, and Windows then hides the note at its next move:
        // see `show_let_through`.
        .maximizable(false)
        .minimizable(false)
        .focused(focus)
        // Shown only once it lets clicks through: it takes long enough to build
        // the page's view for a click to hit a window that draws nothing yet.
        .visible(false)
        .position(f64::from(x) / scale, f64::from(y) / scale)
        .inner_size(width, height)
        .build()?;
    // The builder only takes logical pixels, which are ambiguous between
    // monitors of different scale; set the exact rectangle afterwards.
    window.set_position(PhysicalPosition::new(x, y))?;
    window.set_size(PhysicalSize::new(
        (width * scale).round() as u32,
        (height * scale).round() as u32,
    ))?;
    click_through::show_let_through(&window, focus)
}

pub fn is_note_window(label: &str) -> bool {
    label.starts_with(NOTE_PREFIX) || label.starts_with(OVERLAY_PREFIX)
}

/// The request that opened a note window, taken from its label.
pub fn request_of(label: &str) -> Option<u64> {
    let rest = label
        .strip_prefix(NOTE_PREFIX)
        .or_else(|| label.strip_prefix(OVERLAY_PREFIX))?;
    rest.split_once('-')?.0.parse().ok()
}

/// Closes the note windows of the requests that `which` picks.
pub fn close(app: &AppHandle, which: impl Fn(u64) -> bool) -> tauri::Result<()> {
    for window in app
        .webview_windows()
        .values()
        .filter(|w| request_of(w.label()).is_some_and(&which))
    {
        window.destroy()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_tells_which_request_opened_the_window() {
        assert_eq!(request_of("note-3-12"), Some(3));
        assert_eq!(request_of("overlay-17-0"), Some(17));
        for other in ["main", "note-3", "note--1", "note-x-1", "overlay-"] {
            assert_eq!(request_of(other), None, "{other}");
        }
    }
}
