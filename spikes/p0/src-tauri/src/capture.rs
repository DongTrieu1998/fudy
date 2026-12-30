//! The quick capture box and the system-wide shortcut that opens it (E-03).

use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::time::Instant;

use tauri::{
    AppHandle, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use tauri_plugin_global_shortcut::{GlobalShortcut, GlobalShortcutExt, ShortcutState};

pub const LABEL: &str = "capture";
/// The default of F-CAP-01.
pub const SHORTCUT: &str = "Ctrl+Alt+N";
/// Width from docs/04-thiet-ke-giao-dien.md, in logical pixels.
const SIZE: (f64, f64) = (580.0, 72.0);

/// What the latency test listens to. Never carries what was typed.
#[derive(Debug)]
pub enum Signal {
    BoxLoaded,
    Hotkey,
    Focused,
    Input,
    /// The page of the box answered the ping with this number.
    Pong(u32),
    /// Whether the box held exactly the text of the check with this number.
    Checked(u32, bool),
    /// A line printed by the decoy process.
    Decoy(String),
}

pub type Observer = Sender<(Signal, Instant)>;

#[derive(Default)]
pub struct Capture {
    observer: Option<Observer>,
    /// Why the shortcut does not work.
    failure: Mutex<Option<String>>,
}

impl Capture {
    pub fn observed(observer: Observer) -> Self {
        Self {
            observer: Some(observer),
            ..Self::default()
        }
    }

    pub fn failure(&self) -> Option<String> {
        self.failure.lock().ok()?.clone()
    }

    fn signal(&self, signal: Signal) {
        if let Some(observer) = &self.observer {
            // Stamped here, so the time spent in the channel is not measured.
            // A send only fails once the test is over.
            let _ = observer.send((signal, Instant::now()));
        }
    }
}

/// Creates the box, hidden so that it opens fast, and takes the shortcut.
/// A failure is kept for the control window; the app carries on without it.
pub fn install(app: &AppHandle) {
    if let Err(message) = try_install(app) {
        crate::log(&format!("quick capture: {message}"));
        if let Ok(mut failure) = app.state::<Capture>().failure.lock() {
            *failure = Some(message);
        }
    }
}

fn try_install(app: &AppHandle) -> Result<(), String> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("capture.html".into()))
        .title("Fudy P0: ghi nhanh")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        // Not `focused(false)`: the first showing would then not get the keyboard.
        .visible(false)
        .build()
        .map_err(|e| format!("cannot create the box: {e}"))?;
    let hidden = window.clone();
    window.on_window_event(move |event| {
        // Alt+F4 must not destroy the only box there is.
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            hide(&hidden);
        }
    });
    app.plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .map_err(|e| format!("cannot use global shortcuts: {e}"))?;
    register(app)
}

fn register(app: &AppHandle) -> Result<(), String> {
    app.global_shortcut()
        .on_shortcut(SHORTCUT, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                app.state::<Capture>().signal(Signal::Hotkey);
                if let Err(error) = show(app) {
                    crate::log(&format!("cannot show the capture box: {error}"));
                }
            }
        })
        .map_err(|e| format!("cannot register {SHORTCUT}, another app may be using it: {e}"))
}

/// Gives the shortcut up for a while, and puts the box away.
pub fn release(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        hide(&window);
    }
    // `global_shortcut` panics without the plugin.
    if app.try_state::<GlobalShortcut<Wry>>().is_none()
        || !app.global_shortcut().is_registered(SHORTCUT)
    {
        return;
    }
    if let Err(error) = app.global_shortcut().unregister(SHORTCUT) {
        crate::log(&format!(
            "quick capture: cannot release {SHORTCUT}: {error}"
        ));
    }
    // global-hotkey 0.8 on X11 leaves the release in its send buffer, and the
    // key stays taken. Asking again sends it; the answer does not matter.
    if cfg!(target_os = "linux") {
        let _ = app.global_shortcut().unregister(SHORTCUT);
    }
}

/// Takes the shortcut again after [`release`].
pub fn reclaim(app: &AppHandle) {
    let ready =
        app.try_state::<GlobalShortcut<Wry>>().is_some() && app.get_webview_window(LABEL).is_some();
    if !ready || app.global_shortcut().is_registered(SHORTCUT) {
        return;
    }
    let outcome = register(app);
    if let Err(message) = &outcome {
        crate::log(&format!("quick capture: {message}"));
    }
    if let Ok(mut failure) = app.state::<Capture>().failure.lock() {
        *failure = outcome.err();
    }
}

fn show(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    if !window.is_visible()?
        && let Err(error) = place(&window)
    {
        // Better in the wrong place than not at all.
        crate::log(&format!("cannot place the capture box: {error}"));
    }
    window.show()?;
    window.set_focus()
}

/// Centred, a fifth of the way down the monitor that has the pointer.
fn place(window: &WebviewWindow) -> tauri::Result<()> {
    let app = window.app_handle();
    let pointer = app.cursor_position()?;
    let monitor = match app.monitor_from_point(pointer.x, pointer.y)? {
        Some(monitor) => Some(monitor),
        None => app.primary_monitor()?,
    };
    let Some(monitor) = monitor else {
        return Ok(());
    };
    let area = monitor.work_area();
    let width = (SIZE.0 * monitor.scale_factor()).round() as i32;
    let x = area.position.x + (area.size.width as i32 - width) / 2;
    let y = area.position.y + (area.size.height / 5) as i32;
    window.set_position(PhysicalPosition::new(x, y))
}

// The system gives the keyboard back to the window that had it. macOS does not,
// which this spike leaves open.
fn hide(window: &WebviewWindow) {
    if let Err(error) = window.hide() {
        crate::log(&format!("cannot hide the capture box: {error}"));
    }
}

fn signal_from(window: &WebviewWindow, capture: &Capture, signal: Signal) {
    if window.label() == LABEL {
        capture.signal(signal);
    }
}

#[tauri::command]
pub fn capture_loaded(window: WebviewWindow, capture: State<'_, Capture>) {
    signal_from(&window, &capture, Signal::BoxLoaded);
}

#[tauri::command]
pub fn capture_focused(window: WebviewWindow, capture: State<'_, Capture>) {
    signal_from(&window, &capture, Signal::Focused);
}

#[tauri::command]
pub fn capture_input(window: WebviewWindow, capture: State<'_, Capture>) {
    signal_from(&window, &capture, Signal::Input);
}

/// Only the latency test asks for this, to learn what the page still had queued.
#[tauri::command]
pub fn capture_pong(window: WebviewWindow, capture: State<'_, Capture>, number: u32) {
    signal_from(&window, &capture, Signal::Pong(number));
}

/// Only the latency test asks for this. The answer is a yes or no, so the text
/// stays in the page.
#[tauri::command]
pub fn capture_checked(
    window: WebviewWindow,
    capture: State<'_, Capture>,
    number: u32,
    matches: bool,
) {
    signal_from(&window, &capture, Signal::Checked(number, matches));
}

#[tauri::command]
pub fn capture_hide(window: WebviewWindow) {
    if window.label() == LABEL {
        hide(&window);
    }
}

/// The shortcut for the control window; an error if it does not work. The
/// details are on stderr.
#[tauri::command]
pub fn capture_status(capture: State<'_, Capture>) -> Result<&'static str, &'static str> {
    match capture.failure() {
        None => Ok(SHORTCUT),
        Some(_) => Err(SHORTCUT),
    }
}
