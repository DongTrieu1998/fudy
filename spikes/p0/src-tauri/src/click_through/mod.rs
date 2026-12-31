//! Lets clicks beside the papers reach the window underneath. The page sends the
//! outlines it drew, so they cannot drift apart from what is on screen.

use tauri::WebviewWindow;

use crate::shape::Polygon;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "linux")]
pub use linux::{has_compositor, screen_pixel, stacked_titles};

// Unsafe is allowed here and in two other modules: Win32 has no safe interface.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
#[cfg(windows)]
use windows as system;
#[cfg(windows)]
pub use windows::{click, press_win_d, screen_pixel, stack_places, window_state};

#[cfg(not(any(target_os = "linux", windows)))]
mod system {
    /// Not done here: the whole window keeps taking clicks, as before.
    pub fn apply(_: &tauri::WebviewWindow, _: Vec<crate::shape::Polygon>) -> Result<(), String> {
        Ok(())
    }

    pub fn show_let_through(window: &tauri::WebviewWindow, _: bool) -> Result<(), String> {
        window.show().map_err(|e| e.to_string())
    }

    pub fn raise(_: &tauri::WebviewWindow) -> Result<(), String> {
        Ok(())
    }
}

/// What Windows says of a window, for the click test.
#[cfg(windows)]
#[derive(Debug, serde::Serialize)]
pub struct WindowState {
    pub tool_window: bool,
    pub app_window: bool,
    pub visible: bool,
    pub iconic: bool,
    pub in_front: bool,
}

/// Puts a window of the app above the others that are not always on top,
/// without giving it the keyboard. Call on the main thread.
pub fn raise(window: &WebviewWindow) -> Result<(), String> {
    system::raise(window)
}

/// Shows a new window that lets every click through: it draws nothing yet, and
/// must not block the screen until its page has sent the outlines. `focus` says
/// whether it takes the keyboard.
pub fn show_let_through(window: &WebviewWindow, focus: bool) -> tauri::Result<()> {
    let target = window.clone();
    // Queued at once, so ahead of anything the page can send.
    window.run_on_main_thread(move || {
        if let Err(error) = system::show_let_through(&target, focus) {
            crate::log(&format!("window {}: {error}", target.label()));
        }
    })
}

/// Replaces the outlines of the calling window. `shapes` are in CSS pixels of the
/// page and `ratio` is how many physical pixels one of those is.
// Not async: GTK windows may only be touched on the main thread.
#[tauri::command]
pub fn set_note_shapes(
    window: WebviewWindow,
    shapes: Vec<Vec<(f64, f64)>>,
    ratio: f64,
) -> Result<(), String> {
    if !crate::scene::is_note_window(window.label()) {
        return Err(format!("window {} holds no notes", window.label()));
    }
    let papers = shapes.iter().map(|s| Polygon::new(s, ratio)).collect();
    system::apply(&window, papers)
}
