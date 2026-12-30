//! Keeps the machine and its screen on while a measurement runs. Done on
//! Windows only; elsewhere the user has to see to it.

// Unsafe is allowed here and in two other modules: Win32 has no safe interface.
#[cfg(windows)]
#[allow(unsafe_code)]
mod win32 {
    use windows::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
        SetThreadExecutionState,
    };

    fn set(state: EXECUTION_STATE) -> bool {
        // SAFETY: takes flags only and has no pointer to keep valid.
        unsafe { SetThreadExecutionState(state) }.0 != 0
    }

    pub fn require() -> bool {
        set(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED)
    }

    pub fn release() {
        set(ES_CONTINUOUS);
    }
}

/// The request belongs to the thread that made it, so it is not `Send`, and
/// ends when this is dropped.
pub struct Awake(std::marker::PhantomData<*const ()>);

pub fn stay_awake() -> Awake {
    #[cfg(windows)]
    if !win32::require() {
        crate::log("power: cannot keep the machine awake");
    }
    Awake(std::marker::PhantomData)
}

impl Drop for Awake {
    fn drop(&mut self) {
        #[cfg(windows)]
        win32::release();
    }
}
