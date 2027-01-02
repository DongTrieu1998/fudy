//! Safe interface for see-through note layer windows that let clicks beside the papers
//! pass through to whatever sits underneath.

use std::ffi::c_void;

use crate::PlatformError;
use crate::shape::Polygon;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

/// Whether this platform can make layer windows let clicks through.
pub const SUPPORTED: bool = cfg!(windows);

/// An OS window handle passed in by the caller so this crate never depends on Tauri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowHandle(isize);

impl WindowHandle {
    pub fn new(raw: *mut c_void) -> Self {
        Self(raw as isize)
    }

    #[cfg(windows)]
    pub(crate) fn raw(self) -> isize {
        self.0
    }
}

/// Applies the tool-window style (out of Alt+Tab and the taskbar), makes the window
/// see-through to clicks, and shows it without taking the keyboard.
pub fn show_let_through(window: WindowHandle) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        windows::show_let_through(window)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err(PlatformError::Unsupported)
    }
}

/// Gives the keyboard to a layer window. Windows only allows it to the program that the user
/// has just used, so it fails when another program was chosen in the meantime.
///
/// Not through the window library, which takes a layer for hidden because it did not show it.
/// The webview gets the keyboard when its window does.
pub fn activate(window: WindowHandle) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        windows::activate(window)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err(PlatformError::Unsupported)
    }
}

/// Starts to track a window without showing it, for papers that arrive before the window is shown.
/// Does nothing if it is already registered.
pub fn register(window: WindowHandle) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        windows::register(window)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err(PlatformError::Unsupported)
    }
}

/// Replaces the paper outlines of a registered `window` and updates its click-through state.
/// Does nothing if `window` is not registered or was already forgotten.
pub fn set_papers(window: WindowHandle, papers: Vec<Polygon>) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        windows::set_papers(window, papers)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, papers);
        Err(PlatformError::Unsupported)
    }
}

/// Empties the stored paper outlines of a window only if it is still known, then refreshes.
pub fn clear(window: WindowHandle) {
    #[cfg(windows)]
    windows::clear(window);
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}

/// Drops the stored paper outlines of a destroyed window.
pub fn forget(window: WindowHandle) {
    #[cfg(windows)]
    windows::forget(window);
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}

/// Puts a normal layer above other ordinary windows without taking the keyboard.
pub fn raise(window: WindowHandle) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        windows::raise(window)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err(PlatformError::Unsupported)
    }
}
