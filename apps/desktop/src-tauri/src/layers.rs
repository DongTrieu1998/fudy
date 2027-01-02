//! The only module that creates note layer windows.
//!
//! Each monitor gets at most two transparent overlay windows: `layer-<n>-normal` (built first)
//! and `layer-<n>-pinned` (always on top). The pinned one is made even without notes, because a
//! window takes too long to build for a new note to wait for it. The normal one is made only when
//! it has notes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use fudy_core::{Height, PaperColor, PlacedNote};
use fudy_platform::overlay::{self, WindowHandle};
use fudy_platform::shape::Polygon;
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Runtime, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::logs;
use crate::placement::Screen;

const LAYER_PREFIX: &str = "layer-";
const PINNED_SUFFIX: &str = "-pinned";
const NORMAL_SUFFIX: &str = "-normal";

/// How long a newly built layer has to call `layer_ready` before it is treated as broken.
const READY_TIMEOUT: Duration = Duration::from_secs(20);
/// A layer that stays ready this long resets its failure backoff to 0 s.
const STABLE_FOR: Duration = Duration::from_secs(60);
/// How long a newly created note's wish for the keyboard counts: long enough for a layer to be
/// built, short enough that the user is still waiting for it.
const FOCUS_TIMEOUT: Duration = Duration::from_secs(10);
/// Tells a page to load its notes again.
const NOTES_EVENT: &str = "layer:notes";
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
    pub height: Height,
    pub color: PaperColor,
    pub pinned: bool,
    pub title: String,
    pub body: String,
}

/// What a layer page shows. No `Debug`: it would print the notes.
#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LayerContent {
    pub notes: Vec<LayerNote>,
    /// A note that the user has just made, which should get the keyboard.
    pub focus: Option<String>,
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

#[derive(Clone)]
struct FocusWish {
    id: String,
    at: Instant,
}

impl FocusWish {
    fn is_fresh(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < FOCUS_TIMEOUT
    }
}

struct LayerEntry {
    pinned: bool,
    screen: usize,
    notes: Vec<LayerNote>,
    focus: Option<FocusWish>,
    handle: Option<WindowHandle>,
    recovery: RecoveryState,
}

impl LayerEntry {
    fn new(screen: usize, pinned: bool, notes: Vec<LayerNote>, now: Instant) -> Self {
        Self {
            pinned,
            screen,
            notes,
            focus: None,
            handle: None,
            recovery: RecoveryState::new(now),
        }
    }
}

/// What `put` leaves to do once the state is unlocked.
#[derive(Debug, PartialEq, Eq)]
enum Put {
    /// The layer is there: its page has to load again.
    Reload(String),
    /// The layer has to be built.
    Build(String),
    /// The layers are not open yet.
    Waiting,
}

#[derive(Default)]
struct LayersState {
    exiting: bool,
    /// The screens that the layers were opened on, the primary one first. Empty until then.
    screens: Vec<Screen>,
    entries: HashMap<String, LayerEntry>,
    /// A note made before the layers were open that should get the keyboard.
    early_focus: Option<FocusWish>,
}

impl LayersState {
    /// Fills the entries of a start and returns the labels to build, in order.
    fn open(
        &mut self,
        screens: Vec<Screen>,
        notes_by_screen: Vec<Vec<LayerNote>>,
        now: Instant,
    ) -> Result<Vec<String>, String> {
        if !self.screens.is_empty() {
            return Err("layers are already shown".to_owned());
        }
        let mut notes_by_screen = notes_by_screen.into_iter();
        let mut labels = Vec::new();
        for screen in 0..screens.len() {
            let (pinned_notes, normal_notes): (Vec<_>, Vec<_>) = notes_by_screen
                .next()
                .unwrap_or_default()
                .into_iter()
                .partition(|note| note.pinned);
            // Normal layer first so the pinned layer ends up above it.
            for (pinned, notes) in [(false, normal_notes), (true, pinned_notes)] {
                if !pinned && notes.is_empty() {
                    continue;
                }
                let label = layer_label(screen, pinned);
                self.entries
                    .insert(label.clone(), LayerEntry::new(screen, pinned, notes, now));
                labels.push(label);
            }
        }
        self.screens = screens;
        if let Some(wish) = self.early_focus.take() {
            self.focus_on(wish);
        }
        Ok(labels)
    }

