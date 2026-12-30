//! Windows: an out-of-context WinEvent hook, delivered through the message loop
//! of the thread that set it.
//!
//! An event can name a window that is not the foreground one yet, or no more,
//! and minimising does not always end in a foreground event. So every event also
//! arms a one-shot timer that looks once at what ended up on top. No polling.

use std::cell::RefCell;
use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, FindWindowExW, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, KillTimer, MSG, SetTimer,
    WINEVENT_OUTOFCONTEXT, WM_TIMER,
};
use windows::core::{PWSTR, w};

use super::{Front, Sink};

/// How long after an event the second look comes.
const SETTLE_MS: u32 = 100;
/// Windows of the shell that are on top only on the way to another app: the
/// task switcher and the taskbar. The app before them stays the one on top.
const PASSING: [&str; 6] = [
    "ForegroundStaging",
    "MultitaskingViewFrame",
    "TaskSwitcherWnd",
    "XamlExplorerHostIslandWindow",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];
const DESKTOP: [&str; 2] = ["Progman", "WorkerW"];
/// The frame a Store app lives in, owned by ApplicationFrameHost.
const FRAME: &str = "ApplicationFrameWindow";
/// A Store app that starts cold joins its frame only seconds later, and no event
/// tells: so a frame without its app is looked at a few more times.
const FRAME_LOOKS: u32 = 10;
const FRAME_LOOK_MS: u32 = 200;

struct State {
    sink: Sink,
    last: Option<Front>,
    timer: usize,
    /// The window of the latest report.
    window: HWND,
    /// Extra looks at a frame without its app since the latest event.
    looks: u32,
}

thread_local! {
    // The hook takes no user data, and calls back on the thread that set it.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn process_of(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: `pid` outlives the call; a stale handle only makes it fail.
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

fn class_of(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: the length of the buffer travels with the slice.
    let length = unsafe { GetClassNameW(window, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap_or(0)])
}

/// `None` for a process that may not be asked, such as a protected one.
fn program_of(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed below, on every path.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: `length` holds the size of `buffer`, and both outlive the call.
    let named = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    // SAFETY: opened above, closed once. A failure leaves nothing to do.
    let _ = unsafe { CloseHandle(process) };
    named.ok()?;
    super::file_name(&String::from_utf16_lossy(buffer.get(..length as usize)?))
}

/// The window of the Store app inside a frame.
fn app_in_frame(frame: HWND) -> Option<HWND> {
    // SAFETY: the class name is a static, null-terminated string.
    let core = unsafe { FindWindowExW(Some(frame), None, w!("Windows.UI.Core.CoreWindow"), None) };
    core.ok()
}

fn is_minimised(window: HWND) -> bool {
    // SAFETY: takes any handle value, stale ones included.
    unsafe { IsIconic(window) }.as_bool()
}

/// A window that was closed, hidden or minimised.
fn is_gone(window: HWND) -> bool {
    // SAFETY: both take any handle value, stale ones included.
    let shown = unsafe { IsWindow(Some(window)).as_bool() && IsWindowVisible(window).as_bool() };
    !shown || is_minimised(window)
}

/// `None` for a window that is only passed through.
fn front_of(window: HWND) -> Option<Front> {
    if window.is_invalid() {
        return Some(Front::Nothing);
    }
    let class = class_of(window);
    if PASSING.contains(&class.as_str()) {
        return None;
    }
    if DESKTOP.contains(&class.as_str()) || is_minimised(window) {
        return Some(Front::Nothing);
    }
    let mut pid = process_of(window);
    if pid == std::process::id() {
        return Some(Front::Own);
    }
    // The process of a Store app owns the child window of its frame.
    if class == FRAME {
        match app_in_frame(window) {
            Some(core) => pid = process_of(core),
            // Still starting, or suspended: the frame host is not the app.
            None => return Some(Front::Unknown),
        }
    }
    Some(program_of(pid).map_or(Front::Unknown, Front::App))
}

fn report(window: HWND, only_changes: bool) {
    let Some(front) = front_of(window) else {
        return;
    };
    STATE.with_borrow_mut(|state| {
        let Some(state) = state else { return };
        // Another window of the same app is worth no report, but must be known.
        state.window = window;
        if !(only_changes && state.last.as_ref() == Some(&front)) {
            state.last = Some(front.clone());
            (state.sink)(front);
        }
    });
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND {
        // The window of the event, not the current one, which may lag behind.
        report(window, false);
    }
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            state.looks = 0;
            // SAFETY: a thread timer; passing its own id replaces it.
            state.timer = unsafe { SetTimer(None, state.timer, SETTLE_MS, None) };
        }
    });
}

/// The second look, once the desktop has settled.
fn settle() {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            // SAFETY: the timer of this thread, set in `on_event`. Gone is fine.
            let _ = unsafe { KillTimer(None, state.timer) };
            state.timer = 0;
        }
    });
    // SAFETY: no arguments; a null handle is handled.
    let window = unsafe { GetForegroundWindow() };
    report(window, true);
    if window.is_invalid() {
        return;
    }
    let class = class_of(window);
    // On the taskbar, say, after the app before it was minimised or closed.
    if PASSING.contains(&class.as_str()) {
        let last = STATE.with_borrow(|state| state.as_ref().map(|state| state.window));
        if last.is_some_and(|last| !last.is_invalid() && is_gone(last)) {
            report(HWND::default(), true);
        }
    } else if class == FRAME && !is_minimised(window) && app_in_frame(window).is_none() {
        STATE.with_borrow_mut(|state| {
            if let Some(state) = state
                && state.looks < FRAME_LOOKS
            {
                state.looks += 1;
                // SAFETY: a thread timer; the one that fired was killed above.
                state.timer = unsafe { SetTimer(None, state.timer, FRAME_LOOK_MS, None) };
            }
        });
    }
}

fn hook(first: u32, last: u32) -> Result<(), String> {
    // SAFETY: out of context, so no module is injected, and `on_event` is a
    // plain function that stays valid. The hook dies with its thread.
    let hook = unsafe {
        SetWinEventHook(
            first,
            last,
            None,
            Some(on_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if hook.is_invalid() {
        Err("SetWinEventHook failed".to_string())
    } else {
        Ok(())
    }
}

pub fn watch(sink: Sink) -> Result<(), String> {
    let (ready, hooked) = mpsc::channel();
    std::thread::spawn(move || {
        STATE.set(Some(State {
            sink,
            last: None,
            timer: 0,
            window: HWND::default(),
            looks: 0,
        }));
        let set = hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND)
            .and_then(|()| hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND));
        let failed = set.is_err();
        if ready.send(set).is_err() || failed {
            return;
        }
        // SAFETY: no arguments; a null handle is handled.
        report(unsafe { GetForegroundWindow() }, false);
        let mut message = MSG::default();
        // SAFETY: `message` outlives the calls. 0 is WM_QUIT and -1 an error.
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            if message.message == WM_TIMER {
                settle();
            } else {
                // SAFETY: the message just received.
                unsafe { DispatchMessageW(&message) };
            }
        }
    });
    hooked.recv().map_err(|e| e.to_string())?
}

/// CPU time of all threads of this process so far, in steps of about 15.6 ms.
pub fn cpu_time() -> Result<Duration, String> {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: the pseudo handle needs no closing, and the four outlive the call.
    unsafe { GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user) }
        .map_err(|e| format!("cannot read the CPU time: {}", e.code()))?;
    let ticks =
        |time: &FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    // In units of 100 ns.
    Ok(Duration::from_nanos((ticks(kernel) + ticks(user)) * 100))
}
