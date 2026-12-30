//! X11: the window manager keeps `_NET_ACTIVE_WINDOW` on the root window, and
//! the server tells when it changes. Wayland apps are not seen.

use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt, EventMask,
};
use x11rb::rust_connection::RustConnection;

use super::{Front, Sink};

struct Desktop {
    connection: RustConnection,
    root: u32,
    active_window: Atom,
    window_pid: Atom,
}

impl Desktop {
    fn open() -> Result<Self, String> {
        let (connection, screen) = x11rb::connect(None).map_err(|e| e.to_string())?;
        let root = connection
            .setup()
            .roots
            .get(screen)
            .ok_or("the X screen is missing")?
            .root;
        let atom = |name: &str| -> Result<Atom, String> {
            let cookie = connection.intern_atom(false, name.as_bytes());
            let reply = cookie.map_err(|e| e.to_string())?.reply();
            Ok(reply.map_err(|e| e.to_string())?.atom)
        };
        let active_window = atom("_NET_ACTIVE_WINDOW")?;
        let window_pid = atom("_NET_WM_PID")?;
        let supported = atom("_NET_SUPPORTED")?;
        let desktop = Self {
            connection,
            root,
            active_window,
            window_pid,
        };
        if !desktop
            .values(root, supported, AtomEnum::ATOM)
            .contains(&active_window)
        {
            return Err("the window manager does not report the active window".to_string());
        }
        desktop
            .connection
            .change_window_attributes(
                root,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )
            .map_err(|e| e.to_string())?
            .check()
            .map_err(|e| e.to_string())?;
        Ok(desktop)
    }

    /// Empty also when the window is gone by now.
    fn values(&self, window: u32, property: Atom, kind: AtomEnum) -> Vec<u32> {
        self.connection
            .get_property(false, window, property, kind, 0, 1024)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .and_then(|reply| reply.value32().map(Iterator::collect))
            .unwrap_or_default()
    }

    fn front(&self) -> Front {
        let active = self.values(self.root, self.active_window, AtomEnum::WINDOW);
        let Some(&window) = active.first().filter(|window| **window != 0) else {
            return Front::Nothing;
        };
        // Set by the app itself: missing for some, and wrong for a remote or
        // sandboxed one.
        match self
            .values(window, self.window_pid, AtomEnum::CARDINAL)
            .first()
        {
            Some(&pid) if pid == std::process::id() => Front::Own,
            Some(&pid) => program_of(pid).map_or(Front::Unknown, Front::App),
            None => Front::Unknown,
        }
    }
}

fn program_of(pid: u32) -> Option<String> {
    match std::fs::read_link(format!("/proc/{pid}/exe")) {
        Ok(path) => {
            let path = path.to_string_lossy();
            // The kernel appends this once the file was replaced by an update.
            super::file_name(path.trim_end_matches(" (deleted)"))
        }
        // Another user's process hides its file, but not its name, which the
        // kernel cuts at 15 bytes.
        Err(_) => std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .ok()
            .and_then(|name| super::file_name(name.trim_end())),
    }
}

pub fn watch(sink: Sink) -> Result<(), String> {
    let desktop = Desktop::open()?;
    std::thread::spawn(move || {
        // Read after subscribing, so that no change falls in between.
        sink(desktop.front());
        loop {
            match desktop.connection.wait_for_event() {
                // The property is read, not the event: it is always the latest.
                Ok(Event::PropertyNotify(event)) if event.atom == desktop.active_window => {
                    sink(desktop.front());
                }
                Ok(_) => {}
                Err(error) => {
                    crate::log(&format!("foreground app: lost the X server: {error}"));
                    sink(Front::Unknown);
                    return;
                }
            }
        }
    });
    Ok(())
}

/// CPU time of all threads of this process so far.
pub fn cpu_time() -> Result<Duration, String> {
    let failed = |e: std::io::Error| format!("cannot read the CPU time: {}", e.kind());
    let mut total = 0;
    for task in std::fs::read_dir("/proc/self/task").map_err(failed)? {
        let path = task.map_err(failed)?.path().join("schedstat");
        // The first number is the time on a CPU, in nanoseconds.
        total += std::fs::read_to_string(path)
            .map_err(failed)?
            .split_whitespace()
            .next()
            .and_then(|nanos| nanos.parse::<u64>().ok())
            .ok_or("the CPU time of a thread is not a number")?;
    }
    Ok(Duration::from_nanos(total))
}
