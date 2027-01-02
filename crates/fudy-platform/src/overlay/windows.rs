//! Windows cannot give a window an input region without also cutting what it
//! draws (the shadows), `HTTRANSPARENT` only reaches windows of the same thread,
//! and WebView2 does not let clicks through by alpha. So the whole window is made
//! transparent to the mouse while the pointer is beside its papers.
//!
//! A low level mouse hook tells where the pointer goes. It runs before the event
//! is delivered, so a click right after crossing an edge finds the window already
//! switched; Raw Input arrives too late for that. It costs nothing while the mouse
//! rests. It has its own thread so that a busy app does not slow the mouse down.
//! Only switching a window needs the app's thread, so that thread is first asked,
//! with a time limit, whether it answers; while it does not, nothing is switched.
//!
//! Pointer jumps from remote control and automation (`SetCursorPos`) reach neither
//! the low level mouse hook nor `EVENT_OBJECT_LOCATIONCHANGE`, so a second thread
//! checks the cursor position every 50 ms while any window has papers (and once
//! more after papers are cleared) and switches layers as needed.

use std::sync::{Condvar, Mutex, OnceLock, PoisonError, mpsc};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetMessageW, GetWindowLongW,
    GetWindowThreadProcessId, HC_ACTION, HWND_TOP, LWA_ALPHA, MSG, MSLLHOOKSTRUCT,
    SMTO_ABORTIFHUNG, SMTO_BLOCK, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendMessageTimeoutW, SetForegroundWindow, SetLayeredWindowAttributes, SetWindowLongW,
    SetWindowPos, SetWindowsHookExW, ShowWindow, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_NULL, WM_RBUTTONDOWN, WM_XBUTTONDOWN, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT, WS_SYSMENU,
};

use super::WindowHandle;
use crate::PlatformError;
use crate::shape::{self, Polygon};

struct Registered {
    /// Grows with every change, so that the pointer check misses none.
    version: u64,
    /// The layer windows, by handle, and their papers.
    windows: Vec<(isize, Vec<Polygon>)>,
}

/// Never locked while a window is switched: that waits for the main thread, which
/// may be waiting for this lock.
static PAPERS: Mutex<Registered> = Mutex::new(Registered {
    version: 0,
    windows: Vec::new(),
});
/// Wakes the pointer-check thread when papers change.
static PAPERS_CHANGED: Condvar = Condvar::new();
static HOOK: OnceLock<Result<(), PlatformError>> = OnceLock::new();
/// Set while the app's thread does not answer: until then it is not asked again.
static BUSY_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

/// How long a mouse event may wait for the app's thread, and how long it is then
/// left alone, so that a stuck app does not delay every event.
const ANSWER_LIMIT_MS: u32 = 50;
const BUSY_PAUSE: Duration = Duration::from_millis(500);
/// Interval for noticing pointer jumps that bypass the low level mouse hook.
const POINTER_CHECK: Duration = Duration::from_millis(50);

/// Registers a layer window if it is not yet, and shows it without taking the keyboard.
///
/// Not shown by the window library: that writes its own extended style first,
/// without `WS_EX_TRANSPARENT`, and always takes the keyboard. It goes on taking
/// the window for hidden, so changing any other of its flags later (resizable,
/// always on top) would hide the window.
pub fn show_let_through(window: WindowHandle) -> Result<(), PlatformError> {
    // Do not show a full-work-area layer if the hooks could not start:
    // it would block every click on the desktop.
    register(window)?;
    // SAFETY: a window handle is an opaque value that Windows checks; a stale one
    // only makes `ShowWindow` return false.
    let _ = unsafe { ShowWindow(HWND(window.raw() as *mut _), SW_SHOWNOACTIVATE) };
    Ok(())
}

/// Makes a window the one in use.
pub fn activate(window: WindowHandle) -> Result<(), PlatformError> {
    // SAFETY: a window handle is an opaque value that Windows checks; a stale one
    // only makes `SetForegroundWindow` return false.
    if unsafe { SetForegroundWindow(HWND(window.raw() as *mut _)) }.as_bool() {
        Ok(())
    } else {
        Err(PlatformError::Os(
            "Windows did not give the window the keyboard".to_owned(),
        ))
    }
}

