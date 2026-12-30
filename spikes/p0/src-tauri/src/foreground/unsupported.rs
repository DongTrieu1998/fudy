//! macOS needs NSWorkspace notifications through Objective-C: not tried in P0.

use std::time::Duration;

use super::Sink;

const REASON: &str = "not supported on this system yet";

pub fn watch(_sink: Sink) -> Result<(), String> {
    Err(REASON.to_string())
}

pub fn cpu_time() -> Result<Duration, String> {
    Err(REASON.to_string())
}
