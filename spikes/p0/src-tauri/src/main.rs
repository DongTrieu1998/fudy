// Without this, a release build on Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod capture;
mod capture_decoy;
mod capture_stats;
mod capture_test;
mod checklist;
mod checklist_items;
mod click_test;
mod click_through;
mod foreground;
mod foreground_test;
mod layer_test;
mod layers;
mod layout;
mod measure;
mod panel;
mod power;
mod procs;
mod report;
mod results;
mod scene;
mod shape;

use std::collections::HashSet;
use std::io::Write;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::ipc::Channel;
use tauri::{
    AppHandle, LogicalPosition, Manager, PhysicalPosition, RunEvent, State, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use args::{Approach, Args};
use scene::{Note, Scene};

const SMOKE_TIMEOUT: Duration = Duration::from_secs(30);
const CONTROL_LABEL: &str = "main";

struct Smoke {
    enabled: bool,
    /// Windows that have not painted yet.
    pending: Arc<Mutex<HashSet<String>>>,
    ui_loaded: Arc<AtomicBool>,
}

impl Smoke {
    fn expect(&self, labels: impl IntoIterator<Item = String>) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.extend(labels);
        }
    }
}

/// Called by each window once it has loaded and painted everything it shows.
#[tauri::command]
fn ui_ready(app: AppHandle, window: WebviewWindow, smoke: State<'_, Smoke>) {
    let all_painted = smoke
        .pending
        .lock()
        .is_ok_and(|mut pending| pending.remove(window.label()) && pending.is_empty());
    if all_painted {
        smoke.ui_loaded.store(true, Ordering::SeqCst);
        app.state::<measure::Probe>().painted(&app);
        if smoke.enabled {
            app.exit(0);
        }
    }
}

/// The notes the calling window has to draw.
#[tauri::command]
fn scene_notes(window: WebviewWindow, scene: State<'_, Scene>) -> Result<Vec<Note>, String> {
    scene
        .notes_of(window.label())
        .ok_or_else(|| format!("no notes for window {}", window.label()))
}

/// Called by a window that cannot draw its notes. Left open, such a window is
/// invisible and, as an overlay, blocks every click.
#[tauri::command]
fn ui_failed(
    app: AppHandle,
    window: WebviewWindow,
    smoke: State<'_, Smoke>,
    scene: State<'_, Scene>,
    message: String,
) -> Result<(), String> {
    log(&format!("window {} failed: {message}", window.label()));
    let request = scene::request_of(window.label());
    // A window of a superseded opening is on its way out; newer notes must stay.
    if request.is_some_and(|request| !scene.is_latest(request)) {
        return Ok(());
    }
    // Without a control window there is nobody left to tell, or to try again.
    if smoke.enabled || app.get_webview_window(CONTROL_LABEL).is_none() {
        app.exit(1);
        return Ok(());
    }
    match request {
        Some(request) if scene.cancel(request) => {
            scene.set_failure(Some(message));
            scene::close(&app, |other| other == request).map_err(|e| e.to_string())
        }
        // Superseded just now, or not a note window at all.
        _ => Ok(()),
    }
}

/// Moves the calling note window of approach A so that the point `x`, `y` of it,
/// in CSS pixels, is under the pointer again. No other window can be moved.
// Not async: moves then run on the main thread, in the order they were sent.
#[tauri::command]
fn move_note(window: WebviewWindow, x: f64, y: f64, ratio: f64) -> Result<(), String> {
    if !window.label().starts_with(scene::NOTE_PREFIX) {
        return Err(format!("window {} cannot be moved", window.label()));
    }
    let app = window.app_handle();
    let pointer = app.cursor_position().map_err(|e| e.to_string())?;
    // macOS places windows in points, and reports the pointer in pixels of the
    // primary monitor whichever one it is on.
    let moved = if cfg!(target_os = "macos") {
        let primary = app.primary_monitor().map_err(|e| e.to_string())?;
        let pointer = pointer.to_logical::<f64>(primary.map_or(1.0, |m| m.scale_factor()));
        let (x, y) = layout::dragged_to((pointer.x, pointer.y), (x, y), 1.0);
        window.set_position(LogicalPosition::new(x, y))
    } else {
        let (x, y) = layout::dragged_to((pointer.x, pointer.y), (x, y), ratio);
        window.set_position(PhysicalPosition::new(x, y))
    };
    moved.map_err(|e| e.to_string())
}