/// Starts to track a window that is still hidden, see-through everywhere until it has
/// papers. Does nothing for a window that is already registered.
pub fn register(window: WindowHandle) -> Result<(), PlatformError> {
    HOOK.get_or_init(start_hooks).clone()?;
    let handle = window.raw();
    let hwnd = HWND(handle as *mut _);
    {
        let mut state = PAPERS.lock().unwrap_or_else(PoisonError::into_inner);
        if state.windows.iter().any(|(other, _)| *other == handle) {
            return Ok(());
        }
        state.windows.push((handle, Vec::new()));
        state.version = state.version.wrapping_add(1);
        PAPERS_CHANGED.notify_one();
    }
    leave_switchers(hwnd);
    remove_system_menu(hwnd);
    // SAFETY: a window handle is an opaque value that Windows checks; a stale one
    // only makes these calls fail harmlessly.
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
    set_style(hwnd, style | WS_EX_TRANSPARENT.0 as i32);
    Ok(())
}

/// Keeps a layer window out of Alt+Tab and the taskbar. Set while the window is
/// hidden, which is when the shell takes notice; later switches of the style start
/// from what they read.
fn leave_switchers(window: HWND) {
    // SAFETY: a window handle is an opaque value that Windows checks; a stale one
    // only makes these calls fail harmlessly.
    unsafe {
        let style = GetWindowLongW(window, GWL_EXSTYLE);
        let tool = (style | WS_EX_TOOLWINDOW.0 as i32) & !(WS_EX_APPWINDOW.0 as i32);
        SetWindowLongW(window, GWL_EXSTYLE, tool);
    }
}

/// A layer with the keyboard would otherwise open the system menu of Windows on Alt+Space,
/// whose "Move" drags the whole layer, and every note with it, off the screen.
fn remove_system_menu(window: HWND) {
    // SAFETY: a window handle is an opaque value that Windows checks; a stale one
    // only makes these calls fail harmlessly.
    unsafe {
        let style = GetWindowLongW(window, GWL_STYLE);
        SetWindowLongW(window, GWL_STYLE, style & !(WS_SYSMENU.0 as i32));
    }
}

/// Puts a window above the others that are not always on top, without giving
/// it the keyboard.
pub fn raise(window: WindowHandle) -> Result<(), PlatformError> {
    let hwnd = HWND(window.raw() as *mut _);
    // SAFETY: a window handle is an opaque value that Windows checks; a stale one
    // only makes `SetWindowPos` fail with an OS error.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| PlatformError::Os(e.to_string()))
}

/// Replaces the papers of an already-registered window. Unknown handles are ignored.
pub fn set_papers(window: WindowHandle, papers: Vec<Polygon>) -> Result<(), PlatformError> {
    let handle = window.raw();
    let found = {
        let mut state = PAPERS.lock().unwrap_or_else(PoisonError::into_inner);
        match state.windows.iter_mut().find(|(other, _)| *other == handle) {
            Some(entry) => {
                entry.1 = papers;
                state.version = state.version.wrapping_add(1);
                PAPERS_CHANGED.notify_one();
                true
            }
            None => false,
        }
    };
    if !found {
        return Ok(());
    }
    // The mouse may be resting, and a note can appear or move underneath it.
    let mut pointer = POINT::default();
    // SAFETY: `pointer` is a valid place to write to.
    if !is_button_down() && unsafe { GetCursorPos(&mut pointer) }.is_ok() {
        // On the windows' own thread, so there is nothing to wait for.
        refresh(pointer, true);
    }
    Ok(())
}

