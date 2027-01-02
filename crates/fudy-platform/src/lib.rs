//! OS-specific helpers for note layers and for the end of the session. All `unsafe` in the
//! workspace lives in the Windows modules of this crate; nothing here depends on Tauri.

pub mod overlay;
pub mod session;
pub mod shape;

#[cfg(windows)]
#[allow(unsafe_code)]
pub mod webview;

#[cfg(all(windows, feature = "testing"))]
#[allow(unsafe_code)]
pub mod testing;

#[derive(Debug, Clone, thiserror::Error)]
pub enum PlatformError {
    #[error("this platform does not support note layers")]
    Unsupported,
    #[error("{0}")]
    Os(String),
}
