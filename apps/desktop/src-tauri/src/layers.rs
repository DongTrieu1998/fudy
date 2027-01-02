//! The only module that creates note layer windows.
//!
//! Each monitor with notes gets at most two transparent overlay windows: `layer-<n>-normal`
//! (built first) and `layer-<n>-pinned` (always on top).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use fudy_core::PaperColor;
use fudy_platform::overlay::{self, WindowHandle};
use fudy_platform::shape::Polygon;
use serde::Serialize;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::logs;

const LAYER_PREFIX: &str = "layer-";
const PINNED_SUFFIX: &str = "-pinned";
const NORMAL_SUFFIX: &str = "-normal";

/// How long a newly built layer has to call `layer_ready` before it is treated as broken.
const READY_TIMEOUT: Duration = Duration::from_secs(20);
/// A layer that stays ready this long resets its failure backoff to 0 s.
const STABLE_FOR: Duration = Duration::from_secs(60);
/// Backoff delays (seconds) for consecutive failures; never gives up.
const BACKOFF_SECS: [u64; 5] = [0, 1, 5, 30, 60];

// In CSS pixels from the top left of the monitor's work area.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LayerNote {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub color: PaperColor,
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy)]
struct WorkArea {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LayerStatus {
    /// Window was built at `built_at` and has not reported ready yet.
    Building { built_at: Instant },
    /// Window reported ready at `ready_at`.
    Ready { ready_at: Instant },
    /// Rebuild already scheduled for this generation; ignore further reports for it.
    Rebuilding,
}

/// Pure decision logic for rebuilding a broken layer, without Tauri types.
#[derive(Debug)]
struct RecoveryState {
    generation: u64,
    consecutive_failures: usize,
    status: LayerStatus,
}

impl RecoveryState {
    fn new(now: Instant) -> Self {
        Self {
            generation: 0,
            consecutive_failures: 0,
            status: LayerStatus::Building { built_at: now },
        }
    }

    fn generation(&self) -> u64 {
        self.generation
    }

    fn is_ready(&self) -> bool {
        matches!(self.status, LayerStatus::Ready { .. })
    }

    fn is_rebuilding(&self) -> bool {
        matches!(self.status, LayerStatus::Rebuilding)
    }

    /// Begins a new window generation and starts the readiness clock.
    fn start_build(&mut self, now: Instant) -> u64 {
        self.generation = self.generation.saturating_add(1);
        self.status = LayerStatus::Building { built_at: now };
        self.generation
    }

    /// Marks the active generation ready. Older generations are ignored.
    fn mark_ready(&mut self, generation: u64, now: Instant) -> bool {
        if generation != self.generation {
            return false;
        }
        if matches!(self.status, LayerStatus::Building { .. }) {
            self.status = LayerStatus::Ready { ready_at: now };
            return true;
        }
        false
    }

    /// Decides whether a failure for `generation` should trigger a rebuild and how long to wait.
    /// Returns `None` if `generation` is stale or a rebuild is already scheduled for it.
    fn report_broken(&mut self, generation: u64, now: Instant) -> Option<Duration> {
        if generation != self.generation || matches!(self.status, LayerStatus::Rebuilding) {
            return None;
        }
        if let LayerStatus::Ready { ready_at } = self.status
            && now.saturating_duration_since(ready_at) >= STABLE_FOR
        {
            self.consecutive_failures = 0;
        }
        let delay = BACKOFF_SECS
            .get(self.consecutive_failures)
            .copied()
            .unwrap_or(60);
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self.status = LayerStatus::Rebuilding;
        Some(Duration::from_secs(delay))
    }