/// Empties the papers of `window` only if it is still tracked, then refreshes.
/// Never re-inserts a handle that was already forgotten.
pub fn clear(window: WindowHandle) {
    let handle = window.raw();
    let found = {
        let mut state = PAPERS.lock().unwrap_or_else(PoisonError::into_inner);
        match state.windows.iter_mut().find(|(other, _)| *other == handle) {
            Some(entry) => {
                entry.1.clear();
                state.version = state.version.wrapping_add(1);
                PAPERS_CHANGED.notify_one();
                true
            }
            None => false,
        }
    };
    if !found {
        return;
    }
    let mut pointer = POINT::default();
    // SAFETY: `pointer` is a valid place to write to.
    if !is_button_down() && unsafe { GetCursorPos(&mut pointer) }.is_ok() {
        refresh(pointer, true);
    }
}

pub fn forget(window: WindowHandle) {
    let handle = window.raw();
    let mut state = PAPERS.lock().unwrap_or_else(PoisonError::into_inner);
    state.windows.retain(|(other, _)| *other != handle);
}

fn start_hooks() -> Result<(), PlatformError> {
    start_mouse_hook()?;
    start_pointer_watcher();
    Ok(())
}

fn start_mouse_hook() -> Result<(), PlatformError> {
    let (report, started) = mpsc::channel();
    std::thread::spawn(move || {
        // SAFETY: the hook procedure lives as long as the module it is in, and
        // this thread pumps the messages that Windows calls it through.
        let hook = unsafe {
            GetModuleHandleW(None).and_then(|module| {
                SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(module.into()), 0)
            })
        };
        let failed = hook.is_err();
        let _ = report.send(hook.map(drop).map_err(|e| PlatformError::Os(e.to_string())));
        if failed {
            return;
        }
        let mut message = MSG::default();
        // SAFETY: `message` is a valid place to write to.
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {}
    });
    started
        .recv()
        .map_err(|e| PlatformError::Os(e.to_string()))?
}

