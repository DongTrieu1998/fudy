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

use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use tauri::{WebviewWindow, WindowEvent};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CLR_INVALID, ClientToScreen, GetDC, GetPixel, ReleaseDC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput,
    VIRTUAL_KEY, VK_D, VK_LBUTTON, VK_LWIN, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, FindWindowW, GW_HWNDNEXT, GWL_EXSTYLE, GetCursorPos, GetForegroundWindow,
    GetMessageW, GetSystemMetrics, GetTopWindow, GetWindow, GetWindowLongW, HC_ACTION, HWND_TOP,
    IsIconic, IsWindowVisible, LWA_ALPHA, MSG, MSLLHOOKSTRUCT, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW,
    SetLayeredWindowAttributes, SetWindowLongW, SetWindowPos, SetWindowsHookExW, ShowWindow,
    WH_MOUSE_LL, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_NULL, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};
use windows::core::PCWSTR;

use super::WindowState;
use crate::shape::{self, Polygon};

/// The note windows, by handle, and their papers. Never locked while a window is
/// switched: that waits for the main thread, which may be waiting for this lock.
static PAPERS: Mutex<Vec<(isize, Vec<Polygon>)>> = Mutex::new(Vec::new());
static HOOK: OnceLock<Result<(), String>> = OnceLock::new();
/// Set while the app's thread does not answer: until then it is not asked again.
static BUSY_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

/// How long a mouse event may wait for the app's thread, and how long it is then
/// left alone, so that a stuck app does not delay every event.
const ANSWER_LIMIT_MS: u32 = 50;
const BUSY_PAUSE: Duration = Duration::from_millis(500);

/// A window without outlines is see-through everywhere.
///
/// Not shown by the window library: that writes its own extended style first,
/// without `WS_EX_TRANSPARENT`, and always takes the keyboard. It goes on taking
/// the window for hidden, so changing any other of its flags later (resizable,
/// always on top) would hide the window.
pub fn show_let_through(window: &WebviewWindow, focus: bool) -> Result<(), String> {
    let handle = window.hwnd().map_err(|e| e.to_string())?.0;
    leave_switchers(HWND(handle as *mut _));
    let applied = apply(window, Vec::new());
    let how = if focus { SW_SHOW } else { SW_SHOWNOACTIVATE };
    // Shown even if that failed: a note that blocks clicks beats none at all.
    // SAFETY: the handle is that of a window which is alive. The answer only
    // says whether the window was visible before.
    let _ = unsafe { ShowWindow(HWND(handle as *mut _), how) };
    applied
}

/// Keeps a note window out of Alt+Tab. `skip_taskbar` of the window library
/// only removes the taskbar button. Set while the window is hidden, which is when
/// the shell takes notice; later switches of the style start from what they read.
fn leave_switchers(window: HWND) {
    // SAFETY: the handle is that of a window which is alive.
    unsafe {
        let style = GetWindowLongW(window, GWL_EXSTYLE);
        let tool = (style | WS_EX_TOOLWINDOW.0 as i32) & !(WS_EX_APPWINDOW.0 as i32);
        SetWindowLongW(window, GWL_EXSTYLE, tool);
    }
}

