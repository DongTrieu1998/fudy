//! Which app is on top (E-04), told by events of the system, never by polling.
//! Only the file name of the program is read: no window title, no path kept.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
use x11 as backend;

// Unsafe is allowed here and in two other modules: the Win32 calls have no safe form.
#[cfg(windows)]
#[allow(unsafe_code)]
mod win32;
#[cfg(windows)]
use win32 as backend;

#[cfg(not(any(windows, target_os = "linux")))]
mod unsupported;
#[cfg(not(any(windows, target_os = "linux")))]
use unsupported as backend;

pub use backend::cpu_time;

/// What is on top.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "name", rename_all = "camelCase")]
pub enum Front {
    /// The file name of the program.
    App(String),
    /// A window whose program cannot be told.
    Unknown,
    /// The desktop, or no window at all.
    Nothing,
    /// A window of this process.
    Own,
}

/// Window managers may report "no window" on the way from one window to the
/// next. This soon before this app gets the focus, it was only that.
const PASSING_FOR: Duration = Duration::from_millis(500);

pub type Sink = Box<dyn Fn(Front) + Send>;

/// Reports what is on top now, and again on every change, from a thread of its
/// own that lives as long as the process.
pub fn watch(sink: Sink) -> Result<(), String> {
    backend::watch(sink)
}

/// Keeps the file name only, so that no path travels further than this.
fn file_name(path: &str) -> Option<String> {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

/// What the control window shows.
#[derive(Default)]
pub struct Shown(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// The last thing on top that was not this app.
    last: Option<Front>,
    /// What `last` was before the latest "no window", and when that came.
    before_nothing: Option<(Option<Front>, Instant)>,
    page: Option<Channel<Front>>,
    failed: bool,
}

impl Inner {
    /// Takes a report, and returns what the control window has to show now.
    fn take(&mut self, front: Front, now: Instant) -> Option<Front> {
        let before = self.before_nothing.take();
        match front {
            // Looking at Fudy must not hide which app the user came from.
            Front::Own => {
                let (app, at) = before?;
                if now.duration_since(at) > PASSING_FOR {
                    return None;
                }
                self.last = app;
            }
            Front::Nothing => {
                // A second "no window" in a row keeps the app before the first.
                let app = match before {
                    Some((app, _)) => app,
                    None => self.last.take(),
                };
                self.before_nothing = Some((app, now));
                self.last = Some(Front::Nothing);
            }
            other => self.last = Some(other),
        }
        self.last.clone()
    }
}

/// Starts the listener for the control window.
pub fn install(app: &tauri::AppHandle) {
    use tauri::Manager;
    let handle = app.clone();
    let watched = watch(Box::new(move |front| {
        if let Ok(mut shown) = handle.state::<Shown>().0.lock()
            && let Some(front) = shown.take(front, Instant::now())
            && let Some(page) = &shown.page
            && page.send(front).is_err()
        {
            shown.page = None;
        }
    }));
    if let Err(message) = watched {
        crate::log(&format!("foreground app: {message}"));
        if let Ok(mut shown) = app.state::<Shown>().0.lock() {
            shown.failed = true;
        }
    }
}

/// Sends the control window the app on top, now and on every change. Fails
/// where the system cannot tell.
#[tauri::command]
pub fn watch_foreground(on_change: Channel<Front>, shown: State<'_, Shown>) -> Result<(), String> {
    let mut shown = shown.0.lock().map_err(|e| e.to_string())?;
    if shown.failed {
        return Err("unsupported".to_string());
    }
    if let Some(last) = shown.last.clone() {
        on_change.send(last).map_err(|e| e.to_string())?;
    }
    shown.page = Some(on_change);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_at_fudy_keeps_the_app_the_user_came_from() {
        let app = Front::App("notepad.exe".to_string());
        let start = Instant::now();
        let later = |ms| start + Duration::from_millis(ms);
        let mut shown = Inner::default();
        assert_eq!(shown.take(app.clone(), start), Some(app.clone()));
        assert_eq!(shown.take(Front::Own, later(1)), None);
        assert_eq!(shown.last, Some(app.clone()));
        // Passed through "no window" on the way to Fudy.
        assert_eq!(shown.take(Front::Nothing, later(2)), Some(Front::Nothing));
        assert_eq!(shown.take(Front::Own, later(3)), Some(app.clone()));
        // Everything was minimised long before the user came back to Fudy.
        shown.take(Front::Nothing, later(10));
        assert_eq!(shown.take(Front::Own, later(2000)), None);
        assert_eq!(shown.last, Some(Front::Nothing));
    }

    #[test]
    fn only_the_file_name_is_kept() {
        for path in [r"C:\Users\someone\notepad.exe", "/home/someone/notepad.exe"] {
            assert_eq!(file_name(path).as_deref(), Some("notepad.exe"));
        }
        assert_eq!(file_name(""), None);
        assert_eq!(file_name("/usr/bin/"), None);
    }
}