/// Lets the control window hear when the notes are gone, however they were closed.
#[tauri::command]
fn watch_notes(on_closed: Channel<Option<String>>, scene: State<'_, Scene>) {
    scene.watch(on_closed);
}

// Async, because creating a window from a synchronous command deadlocks on Windows.
/// Returns false if a later request took over before the notes were all open.
#[tauri::command]
async fn open_notes(app: AppHandle, approach: String, count: u32) -> Result<bool, String> {
    let approach = Approach::parse(&approach)?;
    let count = args::check_count(count)?;
    let scene = app.state::<Scene>();
    let request = scene.request();
    // After taking the request: a measurement that starts now closes these notes.
    if app.state::<panel::Panel>().is_running() {
        return Err("Đang đo, chưa mở note được.".to_string());
    }
    if let Err(message) = open_for_control(&app, approach, count, request) {
        // An old request's error is none of the newer notes' business.
        if !scene.is_latest(request) {
            log(&format!("superseded opening failed: {message}"));
            return Ok(false);
        }
        scene.set_failure(Some(message.clone()));
        scene::close(&app, |other| other == request).map_err(|e| e.to_string())?;
        return Err(message);
    }
    Ok(scene.is_latest(request))
}

fn open_for_control(
    app: &AppHandle,
    approach: Approach,
    count: u32,
    request: u64,
) -> Result<(), String> {
    let scene = app.state::<Scene>();
    scene.set_failure(None);
    // Only older notes: a later request may already have opened its own.
    scene::close(app, |other| other < request).map_err(|e| e.to_string())?;
    let plans = scene.plan(app, approach, count, request)?;
    // The control window keeps the keyboard, so Esc works right away.
    scene::open(app, &plans, false, request).map_err(|e| e.to_string())?;
    if let Some(control) = app.get_webview_window(CONTROL_LABEL)
        && scene.is_latest(request)
    {
        // The notes are always on top and would otherwise cover "Đóng note". This
        // relies on the flag being off by now: setting it twice raises nothing.
        control
            .set_always_on_top(true)
            .and_then(|()| control.set_focus())
            .map_err(|e| e.to_string())?;
        // Closed in the meantime: nothing to stay above.
        if !scene.is_latest(request) {
            control
                .set_always_on_top(false)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
async fn close_notes(app: AppHandle) -> Result<(), String> {
    let request = app.state::<Scene>().request();
    scene::close(&app, |other| other < request).map_err(|e| e.to_string())
}

/// Puts the control window back to normal once no note window is left.
fn after_window_destroyed(app: &AppHandle, destroyed: &str) {
    let notes_left = app
        .webview_windows()
        .keys()
        .any(|label| label != destroyed && scene::is_note_window(label));
    if notes_left || !scene::is_note_window(destroyed) {
        return;
    }
    if let Some(control) = app.get_webview_window(CONTROL_LABEL) {
        let restored = control
            .set_always_on_top(false)
            .and_then(|()| app.state::<Scene>().report_closed());
        if let Err(error) = restored {
            log(&format!("cannot update the control window: {error}"));
        }
    }
}

/// Opens what the command line asked for.
fn start(app: &AppHandle, args: &Args) -> Result<(), String> {
    let smoke = app.state::<Smoke>();
    if let Some((approach, count)) = args.scene {
        app.state::<measure::Probe>().requested();
        let scene = app.state::<Scene>();
        let request = scene.request();
        let plans = scene.plan(app, approach, count, request)?;
        smoke.expect(plans.iter().map(|p| p.label.clone()));
        scene::open(app, &plans, true, request).map_err(|e| e.to_string())
    } else {
        smoke.expect([CONTROL_LABEL.to_string()]);
        let config = app
            .config()
            .app
            .windows
            .iter()
            .find(|w| w.label == CONTROL_LABEL)
            .ok_or("the control window is missing from tauri.conf.json")?;
        WebviewWindowBuilder::from_config(app, config)
            .and_then(|builder| builder.build())
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

/// Writes to stderr. Not eprintln: it panics when stderr is closed, and the exit
/// that usually follows would never run.
fn log(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}

/// Reports a failure and leaves with `code`.
fn fail(code: i32, message: &str) -> ! {
    log(message);
    std::process::exit(code);
}

/// One place only: the macro cannot be expanded twice on macOS.
fn context() -> tauri::Context {
    tauri::generate_context!()
}

fn main() {
    let argv: Vec<_> = std::env::args_os().skip(1).collect();
    panel::leave_with_panel(&argv);
    if argv.iter().any(|arg| arg == "--measure") {
        std::process::exit(measure::run(&argv));
    }
    if let Some(code) = capture_test::run_if_requested(std::env::args().skip(1)) {
        std::process::exit(code);
    }
    if let Some(code) = foreground_test::run_if_requested(std::env::args().skip(1)) {
        std::process::exit(code);
    }

    let parsed = match click_test::requested(std::env::args().skip(1)) {
        Some(mode) => mode.map(|mode| {
            let args = Args {
                smoke: false,
                scene: None,
            };
            (args, Some(mode))
        }),
        None => args::parse(std::env::args().skip(1)).map(|args| (args, None)),
    };
    let (args, click_test) = parsed.unwrap_or_else(|message| fail(2, &message));

    let ui_loaded = Arc::new(AtomicBool::new(false));
    let smoke = args.smoke;
    let pending = Arc::new(Mutex::new(HashSet::<String>::new()));
    if smoke {
        let pending = Arc::clone(&pending);
        // A plain thread and a hard exit: it must fire even if the event loop is stuck.
        std::thread::spawn(move || {
            std::thread::sleep(SMOKE_TIMEOUT);
            // try_lock: whatever is stuck may be holding the lock.
            let waiting = match pending.try_lock() {
                Ok(pending) => {
                    let mut labels: Vec<&str> = pending.iter().map(String::as_str).collect();
                    labels.sort_unstable();
                    format!("{} window(s) pending: {}", labels.len(), labels.join(", "))
                }
                Err(_) => "the list of pending windows is locked".to_string(),
            };
            fail(
                1,
                &format!(
                    "smoke: the UI did not load within {} s; {waiting}",
                    SMOKE_TIMEOUT.as_secs()
                ),
            );
        });
    }

    let app = tauri::Builder::default()
        .manage(Smoke {
            enabled: smoke,
            pending,
            ui_loaded: Arc::clone(&ui_loaded),
        })
        .manage(Scene::default())
        .manage(panel::Panel::default())
        .manage(checklist::Store::default())
        .manage(capture::Capture::default())
        .manage(measure::Probe::from_env())
        .manage(foreground::Shown::default())
        .invoke_handler(tauri::generate_handler![
            ui_ready,
            ui_failed,
            scene_notes,
            move_note,
            watch_notes,
            layers::watch_layer,
            layers::switch_layer,
            layers::raise_layer,
            layers::note_drawn,
            layers::layer_hidden,
            open_notes,
            close_notes,
            capture::capture_loaded,
            capture::capture_focused,
            capture::capture_input,
            capture::capture_hide,
            capture::capture_status,
            click_through::set_note_shapes,
            click_test::click_seen,
            foreground::watch_foreground,
            panel::start_measure,
            panel::stop_measure,
            checklist::load_checklist,
            checklist::save_checklist,
            results::results_folder,
            results::open_results
        ])
        .setup(move |app| {
            // Normal use only: a hidden window would keep a --scene run alive.
            if !args.smoke && args.scene.is_none() && click_test.is_none() {
                capture::install(app.handle());
                foreground::install(app.handle());
            }
            let started = match click_test {
                Some(mode) => click_test::start(app.handle(), mode),
                None => start(app.handle(), &args),
            };
            if let Err(message) = started {
                fail(1, &format!("cannot open the windows: {message}"));
            }
            Ok(())
        })
        .build(context());
    let app = match app {
        Ok(app) => app,
        Err(error) => fail(1, &format!("cannot start the app: {error}")),
    };

    let panel = app.state::<panel::Panel>().inner().clone();
    let handle = app.handle().clone();
    let code = app.run_return(|app, event| {
        if let RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } = event
        {
            // Note windows are not in the taskbar, so they must not outlive the
            // control window.
            if label == CONTROL_LABEL {
                app.exit(0);
            } else {
                app.state::<measure::Probe>().destroyed(&label);
                app.state::<Scene>().forget_layer(&label);
                after_window_destroyed(app, &label);
            }
        }
    });
    // Nothing may stay on the screen or unsaved.
    panel.shutdown();
    handle.state::<checklist::Store>().flush();
    std::process::exit(args::exit_code(
        smoke,
        ui_loaded.load(Ordering::SeqCst),
        code,
    ));
}