/// Puts a window above the others that are not always on top, without giving
/// it the keyboard.
pub fn raise(window: &WebviewWindow) -> Result<(), String> {
    let handle = window.hwnd().map_err(|e| e.to_string())?.0;
    // SAFETY: the handle is that of a window which is alive; only its place in
    // the stack changes.
    unsafe {
        SetWindowPos(
            HWND(handle as *mut _),
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| e.to_string())
}

/// For the click test: what Windows says of a window.
pub fn window_state(window: &WebviewWindow) -> Result<WindowState, String> {
    let handle = HWND(window.hwnd().map_err(|e| e.to_string())?.0 as *mut _);
    // SAFETY: reads only; a stale handle gives zeros.
    let (style, visible, iconic, in_front) = unsafe {
        (
            GetWindowLongW(handle, GWL_EXSTYLE) as u32,
            IsWindowVisible(handle).as_bool(),
            IsIconic(handle).as_bool(),
            GetForegroundWindow() == handle,
        )
    };
    Ok(WindowState {
        tool_window: style & WS_EX_TOOLWINDOW.0 != 0,
        app_window: style & WS_EX_APPWINDOW.0 != 0,
        visible,
        iconic,
        in_front,
    })
}

/// For the click test: the places of windows in the stack, 0 the topmost. The
/// window titled `other` belongs to another process.
pub fn stack_places(windows: &[&WebviewWindow], other: &str) -> Result<Vec<usize>, String> {
    let mut handles = Vec::new();
    for window in windows {
        handles.push(window.hwnd().map_err(|e| e.to_string())?.0 as isize);
    }
    let title: Vec<u16> = other.encode_utf16().chain([0]).collect();
    // SAFETY: `title` ends with a zero and outlives the call.
    let found = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) };
    handles.push(found.map_err(|e| format!("no window {other}: {e}"))?.0 as isize);
    let mut stack = Vec::new();
    // SAFETY: only walks the list of top level windows.
    let mut next = unsafe { GetTopWindow(None) }.ok();
    // The limit guards against a stack that changes under the walk.
    while let Some(window) = next.filter(|_| stack.len() < 10_000) {
        stack.push(window.0 as isize);
        // SAFETY: a stale handle only ends the walk.
        next = unsafe { GetWindow(window, GW_HWNDNEXT) }.ok();
    }
    handles
        .iter()
        .map(|handle| stack.iter().position(|w| w == handle))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "a window is not in the stack".to_string())
}

/// For the click test: presses and releases Win+D as one batch of input.
pub fn press_win_d() -> Result<(), String> {
    let key = |key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let down = KEYBD_EVENT_FLAGS(0);
    let batch = [
        key(VK_LWIN, down),
        key(VK_D, down),
        key(VK_D, KEYEVENTF_KEYUP),
        key(VK_LWIN, KEYEVENTF_KEYUP),
    ];
    // SAFETY: the slice and the size of its items are passed together.
    let sent = unsafe { SendInput(&batch, size_of::<INPUT>() as i32) };
    if sent as usize == batch.len() {
        return Ok(());
    }
    // Part of it may have gone through: never leave a key down.
    // SAFETY: as above.
    unsafe { SendInput(&batch[2..], size_of::<INPUT>() as i32) };
    Err("SendInput was blocked".to_string())
}

