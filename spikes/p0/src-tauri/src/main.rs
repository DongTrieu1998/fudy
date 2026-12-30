// Without this, a release build on Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use args::Mode;

const SMOKE_TIMEOUT: Duration = Duration::from_secs(30);

struct Smoke {
    enabled: bool,
    ui_loaded: Arc<AtomicBool>,
}

/// Called by the UI once it has loaded and painted.
#[tauri::command]
fn ui_ready(app: tauri::AppHandle, smoke: tauri::State<'_, Smoke>) {
    smoke.ui_loaded.store(true, Ordering::SeqCst);
    if smoke.enabled {
        app.exit(0);
    }
}

fn main() {
    let mode = match args::parse(std::env::args().skip(1)) {
        Ok(mode) => mode,
        Err(unknown) => {
            eprintln!("unknown argument: {unknown}");
            std::process::exit(2);
        }
    };

    let ui_loaded = Arc::new(AtomicBool::new(false));
    if mode == Mode::Smoke {
        // A plain thread and a hard exit: it must fire even if the event loop is stuck.
        std::thread::spawn(|| {
            std::thread::sleep(SMOKE_TIMEOUT);
            // Not eprintln: it panics when stderr is closed, and the exit below would never run.
            let _ = writeln!(
                std::io::stderr(),
                "smoke: the UI did not load within {} s",
                SMOKE_TIMEOUT.as_secs()
            );
            std::process::exit(1);
        });
    }

    let app = tauri::Builder::default()
        .manage(Smoke {
            enabled: mode == Mode::Smoke,
            ui_loaded: Arc::clone(&ui_loaded),
        })
        .invoke_handler(tauri::generate_handler![ui_ready])
        .build(tauri::generate_context!());
    let app = match app {
        Ok(app) => app,
        Err(error) => {
            eprintln!("cannot start the app: {error}");
            std::process::exit(1);
        }
    };

    let code = app.run_return(|_, _| {});
    std::process::exit(args::exit_code(
        &mode,
        ui_loaded.load(Ordering::SeqCst),
        code,
    ));
}