/// Checks the cursor position every 50 ms while any layer has papers, and keeps
/// checking after papers are cleared until a look runs with no button down and
/// every window fits. Sleeps on `PAPERS_CHANGED` otherwise.
fn start_pointer_watcher() {
    std::thread::spawn(|| {
        let mut seen = 0u64;
        let mut settled = true;
        loop {
            let version = {
                let mut state = PAPERS.lock().unwrap_or_else(PoisonError::into_inner);
                while settled
                    && state.version == seen
                    && state.windows.iter().all(|(_, papers)| papers.is_empty())
                {
                    state = PAPERS_CHANGED
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                state.version
            };
            std::thread::sleep(POINTER_CHECK);
            if is_button_down() {
                settled = false;
                continue;
            }
            let mut at = POINT::default();
            // SAFETY: `at` is a valid place to write to.
            if unsafe { GetCursorPos(&mut at) }.is_err() {
                settled = false;
                continue;
            }
            settled = refresh(at, false);
            if settled {
                seen = version;
            }
        }
    });
}

unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // While a button is down nothing changes, so a drag keeps its window. The
    // key state is not yet updated here: a press is still handled as a move, a
    // release is left to the next move.
    if code == HC_ACTION as i32 && !is_button_down() {
        // SAFETY: for `WH_MOUSE_LL`, `lparam` points to an `MSLLHOOKSTRUCT`.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        // A press asks again even during a pause. That is the retry for a
        // mouse that has rested since the app was busy, without any polling.
        let is_press = matches!(
            wparam.0 as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        );
        refresh(event.pt, is_press);
    }
    // SAFETY: passes on the arguments it was called with.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn is_button_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
        .iter()
        // SAFETY: takes any key code and touches no memory of ours.
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// Switches every window whose state does not fit the pointer. Returns whether
/// every window now fits the pointer (`false` if the app's thread did not answer).
///
/// The style is read back each time, because the window library may rewrite it,
/// and because a switch that was given up is then simply found again. `urgent`
/// asks the app's thread even during a pause.
///
/// Intentionally unlocked across threads: switching a window waits for the main
/// thread, which may itself be in `set_papers`, so a lock here can deadlock. If
/// two threads cross, the check for the newer position arrives last and puts the
/// style right.
fn refresh(pointer: POINT, urgent: bool) -> bool {
    // SAFETY: reads only this process's identifier.
    let my_pid = unsafe { GetCurrentProcessId() };
    let changes: Vec<(HWND, i32)> = {
        let Ok(state) = PAPERS.lock() else {
            return false;
        };
        state
            .windows
            .iter()
            .filter_map(|(handle, papers)| {
                let window = HWND(*handle as *mut _);
                let mut pid = 0u32;
                // SAFETY: a window handle is an opaque value that Windows checks;
                // `pid` is a valid out-pointer.
                let thread_id = unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
                if thread_id == 0 || pid != my_pid {
                    return None;
                }
                let mut origin = POINT::default();
                // SAFETY: a window handle is an opaque value that Windows checks;
                // a stale handle only makes these calls fail, and `origin` is valid.
                let (found, style) = unsafe {
                    (
                        ClientToScreen(window, &mut origin).as_bool(),
                        GetWindowLongW(window, GWL_EXSTYLE),
                    )
                };
                if !found {
                    return None;
                }
                let transparent = WS_EX_TRANSPARENT.0 as i32;
                let on_paper =
                    shape::is_on_paper(papers, (pointer.x, pointer.y), (origin.x, origin.y));
                let wanted = WS_EX_LAYERED.0 as i32
                    | if on_paper {
                        style & !transparent
                    } else {
                        style | transparent
                    };
                (wanted != style).then_some((window, wanted))
            })
            .collect()
    };
    // All layer windows belong to one thread, so asking one of them is enough.
    let Some((first, _)) = changes.first() else {
        return true;
    };
    if !answers(*first, urgent) {
        return false;
    }
    for (window, style) in changes {
        set_style(window, style);
    }
    true
}

/// Whether the thread of `window` handles messages right now. Changing a style
/// from another thread waits for that thread without any limit: the mouse of the
/// whole system would stall with it, and Windows may then drop the hook.
fn answers(window: HWND, urgent: bool) -> bool {
    // SAFETY: a window handle is an opaque value that Windows checks;
    // `GetCurrentThreadId` reads only this thread's identifier.
    if unsafe { GetWindowThreadProcessId(window, None) == GetCurrentThreadId() } {
        return true;
    }
    if !urgent {
        let busy_until = BUSY_UNTIL.lock().unwrap_or_else(PoisonError::into_inner);
        if busy_until.is_some_and(|until| Instant::now() < until) {
            return false;
        }
    }
    // SAFETY: `WM_NULL` carries no data and does nothing; Windows checks `window`
    // and fails cleanly on a stale handle.
    let answer = unsafe {
        SendMessageTimeoutW(
            window,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_BLOCK | SMTO_ABORTIFHUNG,
            ANSWER_LIMIT_MS,
            None,
        )
    };
    let answered = answer.0 != 0;
    let mut busy_until = BUSY_UNTIL.lock().unwrap_or_else(PoisonError::into_inner);
    *busy_until = (!answered).then(|| Instant::now() + BUSY_PAUSE);
    answered
}

/// Writes the extended style, which must hold `WS_EX_LAYERED`: hit testing only
/// passes to other programs for a layered window. It stays on for good, and only
/// `WS_EX_TRANSPARENT` is switched, so that the window is not recomposed each time.
///
/// A window that has just become layered is not drawn until its attributes are
/// set, and the window library never sets them: its transparency is a DWM blur
/// region. Full opacity leaves the per pixel transparency to that.
fn set_style(window: HWND, style: i32) {
    let layered = WS_EX_LAYERED.0 as i32;
    // SAFETY: a window handle is an opaque value that Windows checks; a stale one
    // only makes these calls fail harmlessly.
    unsafe {
        let was_layered = GetWindowLongW(window, GWL_EXSTYLE) & layered != 0;
        SetWindowLongW(window, GWL_EXSTYLE, style | layered);
        if !was_layered {
            // A failure would leave the note unseen, which the layer test checks.
            let _ = SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA);
        }
    }
}
