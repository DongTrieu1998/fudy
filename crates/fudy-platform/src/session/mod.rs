//! Hearing that Windows, or an installer, asks the app to end.

use crate::PlatformError;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

/// Calls `close` when the app is asked to end. The caller has to end the process itself: Windows
/// may do so as soon as `close` returns, but an installer only waits.
///
/// Call it once, on the thread that runs the event loop. `close` may run while that thread is in
/// the middle of something else, so it must not rely on the event loop.
pub fn on_end(close: impl Fn() + 'static) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        windows::on_end(close)
    }
    #[cfg(not(windows))]
    {
        // On macOS tao reports the end as `RunEvent::Exit`. On Linux nothing tells of it yet.
        let _ = close;
        Ok(())
    }
}
