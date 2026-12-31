//! The note windows of all approaches.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use tauri::ipc::Channel;

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

use crate::args::Approach;
use crate::click_through;
use crate::layers::{LayerMessage, PaintedBy};
use crate::layout::{self, WorkArea};

pub const NOTE_PREFIX: &str = "note-";
const OVERLAY_PREFIX: &str = "overlay-";
/// The two overlays of a monitor in the `layers` approach.
const PINNED_SUFFIX: &str = "-pinned";
const NORMAL_SUFFIX: &str = "-normal";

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
    /// The ear of each layer page, by label, until its window is destroyed.
    layers: Mutex<HashMap<String, Channel<LayerMessage>>>,
    /// How the page that last took each note over had painted it.
    painted: Mutex<HashMap<u32, PaintedBy>>,
}

/// A window that is planned but not yet built.
pub struct Plan {
    pub label: String,
    area: WorkArea,
    /// Physical position and logical size.
    position: (i32, i32),
    size: (f64, f64),
    on_top: bool,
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
                        on_top: true,
                    });
                }
            }
            Approach::Overlay => {
                for (monitor, share) in layout::by_monitor(&placements) {
                    let label = format!("{OVERLAY_PREFIX}{request}-{monitor}");
                    notes.insert(label.clone(), share.iter().map(paper).collect());
                    plans.push(overlay_plan(label, areas[monitor], true));
                }
            }
            Approach::Layers => {
                for (monitor, share) in layout::by_monitor(&placements) {
                    // Both, even if one starts empty: switching then needs no new
                    // window, and the measurement is of the worst case. The normal
                    // one first, so that the pinned one ends up above it.
                    for (suffix, pinned) in [(NORMAL_SUFFIX, false), (PINNED_SUFFIX, true)] {
                        let label = format!("{OVERLAY_PREFIX}{request}-{monitor}{suffix}");
                        let mine = share.iter().filter(|p| starts_pinned(p.note) == pinned);
                        notes.insert(label.clone(), mine.map(paper).collect());
                        plans.push(overlay_plan(label, layer_area(areas[monitor]), pinned));
                    }
                }
            }
        }
        Ok(plans)
    }

    pub fn notes_of(&self, label: &str) -> Option<Vec<Note>> {
        self.notes.lock().ok()?.get(label).cloned()
    }

    /// Moves `note`, now at `x`, `y`, from the window `from` to the window `to`.
    pub fn transfer(&self, from: &str, to: &str, (note, x, y): Note) -> Result<(), String> {
        let mut notes = self.notes.lock().map_err(|e| e.to_string())?;
        transfer(&mut notes, from, to, (note, x, y))
    }

    pub fn holds(&self, label: &str, note: u32) -> bool {
        self.notes
            .lock()
            .is_ok_and(|notes| holds(&notes, label, note))
    }

    pub fn watch_layer(&self, label: &str, ear: Channel<LayerMessage>) {
        if let Ok(mut layers) = self.layers.lock() {
            layers.insert(label.to_string(), ear);
        }
    }

    pub fn layer(&self, label: &str) -> Option<Channel<LayerMessage>> {
        self.layers.lock().ok()?.get(label).cloned()
    }

    pub fn set_painted(&self, note: u32, by: PaintedBy) {
        if let Ok(mut painted) = self.painted.lock() {
            painted.insert(note, by);
        }
    }

    /// Looks without forgetting.
    pub fn has_painted(&self, note: u32) -> bool {
        self.painted
            .lock()
            .is_ok_and(|painted| painted.contains_key(&note))
    }

    /// Forgets it too, so that the next switch is not taken for this one.
    pub fn take_painted(&self, note: u32) -> Option<PaintedBy> {
        self.painted.lock().ok()?.remove(&note)
    }

    pub fn forget_layer(&self, label: &str) {
        if let Ok(mut layers) = self.layers.lock() {
            layers.remove(label);
        }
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

/// A note's paper where its placement puts it on an overlay.
fn paper(p: &layout::Placement) -> Note {
    (p.note, p.x + layout::MARGIN_LEFT, p.y + layout::MARGIN_TOP)
}

fn overlay_plan(label: String, area: WorkArea, on_top: bool) -> Plan {
    Plan {
        label,
        area,
        // The work area, so the taskbar and panels stay usable.
        position: (area.x, area.y),
        size: area.logical_size(),
        on_top,
    }
}

/// openbox takes an undecorated window as large as the screen for a full screen
/// one and, while it has the keyboard, stacks it above even those always on top:
/// a clicked normal layer would cover the pinned one. So, a little short there.
fn layer_area(mut area: WorkArea) -> WorkArea {
    if cfg!(target_os = "linux") {
        // Two, so it survives a scale of 2.
        area.height = area.height.saturating_sub(2);
    }
    area
}

/// Every other note starts pinned, so that both layers have something to show.
fn starts_pinned(note: u32) -> bool {
    note.is_multiple_of(2)
}

/// The other layer of the same monitor, if `label` is a layer.
pub fn partner(label: &str) -> Option<String> {
    if !label.starts_with(OVERLAY_PREFIX) {
        return None;
    }
    let swapped = |from, to| Some(format!("{}{to}", label.strip_suffix(from)?));
    swapped(PINNED_SUFFIX, NORMAL_SUFFIX).or_else(|| swapped(NORMAL_SUFFIX, PINNED_SUFFIX))
}

pub fn is_normal_layer(label: &str) -> bool {
    label.ends_with(NORMAL_SUFFIX)
}

fn holds(notes: &HashMap<String, Vec<Note>>, label: &str, note: u32) -> bool {
    notes
        .get(label)
        .is_some_and(|all| all.iter().any(|n| n.0 == note))
}

fn transfer(
    notes: &mut HashMap<String, Vec<Note>>,
    from: &str,
    to: &str,
    moved: Note,
) -> Result<(), String> {
    if !holds(notes, from, moved.0) {
        return Err(format!("window {from} does not hold note {}", moved.0));
    }
    if !notes.contains_key(to) {
        return Err(format!("no window {to}"));
    }
    if let Some(all) = notes.get_mut(from) {
        all.retain(|n| n.0 != moved.0);
    }
    if let Some(all) = notes.get_mut(to) {
        all.push(moved);
    }
    Ok(())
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
        .always_on_top(plan.on_top)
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
        for layer in ["overlay-4-1-pinned", "overlay-4-1-normal"] {
            assert_eq!(request_of(layer), Some(4), "{layer}");
            assert!(is_note_window(layer), "{layer}");
        }
    }

    #[test]
    fn only_a_layer_has_a_partner() {
        assert_eq!(
            partner("overlay-4-1-pinned").as_deref(),
            Some("overlay-4-1-normal")
        );
        assert_eq!(
            partner("overlay-4-1-normal").as_deref(),
            Some("overlay-4-1-pinned")
        );
        for other in ["overlay-4-1", "note-4-1", "main", "x-pinned"] {
            assert_eq!(partner(other), None, "{other}");
        }
    }

    #[test]
    fn a_note_moves_only_from_the_window_that_holds_it() {
        let mut notes = HashMap::from([
            ("a".to_string(), vec![(0, 1.0, 2.0), (1, 3.0, 4.0)]),
            ("b".to_string(), Vec::new()),
        ]);
        assert!(transfer(&mut notes, "b", "a", (0, 0.0, 0.0)).is_err());
        assert!(transfer(&mut notes, "a", "c", (0, 0.0, 0.0)).is_err());
        assert!(holds(&notes, "a", 0));
        assert_eq!(transfer(&mut notes, "a", "b", (0, 5.0, 6.0)), Ok(()));
        assert!(!holds(&notes, "a", 0) && holds(&notes, "a", 1));
        assert_eq!(notes["b"], [(0, 5.0, 6.0)]);
    }
}