    /// Gives the keyboard wish to the layer that holds the note, and takes it from the others:
    /// only the newest note gets the keyboard.
    fn focus_on(&mut self, wish: FocusWish) {
        for entry in self.entries.values_mut() {
            let holds = entry.notes.iter().any(|note| note.id == wish.id);
            entry.focus = holds.then(|| wish.clone());
        }
    }

    fn put(&mut self, screen: usize, note: LayerNote, focus: bool, now: Instant) -> Put {
        let wish = focus.then(|| FocusWish {
            id: note.id.clone(),
            at: now,
        });
        if self.screens.is_empty() {
            // `open` gets the note from the database.
            self.early_focus = wish.or_else(|| self.early_focus.take());
            return Put::Waiting;
        }
        let screen = if screen < self.screens.len() {
            screen
        } else {
            0
        };
        let pinned = note.pinned;
        let label = layer_label(screen, pinned);
        let put = if self.entries.contains_key(&label) {
            Put::Reload(label.clone())
        } else {
            Put::Build(label.clone())
        };
        self.entries
            .entry(label)
            .or_insert_with(|| LayerEntry::new(screen, pinned, Vec::new(), now))
            .notes
            .push(note);
        if let Some(wish) = wish {
            self.focus_on(wish);
        }
        put
    }

    /// The top left corners of the notes of a screen, in both layers.
    fn positions(&self, screen: usize) -> Vec<(f64, f64)> {
        self.entries
            .values()
            .filter(|entry| entry.screen == screen)
            .flat_map(|entry| entry.notes.iter().map(|note| (note.x, note.y)))
            .collect()
    }

    fn note_changed(&mut self, placed: &PlacedNote) {
        let id = placed.note.id.to_string();
        for note in self
            .entries
            .values_mut()
            .flat_map(|entry| entry.notes.iter_mut())
            .filter(|note| note.id == id)
        {
            note.title.clone_from(&placed.note.title);
            note.body.clone_from(&placed.note.body);
            note.color = placed.note.color;
        }
    }

    fn content(&self, label: &str, now: Instant) -> LayerContent {
        let entry = self.entries.get(label);
        LayerContent {
            notes: entry.map(|entry| entry.notes.clone()).unwrap_or_default(),
            focus: entry
                .and_then(|entry| entry.focus.as_ref())
                .filter(|wish| wish.is_fresh(now))
                .map(|wish| wish.id.clone()),
        }
    }

    /// The handle of `label`, if it is a layer in use: not exiting, not replaced, not broken.
    fn in_use(&self, label: &str, handle: Option<WindowHandle>) -> Option<WindowHandle> {
        let entry = self.entries.get(label)?;
        (!self.exiting && is_current(entry, handle) && !entry.recovery.is_rebuilding())
            .then_some(handle)
            .flatten()
    }

    /// Takes the keyboard wish for `id` only while `handle` is still the layer in use, so a
    /// broken or replaced layer keeps the wish for its replacement.
    fn take_focus_if_in_use(
        &mut self,
        label: &str,
        handle: Option<WindowHandle>,
        id: &str,
        now: Instant,
    ) -> Option<WindowHandle> {
        let handle = self.in_use(label, handle)?;
        self.take_focus(label, id, now).then_some(handle)
    }

    /// Whether the layer still wishes the keyboard for that note. The wish is then gone, and an
    /// expired wish is removed too.
    fn take_focus(&mut self, label: &str, id: &str, now: Instant) -> bool {
        let Some(entry) = self.entries.get_mut(label) else {
            return false;
        };
        if entry.focus.as_ref().is_some_and(|wish| !wish.is_fresh(now)) {
            entry.focus = None;
            return false;
        }
        entry.focus.take_if(|wish| wish.id == id).is_some()
    }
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

    fn lock(&self) -> MutexGuard<'_, LayersState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The screens that the layers cover, the primary one first. `None` until they are open.
    pub fn screens(&self) -> Option<Vec<Screen>> {
        let state = self.lock();
        (!state.screens.is_empty()).then(|| state.screens.clone())
    }

    /// The top left corners of all notes on that screen.
    pub fn positions(&self, screen: usize) -> Vec<(f64, f64)> {
        self.lock().positions(screen)
    }