    /// Checks whether `generation` has waited past `READY_TIMEOUT` without reporting ready.
    fn check_ready_timeout(&mut self, generation: u64, now: Instant) -> Option<Duration> {
        if generation != self.generation {
            return None;
        }
        if let LayerStatus::Building { built_at } = self.status
            && now.saturating_duration_since(built_at) >= READY_TIMEOUT
        {
            return self.report_broken(generation, now);
        }
        None
    }
}

struct LayerEntry {
    pinned: bool,
    area: WorkArea,
    notes: Vec<LayerNote>,
    handle: Option<WindowHandle>,
    recovery: RecoveryState,
}

#[derive(Default)]
struct LayersState {
    exiting: bool,
    entries: HashMap<String, LayerEntry>,
}

/// Shared state for all note layer windows.
pub struct Layers {
    state: Arc<Mutex<LayersState>>,
    /// Serializes window creation: building windows concurrently or inside an event handler
    /// can deadlock on Windows.
    build_lock: Arc<Mutex<()>>,
    #[cfg(feature = "layer-test")]
    hits: Arc<Mutex<Option<std::sync::mpsc::Sender<String>>>>,
}

impl Layers {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(LayersState::default())),
            build_lock: Arc::new(Mutex::new(())),
            #[cfg(feature = "layer-test")]
            hits: Arc::new(Mutex::new(None)),
        }
    }

    /// Marks the app as exiting so destroyed layer windows are not rebuilt.
    pub fn begin_exit(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.exiting = true;
    }

    #[cfg(feature = "layer-test")]
    pub fn set_hit_sender(&self, sender: std::sync::mpsc::Sender<String>) {
        let mut hits = self.hits.lock().unwrap_or_else(PoisonError::into_inner);
        *hits = Some(sender);
    }

    #[cfg(feature = "layer-test")]
    pub fn is_ready(&self, label: &str) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .entries
            .get(label)
            .is_some_and(|entry| entry.recovery.is_ready())
    }

    #[cfg(feature = "layer-test")]
    pub fn generation(&self, label: &str) -> Option<u64> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .entries
            .get(label)
            .map(|entry| entry.recovery.generation())
    }

    #[cfg(feature = "layer-test")]
    pub fn handle(&self, label: &str) -> Option<WindowHandle> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.entries.get(label).and_then(|entry| entry.handle)
    }

    #[cfg(feature = "layer-test")]
    pub fn notes_of(&self, label: &str) -> Vec<LayerNote> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .entries
            .get(label)
            .map(|entry| entry.notes.clone())
            .unwrap_or_default()
    }
}

pub fn is_layer_label(label: &str) -> bool {
    label.starts_with(LAYER_PREFIX)
}

fn is_normal_layer(label: &str) -> bool {
    is_layer_label(label) && label.ends_with(NORMAL_SUFFIX)
}

fn layer_label(monitor_index: usize, pinned: bool) -> String {
    let suffix = if pinned { PINNED_SUFFIX } else { NORMAL_SUFFIX };
    format!("{LAYER_PREFIX}{monitor_index}{suffix}")
}

/// Opens the needed layer windows for `notes_by_monitor` (ordered primary monitor first).
/// Returns an error and creates nothing on platforms where click-through is unsupported.
// FUDY-57 opens the first real note; until then only `layer-test` calls this entry point.
#[cfg_attr(not(feature = "layer-test"), allow(dead_code))]
pub fn show(app: &AppHandle, notes_by_monitor: Vec<Vec<LayerNote>>) -> Result<Vec<String>, String> {
    if !overlay::SUPPORTED {
        return Err("note layers are not supported on this platform".to_owned());
    }

    let mut monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let primary = app.primary_monitor().map_err(|e| e.to_string())?;
    // Primary monitor is always index 0.
    monitors.sort_by_key(|m| {
        primary
            .as_ref()
            .is_none_or(|p| p.position() != m.position())
    });
    if monitors.is_empty() {
        return Err("no monitor found".to_owned());
    }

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

    let layers = app.state::<Layers>();
    let now = Instant::now();
    let mut labels_to_build = Vec::new();
    {
        let mut state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.entries.is_empty() {
            return Err("layers are already shown".to_owned());
        }
        for (monitor_index, monitor_notes) in notes_by_monitor.into_iter().enumerate() {
            let Some(&area) = areas.get(monitor_index) else {
                break;
            };
            let (pinned_notes, normal_notes): (Vec<_>, Vec<_>) =
                monitor_notes.into_iter().partition(|note| note.pinned);
            // Normal layer first so the pinned layer ends up above it.
            for (pinned, notes) in [(false, normal_notes), (true, pinned_notes)] {
                if notes.is_empty() {
                    continue;
                }
                let label = layer_label(monitor_index, pinned);
                state.entries.insert(
                    label.clone(),
                    LayerEntry {
                        pinned,
                        area,
                        notes,
                        handle: None,
                        recovery: RecoveryState::new(now),
                    },
                );
                labels_to_build.push(label);
            }
        }
    }

    let app_handle = app.clone();
    let planned = labels_to_build.clone();
    // Creating windows inside an event handler deadlocks on Windows; build on a worker thread,
    // one at a time.
    thread::spawn(move || {
        for label in planned {
            build_layer(&app_handle, &label);
        }
    });

    Ok(labels_to_build)
}

