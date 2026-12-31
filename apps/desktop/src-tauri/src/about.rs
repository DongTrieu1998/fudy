use std::sync::{Mutex, PoisonError};
use std::thread;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::text::text;

pub const TITLE_TEXT: &str = "about.title";

const LABEL: &str = "about";

/// Opens the About window, or brings the open one to the front.
pub fn show(app: &AppHandle) {
    let app = app.clone();
    // Creating a window inside an event handler deadlocks on Windows.
    thread::spawn(move || {
        if let Err(error) = open(&app) {
            eprintln!("cannot open the About window: {error}");
        }
    });
}

fn open(app: &AppHandle) -> tauri::Result<()> {
    // Two quick clicks must not both find that there is no window yet.
    static OPENING: Mutex<()> = Mutex::new(());
    let _guard = OPENING.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(window) = app.get_webview_window(LABEL) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title(text(TITLE_TEXT)?)
        .inner_size(360.0, 240.0)
        .resizable(false)
        .maximizable(false)
        .center()
        // Turns off F5, Ctrl+R, Ctrl+P, Ctrl+F and the like (Windows only). Development keeps
        // them to reload.
        .browser_accelerator_keys(cfg!(debug_assertions))
        .build()?;
    Ok(())
}