    /// Brings the copy of a note up to date. No window is called.
    pub fn note_changed(&self, placed: &PlacedNote) {
        self.lock().note_changed(placed);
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

/// Opens the layers of every screen in `screens` (primary one first) with the notes of each.
/// Returns an error and creates nothing on platforms where click-through is unsupported.
pub fn open(
    app: &AppHandle,
    screens: Vec<Screen>,
    notes_by_screen: Vec<Vec<LayerNote>>,
) -> Result<Vec<String>, String> {
    if !overlay::SUPPORTED {
        return Err("note layers are not supported on this platform".to_owned());
    }
    if screens.is_empty() {
        return Err("no monitor found".to_owned());
    }

    let labels = app
        .state::<Layers>()
        .lock()
        .open(screens, notes_by_screen, Instant::now())?;

    let app_handle = app.clone();
    let planned = labels.clone();
    // Creating windows inside an event handler deadlocks on Windows; build on a worker thread,
    // one at a time.
    thread::spawn(move || {
        for label in planned {
            build_layer(&app_handle, &label);
        }
    });

    Ok(labels)
}

/// Puts a new note on the layer of that screen. With `focus`, the page gives it the keyboard.
pub fn add(app: &AppHandle, screen: usize, note: LayerNote, focus: bool) {
    let put = app
        .state::<Layers>()
        .lock()
        .put(screen, note, focus, Instant::now());
    match put {
        // A page that is still loading gets the note when it asks.
        Put::Reload(label) => {
            if let Err(error) = app.emit_to(label.as_str(), NOTES_EVENT, ()) {
                logs::error("layer.notes", &format!("{label}: {error}"));
            }
        }
        Put::Build(label) => {
            let app = app.clone();
            thread::spawn(move || build_layer(&app, &label));
        }
        Put::Waiting => {}
    }
}

fn build_layer(app: &AppHandle, label: &str) {
    let layers = app.state::<Layers>();
    let _build_guard = layers
        .build_lock
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    let (screen, pinned, generation) = {
        let mut guard = layers.lock();
        let state = &mut *guard;
        if state.exiting {
            return;
        }
        let Some(entry) = state.entries.get_mut(label) else {
            return;
        };
        let Some(screen) = state.screens.get(entry.screen) else {
            return;
        };
        let generation = entry.recovery.start_build(Instant::now());
        entry.handle = None;
        (screen.clone(), entry.pinned, generation)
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
            f64::from(screen.area_position.0) / screen.scale,
            f64::from(screen.area_position.1) / screen.scale,
        )
        .inner_size(screen.area().0, screen.area().1)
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
    let wanted_pos = PhysicalPosition::new(screen.area_position.0, screen.area_position.1);
    let wanted_size = PhysicalSize::new(screen.area_size.0, screen.area_size.1);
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
    layers.lock().in_use(window.label(), handle)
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
) -> Result<LayerContent, String> {
    require_layer(window.label())?;
    Ok(layers.lock().content(window.label(), Instant::now()))
}

/// Gives the keyboard to the layer of a note that the user has just made, once. A page cannot
/// take the keyboard by itself: only Rust knows which note was asked for.
#[tauri::command]
pub fn focus_layer(
    window: WebviewWindow,
    layers: State<'_, Layers>,
    id: String,
) -> Result<(), String> {
    require_layer(window.label())?;
    let handle = current_handle(&window);
    // Check that the layer is in use and take the wish under one lock so a broken or replaced
    // layer keeps the wish for its replacement; release the lock before `activate` calls the
    // window.
    let handle = layers
        .lock()
        .take_focus_if_in_use(window.label(), handle, &id, Instant::now());
    let Some(handle) = handle else {
        return Ok(());
    };
    overlay::activate(handle).map_err(|error| {
        logs::error("layer.focus", &format!("{}: {error}", window.label()));
        error.to_string()
    })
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
    use fudy_core::{Layout, Note, NoteId, NoteState};
    use uuid::Uuid;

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

    fn screen(primary: bool) -> Screen {
        Screen {
            key: if primary { "first" } else { "second" }.to_owned(),
            origin: (0, 0),
            size: (1920, 1080),
            area_position: (0, 0),
            area_size: (1920, 1040),
            scale: 1.0,
            primary,
        }
    }

    fn note(id: &str, pinned: bool, x: f64) -> LayerNote {
        LayerNote {
            id: id.to_owned(),
            x,
            y: 10.0,
            width: 236.0,
            height: Height::Auto,
            color: PaperColor::Cream,
            pinned,
            title: String::new(),
            body: String::new(),
        }
    }

    fn opened(notes: Vec<Vec<LayerNote>>) -> (LayersState, Vec<String>) {
        let mut state = LayersState::default();
        let screens = vec![screen(true), screen(false)];
        let labels = state.open(screens, notes, Instant::now()).unwrap();
        (state, labels)
    }

    fn ids(content: &LayerContent) -> Vec<&str> {
        content.notes.iter().map(|note| note.id.as_str()).collect()
    }

    #[test]
    fn every_screen_has_a_waiting_pinned_layer_and_a_normal_one_only_with_notes() {
        // F-NOTE-01/A1
        let now = Instant::now();
        let (state, labels) = opened(vec![vec![
            note("a", true, 1.0),
            note("b", false, 2.0),
            note("c", false, 3.0),
        ]]);
        assert_eq!(
            labels,
            ["layer-0-normal", "layer-0-pinned", "layer-1-pinned"]
        );
        assert_eq!(ids(&state.content("layer-0-normal", now)), ["b", "c"]);
        assert_eq!(ids(&state.content("layer-1-pinned", now)), [""; 0]);
        let mut positions = state.positions(0);
        positions.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(positions, [(1.0, 10.0), (2.0, 10.0), (3.0, 10.0)]);
        assert!(state.positions(1).is_empty());
    }

    #[test]
    fn layers_open_only_once() {
        let (mut state, _) = opened(Vec::new());
        assert!(
            state
                .open(vec![screen(true)], Vec::new(), Instant::now())
                .is_err()
        );
    }

    #[test]
    fn a_new_note_reloads_its_layer_and_waits_there_for_the_keyboard() {
        let now = Instant::now();
        let (mut state, _) = opened(Vec::new());
        let put = state.put(1, note("a", true, 1.0), true, now);
        assert_eq!(put, Put::Reload("layer-1-pinned".to_owned()));
        // A page that loads late, or again, still gets it.
        for _ in 0..2 {
            assert_eq!(
                state.content("layer-1-pinned", now).focus.as_deref(),
                Some("a")
            );
        }
        assert!(!state.take_focus("layer-0-pinned", "a", now));
        assert!(!state.take_focus("layer-1-pinned", "b", now));
        assert!(state.take_focus("layer-1-pinned", "a", now));
        assert!(!state.take_focus("layer-1-pinned", "a", now));
        assert_eq!(state.content("layer-1-pinned", now).focus, None);
    }

    #[test]
    fn only_the_newest_note_gets_the_keyboard() {
        let now = Instant::now();
        let (mut state, _) = opened(Vec::new());
        state.put(0, note("a", true, 1.0), true, now);
        state.put(0, note("b", true, 2.0), true, now);
        assert!(!state.take_focus("layer-0-pinned", "a", now));
        state.put(1, note("c", true, 3.0), true, now);
        assert_eq!(state.content("layer-0-pinned", now).focus, None);
        assert_eq!(
            state.content("layer-1-pinned", now).focus.as_deref(),
            Some("c")
        );
    }

    #[test]
    fn a_missing_layer_is_built() {
        let now = Instant::now();
        let (mut state, _) = opened(Vec::new());
        let put = state.put(0, note("a", false, 1.0), false, now);
        assert_eq!(put, Put::Build("layer-0-normal".to_owned()));
        assert_eq!(ids(&state.content("layer-0-normal", now)), ["a"]);
        // A screen that has no layer is the primary one.
        let put = state.put(7, note("b", true, 1.0), false, now);
        assert_eq!(put, Put::Reload("layer-0-pinned".to_owned()));
    }

    #[test]
    fn a_note_made_before_the_layers_are_open_still_gets_the_keyboard() {
        let now = Instant::now();
        let mut state = LayersState::default();
        let put = state.put(0, note("a", true, 1.0), true, now);
        assert_eq!(put, Put::Waiting);
        let notes = vec![vec![note("a", true, 1.0)]];
        state.open(vec![screen(true)], notes, now).unwrap();
        assert_eq!(
            state.content("layer-0-pinned", now).focus.as_deref(),
            Some("a")
        );
    }

    #[test]
    fn a_keyboard_wish_expires_after_the_limit() {
        let start = Instant::now();
        let (mut state, _) = opened(Vec::new());
        state.put(0, note("a", true, 1.0), true, start);

        let just_before = start + FOCUS_TIMEOUT - Duration::from_millis(1);
        assert_eq!(
            state
                .content("layer-0-pinned", just_before)
                .focus
                .as_deref(),
            Some("a")
        );

        let just_after = start + FOCUS_TIMEOUT + Duration::from_millis(1);
        assert_eq!(state.content("layer-0-pinned", just_after).focus, None);
        assert!(!state.take_focus("layer-0-pinned", "a", just_after));
        assert!(state.entries["layer-0-pinned"].focus.is_none());

        state.put(0, note("b", true, 2.0), true, start);
        assert!(state.take_focus("layer-0-pinned", "b", just_before));
    }

    #[test]
    fn an_early_keyboard_wish_keeps_its_click_time_and_expires_after_the_limit() {
        let clicked = Instant::now();
        let opened_at = clicked + Duration::from_secs(6);
        let mut state = LayersState::default();
        assert_eq!(
            state.put(0, note("a", true, 1.0), true, clicked),
            Put::Waiting
        );
        let notes = vec![vec![note("a", true, 1.0)]];
        state.open(vec![screen(true)], notes, opened_at).unwrap();

        let just_before = clicked + FOCUS_TIMEOUT - Duration::from_millis(1);
        assert_eq!(
            state
                .content("layer-0-pinned", just_before)
                .focus
                .as_deref(),
            Some("a")
        );

        let just_after = clicked + FOCUS_TIMEOUT + Duration::from_millis(1);
        assert_eq!(state.content("layer-0-pinned", just_after).focus, None);
        assert!(!state.take_focus("layer-0-pinned", "a", just_after));
        assert!(state.entries["layer-0-pinned"].focus.is_none());

        let mut state = LayersState::default();
        state.put(0, note("b", true, 1.0), true, clicked);
        let notes = vec![vec![note("b", true, 1.0)]];
        state.open(vec![screen(true)], notes, opened_at).unwrap();
        assert!(state.take_focus("layer-0-pinned", "b", just_before));
    }

    #[test]
    fn a_broken_or_replaced_layer_does_not_consume_the_keyboard_wish() {
        let now = Instant::now();
        let (mut state, _) = opened(Vec::new());
        state.put(0, note("a", true, 1.0), true, now);

        let first = WindowHandle::new(std::ptr::without_provenance_mut(1));
        let second = WindowHandle::new(std::ptr::without_provenance_mut(2));
        let entry = state.entries.get_mut("layer-0-pinned").unwrap();
        let gen1 = entry.recovery.start_build(now);
        entry.handle = Some(first);

        // A replaced window (stale handle) keeps the wish for the current window.
        assert_eq!(
            state.take_focus_if_in_use("layer-0-pinned", Some(second), "a", now),
            None
        );
        assert_eq!(
            state.content("layer-0-pinned", now).focus.as_deref(),
            Some("a")
        );

        // A broken (rebuilding) layer keeps the wish for the replacement window.
        let entry = state.entries.get_mut("layer-0-pinned").unwrap();
        assert!(entry.recovery.report_broken(gen1, now).is_some());
        assert_eq!(
            state.take_focus_if_in_use("layer-0-pinned", Some(first), "a", now),
            None
        );
        assert_eq!(
            state.content("layer-0-pinned", now).focus.as_deref(),
            Some("a")
        );

        // Once rebuilt, the new window consumes the wish.
        let entry = state.entries.get_mut("layer-0-pinned").unwrap();
        entry.recovery.start_build(now);
        entry.handle = Some(second);
        assert_eq!(
            state.take_focus_if_in_use("layer-0-pinned", Some(second), "a", now),
            Some(second)
        );
        assert_eq!(state.content("layer-0-pinned", now).focus, None);
    }

    #[test]
    fn a_changed_note_is_up_to_date_for_a_rebuilt_layer() {
        let id = NoteId(Uuid::nil());
        let (mut state, _) = opened(vec![vec![note(&id.to_string(), true, 1.0)]]);
        state.note_changed(&PlacedNote {
            note: Note {
                id,
                title: "new title".into(),
                body: "new body".into(),
                color: PaperColor::Ivory,
                state: NoteState::Live,
                is_private: false,
                rev: 2,
                created_at: 0,
                updated_at: 0,
                trashed_at: None,
            },
            layout: Layout::default(),
        });
        let content = state.content("layer-0-pinned", Instant::now());
        let changed = &content.notes[0];
        assert_eq!((&*changed.title, &*changed.body), ("new title", "new body"));
        assert_eq!(changed.color, PaperColor::Ivory);
        assert_eq!(changed.x, 1.0);
    }
}