fn build_layer(app: &AppHandle, label: &str) {
    let layers = app.state::<Layers>();
    let _build_guard = layers
        .build_lock
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    let (area, pinned, generation) = {
        let mut state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.exiting {
            return;
        }
        let Some(entry) = state.entries.get_mut(label) else {
            return;
        };
        if entry.notes.is_empty() {
            return;
        }
        let generation = entry.recovery.start_build(Instant::now());
        entry.handle = None;
        (entry.area, entry.pinned, generation)
    };

    wait_until_label_free(app, label);

    let built = WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title("Fudy")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(pinned)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .visible(false)
        .browser_accelerator_keys(cfg!(debug_assertions))
        .position(
            f64::from(area.x) / area.scale,
            f64::from(area.y) / area.scale,
        )
        .inner_size(
            f64::from(area.width) / area.scale,
            f64::from(area.height) / area.scale,
        )
        .build();

    let window = match built {
        Ok(window) => window,
        Err(error) => {
            logs::error("layer.build", &format!("{label}: {error}"));
            drop(_build_guard);
            report_broken(app, label, generation, "build_failed");
            return;
        }
    };

    let Some(handle) = current_handle(&window) else {
        logs::error("layer.show", &format!("{label}: missing window handle"));
        drop(_build_guard);
        report_broken(app, label, generation, "show_failed");
        return;
    };
    {
        let mut state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = state.entries.get_mut(label)
            && entry.recovery.generation() == generation
        {
            entry.handle = Some(handle);
        }
    }

    let app_for_events = app.clone();
    let label_for_events = label.to_owned();
    window.on_window_event(move |event| match event {
        // Alt+F4 on a layer must not remove the notes.
        WindowEvent::CloseRequested { api, .. } => api.prevent_close(),
        WindowEvent::Destroyed => {
            overlay::forget(handle);
            {
                let layers = app_for_events.state::<Layers>();
                let mut state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(entry) = state.entries.get_mut(&label_for_events)
                    && entry.recovery.generation() == generation
                {
                    entry.handle = None;
                }
            }
            report_broken(
                &app_for_events,
                &label_for_events,
                generation,
                "window_destroyed",
            );
        }
        _ => {}
    });

    // Set position and size twice: moving onto a monitor with a different DPI can
    // make the window library rescale the window on the first move.
    let wanted_pos = PhysicalPosition::new(area.x, area.y);
    let wanted_size = PhysicalSize::new(area.width, area.height);
    for _ in 0..2 {
        if let Err(error) = window
            .set_position(wanted_pos)
            .and_then(|()| window.set_size(wanted_size))
        {
            logs::error("layer.build", &format!("{label}: {error}"));
            drop(_build_guard);
            report_broken(app, label, generation, "bounds_failed");
            return;
        }
    }
    if let (Ok(actual_pos), Ok(actual_size)) = (window.outer_position(), window.inner_size())
        && (actual_pos != wanted_pos || actual_size != wanted_size)
    {
        logs::error(
            "layer.bounds",
            &format!(
                "{label}: wanted ({}, {}, {}, {}), got ({}, {}, {}, {})",
                wanted_pos.x,
                wanted_pos.y,
                wanted_size.width,
                wanted_size.height,
                actual_pos.x,
                actual_pos.y,
                actual_size.width,
                actual_size.height,
            ),
        );
    }

    #[cfg(windows)]
    {
        let app_for_watch = app.clone();
        let label_for_watch = label.to_owned();
        if let Err(error) = window.with_webview(move |webview| {
            let controller = webview.controller();
            let app_cb = app_for_watch.clone();
            let label_cb = label_for_watch.clone();
            if let Err(err) = fudy_platform::webview::watch_failures(&controller, move |reason| {
                report_broken(&app_cb, &label_cb, generation, reason);
            }) {
                logs::error("layer.watch", &format!("{label_for_watch}: {err}"));
            }
        }) {
            logs::error("layer.watch", &format!("{label}: {error}"));
        }
    }

    let app_for_show = app.clone();
    let label_for_show = label.to_owned();
    if let Err(error) = window.run_on_main_thread(move || {
        let still_current = {
            let layers = app_for_show.state::<Layers>();
            let state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
            !state.exiting
                && state.entries.get(&label_for_show).is_some_and(|entry| {
                    entry.recovery.generation() == generation
                        && entry.handle == Some(handle)
                        && !entry.recovery.is_rebuilding()
                })
        };
        if !still_current {
            return;
        }
        if let Err(error) = overlay::show_let_through(handle) {
            logs::error("layer.show", &format!("{label_for_show}: {error}"));
            report_broken(&app_for_show, &label_for_show, generation, "show_failed");
        }
    }) {
        logs::error("layer.show", &format!("{label}: {error}"));
        drop(_build_guard);
        report_broken(app, label, generation, "show_failed");
        return;
    }

    spawn_ready_watcher(app.clone(), label.to_owned(), generation);
}