pub fn apply(window: &WebviewWindow, papers: Vec<Polygon>) -> Result<(), String> {
    HOOK.get_or_init(start_hook).clone()?;
    let handle = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    // Nothing drawn yet: see-through now, even with a button down.
    let through = if papers.is_empty() {
        WS_EX_TRANSPARENT.0 as i32
    } else {
        0
    };
    let is_new = {
        let mut all = PAPERS.lock().map_err(|e| e.to_string())?;
        match all.iter_mut().find(|(other, _)| *other == handle) {
            Some(entry) => {
                entry.1 = papers;
                false
            }
            None => {
                all.push((handle, papers));
                true
            }
        }
    };
    if is_new {
        let target = HWND(handle as *mut _);
        // SAFETY: the handle is that of the calling window, which is alive.
        set_style(
            target,
            unsafe { GetWindowLongW(target, GWL_EXSTYLE) } | through,
        );
        window.on_window_event(move |event| {
            if let WindowEvent::Destroyed = event
                && let Ok(mut all) = PAPERS.lock()
            {
                all.retain(|(other, _)| *other != handle);
            }
        });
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

fn start_hook() -> Result<(), String> {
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
        let _ = report.send(hook.map(drop).map_err(|e| e.to_string()));
        if failed {
            return;
        }
        let mut message = MSG::default();
        // SAFETY: `message` is a valid place to write to.
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {}
    });
    started.recv().map_err(|e| e.to_string())?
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

/// Switches every window whose state does not fit the pointer. The style is read
/// back each time, because the window library may rewrite it, and because a
/// switch that was given up is then simply found again. `urgent` asks the app's
/// thread even during a pause.
fn refresh(pointer: POINT, urgent: bool) {
    let changes: Vec<(HWND, i32)> = {
        let Ok(all) = PAPERS.lock() else { return };
        all.iter()
            .filter_map(|(handle, papers)| {
                let window = HWND(*handle as *mut _);
                let mut origin = POINT::default();
                // SAFETY: a stale handle only makes these calls fail, and
                // `origin` is a valid place to write to.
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
    // All note windows belong to one thread, so asking one of them is enough.
    let Some((first, _)) = changes.first() else {
        return;
    };
    if !answers(*first, urgent) {
        return;
    }
    for (window, style) in changes {
        set_style(window, style);
    }
}

/// Whether the thread of `window` handles messages right now. Changing a style
/// from another thread waits for that thread without any limit: the mouse of the
/// whole system would stall with it, and Windows may then drop the hook.
fn answers(window: HWND, urgent: bool) -> bool {
    let Ok(mut busy_until) = BUSY_UNTIL.lock() else {
        return false;
    };
    if !urgent && busy_until.is_some_and(|until| Instant::now() < until) {
        return false;
    }
    // SAFETY: `WM_NULL` carries no data and does nothing.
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
    // SAFETY: changes style bits and opacity; fails harmlessly on a stale handle.
    unsafe {
        let was_layered = GetWindowLongW(window, GWL_EXSTYLE) & layered != 0;
        SetWindowLongW(window, GWL_EXSTYLE, style | layered);
        if !was_layered {
            // A failure would leave the note unseen, which the click test checks.
            let _ = SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA);
        }
    }
}

/// For the click test: moves to a screen pixel and clicks, as one batch of input,
/// so the click follows the move as closely as it ever can.
pub fn click((x, y): (i32, i32)) -> Result<(), String> {
    // SAFETY: reads system settings only.
    let (left, top, width, height) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    // Absolute input counts the whole desktop as 65536 units each way.
    let units = |at: i32, size: i32| {
        ((i64::from(at) * 65536 + i64::from(size) - 1) / i64::from(size.max(1))) as i32
    };
    let input = |dx, dy, flags: MOUSE_EVENT_FLAGS| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let batch = [
        input(
            units(x - left, width),
            units(y - top, height),
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        ),
        input(0, 0, MOUSEEVENTF_LEFTDOWN),
        input(0, 0, MOUSEEVENTF_LEFTUP),
    ];
    // SAFETY: the slice and the size of its items are passed together.
    let sent = unsafe { SendInput(&batch, size_of::<INPUT>() as i32) };
    if sent as usize != batch.len() {
        return Err("SendInput was blocked".to_string());
    }
    // The pointer moves as the system works through the input, not before.
    std::thread::sleep(Duration::from_millis(100));
    let mut at = POINT::default();
    // SAFETY: `at` is a valid place to write to.
    unsafe { GetCursorPos(&mut at) }.map_err(|e| e.to_string())?;
    if (at.x, at.y) != (x, y) {
        return Err(format!("the pointer went to {}, {}", at.x, at.y));
    }
    Ok(())
}

/// For the click test: what the screen shows at a pixel, as red, green, blue.
pub fn screen_pixel((x, y): (i32, i32)) -> Option<(u8, u8, u8)> {
    // SAFETY: the screen context is released right after its only use.
    let colour = unsafe {
        let screen = GetDC(None);
        let colour = GetPixel(screen, x, y).0;
        ReleaseDC(None, screen);
        colour
    };
    let [red, green, blue, _] = colour.to_le_bytes();
    (colour != CLR_INVALID).then_some((red, green, blue))
}