fn spawn_ready_watcher(app: AppHandle, label: String, generation: u64) {
    thread::spawn(move || {
        let deadline = Instant::now() + READY_TIMEOUT;
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(200));
            let layers = app.state::<Layers>();
            let state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.exiting {
                return;
            }
            let Some(entry) = state.entries.get(&label) else {
                return;
            };
            if entry.recovery.generation() != generation || entry.recovery.is_ready() {
                return;
            }
        }
        let layers = app.state::<Layers>();
        let timed_out = {
            let mut state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.exiting {
                return;
            }
            state.entries.get_mut(&label).and_then(|entry| {
                if entry.notes.is_empty() {
                    return None;
                }
                let delay = entry
                    .recovery
                    .check_ready_timeout(generation, Instant::now())?;
                Some((delay, entry.handle))
            })
        };
        if let Some((delay, handle)) = timed_out {
            recover_broken(&app, &label, handle, delay, "ready_timeout");
        }
    });
}

fn report_broken(app: &AppHandle, label: &str, generation: u64, reason: &'static str) {
    let layers = app.state::<Layers>();
    let decision = {
        let mut state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.exiting {
            return;
        }
        let Some(entry) = state.entries.get_mut(label) else {
            return;
        };
        if entry.notes.is_empty() {
            return;
        }
        entry
            .recovery
            .report_broken(generation, Instant::now())
            .map(|delay| (delay, entry.handle))
    };
    if let Some((delay, handle)) = decision {
        recover_broken(app, label, handle, delay, reason);
    }
}

fn recover_broken(
    app: &AppHandle,
    label: &str,
    handle: Option<WindowHandle>,
    delay: Duration,
    reason: &'static str,
) {
    // Clear papers at once so a dead page cannot block clicks, without re-adding a destroyed handle.
    if let Some(handle) = handle {
        overlay::clear(handle);
    }
    logs::error("layer.broken", &format!("{label}: {reason}"));

    let app_handle = app.clone();
    let label = label.to_owned();
    thread::spawn(move || {
        if let Some(window) = app_handle.get_webview_window(&label) {
            let _ = window.destroy();
        }
        wait_until_label_free(&app_handle, &label);
        if !delay.is_zero() {
            sleep_interruptible(&app_handle, delay);
        }
        build_layer(&app_handle, &label);
    });
}

fn wait_until_label_free(app: &AppHandle, label: &str) {
    let started = Instant::now();
    while app.get_webview_window(label).is_some() && started.elapsed() < Duration::from_secs(5) {
        thread::sleep(Duration::from_millis(20));
    }
}

fn sleep_interruptible(app: &AppHandle, delay: Duration) {
    let deadline = Instant::now() + delay;
    while Instant::now() < deadline {
        let layers = app.state::<Layers>();
        if layers
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .exiting
        {
            return;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        thread::sleep(remaining.min(Duration::from_millis(100)));
    }
}

#[cfg(windows)]
fn current_handle(window: &WebviewWindow) -> Option<WindowHandle> {
    window.hwnd().ok().map(|hwnd| WindowHandle::new(hwnd.0))
}

#[cfg(not(windows))]
fn current_handle(_window: &WebviewWindow) -> Option<WindowHandle> {
    None
}

/// Whether `handle` is the window that the entry has now, and not one that was replaced.
fn is_current(entry: &LayerEntry, handle: Option<WindowHandle>) -> bool {
    handle.is_some() && entry.handle == handle
}

/// The handle of `window`, if it is a layer in use: not replaced, not broken.
///
/// The layer commands are not `async`, so Tauri runs them on the main thread, like the event that
/// forgets a destroyed window: that one cannot come between this check and its use.
fn layer_in_use(window: &WebviewWindow, layers: &Layers) -> Option<WindowHandle> {
    let handle = current_handle(window);
    let state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
    let entry = state.entries.get(window.label())?;
    (!state.exiting && is_current(entry, handle) && !entry.recovery.is_rebuilding())
        .then_some(handle)
        .flatten()
}

fn require_layer(label: &str) -> Result<(), String> {
    if is_layer_label(label) {
        Ok(())
    } else {
        Err("not a layer window".to_owned())
    }
}

#[tauri::command]
pub fn layer_notes<R: Runtime>(
    window: WebviewWindow<R>,
    layers: State<'_, Layers>,
) -> Result<Vec<LayerNote>, String> {
    require_layer(window.label())?;
    let state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(state
        .entries
        .get(window.label())
        .map(|entry| entry.notes.clone())
        .unwrap_or_default())
}

#[tauri::command]
pub fn set_layer_papers(
    window: WebviewWindow,
    layers: State<'_, Layers>,
    papers: Vec<Vec<(f64, f64)>>,
    ratio: f64,
) -> Result<(), String> {
    require_layer(window.label())?;
    // An error, so that the page does not go on to report itself ready.
    let handle = layer_in_use(&window, &layers).ok_or_else(|| "not a layer in use".to_owned())?;
    let polygons: Vec<Polygon> = papers
        .iter()
        .map(|points| Polygon::new(points, ratio))
        .collect();
    // The page may be faster than the first show, and papers of an unknown window are lost.
    overlay::register(handle).map_err(|e| e.to_string())?;
    overlay::set_papers(handle, polygons).map_err(|e| e.to_string())?;
    // The ready watcher may have given the layer up meanwhile, on its own thread.
    if layer_in_use(&window, &layers).is_none() {
        overlay::clear(handle);
        return Err("not a layer in use".to_owned());
    }
    Ok(())
}

#[tauri::command]
pub fn press_layer(window: WebviewWindow, layers: State<'_, Layers>) -> Result<(), String> {
    require_layer(window.label())?;
    let Some(handle) = layer_in_use(&window, &layers) else {
        return Ok(());
    };
    #[cfg(feature = "layer-test")]
    {
        if let Some(sender) = layers
            .hits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            let _ = sender.send(window.label().to_owned());
        }
    }
    if is_normal_layer(window.label()) {
        overlay::raise(handle).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn layer_ready(window: WebviewWindow, layers: State<'_, Layers>) -> Result<(), String> {
    require_layer(window.label())?;
    let handle = current_handle(&window);
    let mut state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = state.entries.get_mut(window.label())
        && is_current(entry, handle)
    {
        let generation = entry.recovery.generation();
        entry.recovery.mark_ready(generation, Instant::now());
    }
    Ok(())
}

#[tauri::command]
pub fn layer_failed(
    app: AppHandle,
    window: WebviewWindow,
    layers: State<'_, Layers>,
) -> Result<(), String> {
    require_layer(window.label())?;
    let handle = current_handle(&window);
    let generation = {
        let state = layers.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .entries
            .get(window.label())
            .filter(|entry| is_current(entry, handle))
            .map(|entry| entry.recovery.generation())
    };
    if let Some(generation) = generation {
        report_broken(&app, window.label(), generation, "page_failed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_escalates_and_never_gives_up() {
        let start = Instant::now();
        let mut recovery = RecoveryState::new(start);
        let expected = [0, 1, 5, 30, 60, 60, 60];
        let mut now = start;

        for seconds in expected {
            let generation = recovery.start_build(now);
            now += Duration::from_secs(1);
            assert_eq!(
                recovery.report_broken(generation, now),
                Some(Duration::from_secs(seconds)),
                "expected {seconds}s delay"
            );
        }
    }

    #[test]
    fn staying_ready_for_sixty_seconds_resets_backoff() {
        let start = Instant::now();
        let mut recovery = RecoveryState::new(start);

        let g1 = recovery.start_build(start);
        assert_eq!(
            recovery.report_broken(g1, start + Duration::from_secs(1)),
            Some(Duration::from_secs(0))
        );

        // Ready for only 59 s does not reset.
        let g2 = recovery.start_build(start + Duration::from_secs(2));
        assert!(recovery.mark_ready(g2, start + Duration::from_secs(3)));
        assert_eq!(
            recovery.report_broken(g2, start + Duration::from_secs(62)),
            Some(Duration::from_secs(1))
        );

        // Ready for 60 s resets to 0 s.
        let g3 = recovery.start_build(start + Duration::from_secs(63));
        assert!(recovery.mark_ready(g3, start + Duration::from_secs(64)));
        assert_eq!(
            recovery.report_broken(g3, start + Duration::from_secs(124)),
            Some(Duration::from_secs(0))
        );
    }

    #[test]
    fn duplicate_or_stale_reports_do_not_trigger_a_second_rebuild() {
        let start = Instant::now();
        let mut recovery = RecoveryState::new(start);

        let g1 = recovery.start_build(start);
        assert_eq!(
            recovery.report_broken(g1, start + Duration::from_secs(1)),
            Some(Duration::from_secs(0))
        );
        // Second report for the same window is ignored.
        assert_eq!(
            recovery.report_broken(g1, start + Duration::from_secs(2)),
            None
        );

        // Report for an older generation after rebuild started is ignored.
        let g2 = recovery.start_build(start + Duration::from_secs(3));
        assert_eq!(
            recovery.report_broken(g1, start + Duration::from_secs(4)),
            None
        );
        assert!(!recovery.mark_ready(g1, start + Duration::from_secs(4)));
        assert!(recovery.mark_ready(g2, start + Duration::from_secs(5)));
    }

    #[test]
    fn ready_timeout_triggers_at_twenty_seconds_unless_ready() {
        let start = Instant::now();
        let mut recovery = RecoveryState::new(start);

        let g1 = recovery.start_build(start);
        assert_eq!(
            recovery.check_ready_timeout(g1, start + Duration::from_secs(19)),
            None
        );
        assert_eq!(
            recovery.check_ready_timeout(g1, start + Duration::from_secs(20)),
            Some(Duration::from_secs(0))
        );
        // Already rebuilding, so another timeout check does nothing.
        assert_eq!(
            recovery.check_ready_timeout(g1, start + Duration::from_secs(40)),
            None
        );

        let g2 = recovery.start_build(start + Duration::from_secs(41));
        assert!(recovery.mark_ready(g2, start + Duration::from_secs(42)));
        assert_eq!(
            recovery.check_ready_timeout(g2, start + Duration::from_secs(100)),
            None
        );
    }

    #[test]
    fn only_layer_labels_are_accepted() {
        assert!(is_layer_label("layer-0-pinned"));
        assert!(is_layer_label("layer-0-normal"));
        assert!(is_normal_layer("layer-0-normal"));
        assert!(!is_normal_layer("layer-0-pinned"));
        assert!(!is_layer_label("about"));
        assert!(!is_layer_label("main"));
    }
}
