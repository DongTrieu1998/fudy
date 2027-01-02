//! Synthetic input, window observation, DevTools crash, and native backdrop helpers for
//! the automated layer test on real Windows windows.

use std::collections::HashSet;
use std::ffi::c_void;
use std::io::{self, BufRead, Write};
use std::sync::OnceLock;
use std::time::Duration;

use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2Controller};
use windows::Win32::Foundation::{
    COLORREF, CloseHandle, FILETIME, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{CLR_INVALID, CreateSolidBrush, GetDC, GetPixel, ReleaseDC};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetProcessTimes, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput, SetFocus, VIRTUAL_KEY, VK_D,
    VK_LMENU, VK_LWIN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GW_HWNDNEXT, GWL_EXSTYLE,
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetTopWindow,
    GetWindow, GetWindowLongW, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, IsIconic,
    IsWindowVisible, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETWORKAREA, SW_SHOW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SetCursorPos, SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW,
    TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WNDCLASSW,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use crate::PlatformError;
use crate::overlay::WindowHandle;

const WM_BACKDROP_HALF: u32 = WM_APP + 1;
const WM_BACKDROP_FULL: u32 = WM_APP + 2;
const WM_BACKDROP_BACK: u32 = WM_APP + 3;
const WM_BACKDROP_FRONT: u32 = WM_APP + 4;
const WM_BACKDROP_QUIT: u32 = WM_APP + 5;

static BACKDROP_AREA: OnceLock<RECT> = OnceLock::new();

/// What Windows reports about a window.
#[derive(Debug, Clone, Copy)]
pub struct WindowState {
    pub tool_window: bool,
    pub app_window: bool,
    pub transparent: bool,
    pub visible: bool,
    pub iconic: bool,
    pub in_front: bool,
}

/// Moves the pointer to a screen pixel like a mouse does, rests a moment as a hand does, and clicks.
pub fn click((x, y): (i32, i32)) -> Result<(), PlatformError> {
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
    send_inputs(&[mouse_input(
        units(x - left, width),
        units(y - top, height),
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
    )])?;
    // Windows may drop a press that comes while the layer under it is being switched.
    std::thread::sleep(Duration::from_millis(100));
    left_click()?;
    // The pointer moves as the system works through the input, not before.
    std::thread::sleep(Duration::from_millis(100));
    let mut at = POINT::default();
    // SAFETY: `at` is a valid place to write to.
    unsafe { GetCursorPos(&mut at) }.map_err(|e| PlatformError::Os(e.to_string()))?;
    if (at.x, at.y) != (x, y) {
        return Err(PlatformError::Os(format!(
            "the pointer went to {}, {}",
            at.x, at.y
        )));
    }
    Ok(())
}

/// Teleports the cursor via `SetCursorPos`, which bypasses `WH_MOUSE_LL`.
pub fn set_cursor((x, y): (i32, i32)) -> Result<(), PlatformError> {
    // SAFETY: moves the cursor to screen coordinates; touches no memory of ours.
    unsafe { SetCursorPos(x, y) }.map_err(|e| PlatformError::Os(e.to_string()))
}

/// Sends a left press and release at the current cursor position.
pub fn left_click() -> Result<(), PlatformError> {
    let batch = [
        mouse_input(0, 0, MOUSEEVENTF_LEFTDOWN),
        mouse_input(0, 0, MOUSEEVENTF_LEFTUP),
    ];
    send_inputs(&batch)
}

/// Teleports the cursor via `SetCursorPos`, waits `delay`, then left-clicks.
pub fn jump_click(point: (i32, i32), delay: Duration) -> Result<(), PlatformError> {
    set_cursor(point)?;
    if !delay.is_zero() {
        std::thread::sleep(delay);
    }
    left_click()
}

/// Presses and releases a virtual key code.
pub fn press_key(vk: u16) -> Result<(), PlatformError> {
    let down = KEYBD_EVENT_FLAGS(0);
    let key = VIRTUAL_KEY(vk);
    let batch = [key_input(key, down), key_input(key, KEYEVENTF_KEYUP)];
    if send_inputs(&batch).is_ok() {
        return Ok(());
    }
    // Never leave a key stuck down.
    let _ = send_inputs(&batch[1..]);
    Err(PlatformError::Os("SendInput was blocked".to_owned()))
}

/// Presses and releases Win+D as one batch of input.
pub fn press_win_d() -> Result<(), PlatformError> {
    let down = KEYBD_EVENT_FLAGS(0);
    let batch = [
        key_input(VK_LWIN, down),
        key_input(VK_D, down),
        key_input(VK_D, KEYEVENTF_KEYUP),
        key_input(VK_LWIN, KEYEVENTF_KEYUP),
    ];
    if send_inputs(&batch).is_ok() {
        return Ok(());
    }
    // Part of it may have gone through: never leave a key down.
    let _ = send_inputs(&batch[2..]);
    Err(PlatformError::Os("SendInput was blocked".to_owned()))
}

/// Presses and releases the left Alt key so Windows lifts the `SetForegroundWindow` lock.
/// In the real app, clicking the tray icon grants foreground permission; synthetic tests have no
/// tray click and need a keyboard event right before focusing a layer.
pub fn unlock_foreground() -> Result<(), PlatformError> {
    press_key(VK_LMENU.0)
}

/// Presses and releases Alt+Space as one batch of input.
pub fn press_alt_space() -> Result<(), PlatformError> {
    let down = KEYBD_EVENT_FLAGS(0);
    let batch = [
        key_input(VK_LMENU, down),
        key_input(VK_SPACE, down),
        key_input(VK_SPACE, KEYEVENTF_KEYUP),
        key_input(VK_LMENU, KEYEVENTF_KEYUP),
    ];
    if send_inputs(&batch).is_ok() {
        return Ok(());
    }
    // Part of it may have gone through: never leave a key down.
    let _ = send_inputs(&batch[2..]);
    Err(PlatformError::Os("SendInput was blocked".to_owned()))
}

/// Whether any visible top-level window currently has the exact class name `class_name`.
pub fn has_visible_window_class(class_name: &str) -> bool {
    let target: Vec<u16> = class_name.encode_utf16().collect();
    let mut buf = [0u16; 256];
    let mut seen = 0usize;
    // SAFETY: only walks the top-level window list.
    let mut next = unsafe { GetTopWindow(None) }.ok();
    // The limit guards against a list that changes during the walk.
    while let Some(window) = next.filter(|_| seen < 10_000) {
        seen += 1;
        // SAFETY: reads visibility only; a stale handle returns false.
        if unsafe { IsWindowVisible(window) }.as_bool() {
            // SAFETY: `buf` is a valid mutable UTF-16 buffer.
            let raw_len = unsafe { GetClassNameW(window, &mut buf) };
            if let Ok(len) = usize::try_from(raw_len)
                && len == target.len()
                && len <= buf.len()
                && buf[..len] == *target
            {
                return true;
            }
        }
        // SAFETY: a stale handle only ends the walk.
        next = unsafe { GetWindow(window, GW_HWNDNEXT) }.ok();
    }
    false
}

/// What the screen shows at a pixel, as red, green, blue.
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

/// Reads the current styles and visibility of `window`.
pub fn window_state(window: WindowHandle) -> WindowState {
    let handle = HWND(window.raw() as *mut _);
    // SAFETY: reads only; a stale handle gives zeros.
    let (style, visible, iconic, in_front) = unsafe {
        (
            GetWindowLongW(handle, GWL_EXSTYLE) as u32,
            IsWindowVisible(handle).as_bool(),
            IsIconic(handle).as_bool(),
            GetForegroundWindow() == handle,
        )
    };
    WindowState {
        tool_window: style & WS_EX_TOOLWINDOW.0 != 0,
        app_window: style & WS_EX_APPWINDOW.0 != 0,
        transparent: style & WS_EX_TRANSPARENT.0 != 0,
        visible,
        iconic,
        in_front,
    }
}

/// Returns the current foreground window, if any.
pub fn foreground_window() -> Option<WindowHandle> {
    // SAFETY: reads the foreground window handle only.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        None
    } else {
        Some(WindowHandle::new(hwnd.0))
    }
}

/// Finds a top-level window by its exact title.
pub fn find_window(title: &str) -> Option<WindowHandle> {
    let wide: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` is null-terminated and outlives the call.
    let hwnd = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) }.ok()?;
    if hwnd.0.is_null() {
        None
    } else {
        Some(WindowHandle::new(hwnd.0))
    }
}

/// Returns the z-order indices (0 = topmost) of `windows` followed by the window titled `other`.
pub fn stack_places(windows: &[WindowHandle], other: &str) -> Result<Vec<usize>, PlatformError> {
    let mut handles: Vec<isize> = windows.iter().map(|w| w.raw()).collect();
    let other_handle =
        find_window(other).ok_or_else(|| PlatformError::Os(format!("no window titled {other}")))?;
    handles.push(other_handle.raw());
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
        .ok_or_else(|| PlatformError::Os("a window is not in the stack".to_owned()))
}

/// Total CPU time (kernel + user) used by this process so far.
pub fn process_cpu_time() -> Result<Duration, PlatformError> {
    // SAFETY: `GetCurrentProcess` returns a pseudo-handle that does not need closing.
    let ticks = handle_cpu_ticks(unsafe { GetCurrentProcess() })?;
    // `FILETIME` counts 100-nanosecond intervals.
    Ok(Duration::from_nanos(ticks.saturating_mul(100)))
}

/// Total CPU time (kernel + user) used by this process and all its descendants (such as WebView2
/// child processes), excluding `exclude_pid` and its subtree.
pub fn process_tree_cpu_time(exclude_pid: Option<u32>) -> Result<Duration, PlatformError> {
    // SAFETY: takes a read-only process snapshot of the system.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
        .map_err(|e| PlatformError::Os(e.to_string()))?;

    let mut pairs = Vec::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: `snapshot` is a valid Toolhelp handle and `entry.dwSize` is initialized.
    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
            // SAFETY: `snapshot` and `entry` remain valid for the next iteration.
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }
    // SAFETY: closes the snapshot handle created above.
    let _ = unsafe { CloseHandle(snapshot) };

    // SAFETY: reads the current process identifier only.
    let root = unsafe { GetCurrentProcessId() };
    let mut tree = HashSet::from([root]);
    let mut changed = true;
    while changed {
        changed = false;
        for &(pid, parent) in &pairs {
            if Some(pid) == exclude_pid {
                continue;
            }
            if tree.contains(&parent) && tree.insert(pid) {
                changed = true;
            }
        }
    }

    // SAFETY: `GetCurrentProcess` returns a pseudo-handle that does not need closing.
    let mut total_100ns = handle_cpu_ticks(unsafe { GetCurrentProcess() })?;
    for pid in tree {
        if pid == root {
            continue;
        }
        // SAFETY: opens a query-only handle to a descendant process.
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
        else {
            // A short-lived WebView2 helper may have exited since the snapshot.
            continue;
        };
        if let Ok(ticks) = handle_cpu_ticks(handle) {
            total_100ns = total_100ns.saturating_add(ticks);
        }
        // SAFETY: closes the handle returned by `OpenProcess`.
        let _ = unsafe { CloseHandle(handle) };
    }
    // `FILETIME` counts 100-nanosecond intervals.
    Ok(Duration::from_nanos(total_100ns.saturating_mul(100)))
}

fn handle_cpu_ticks(handle: HANDLE) -> Result<u64, PlatformError> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: `handle` is a valid process handle and all out-pointers are valid.
    unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
        .map_err(|e| PlatformError::Os(e.to_string()))?;
    let to_ticks =
        |ft: FILETIME| (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
    Ok(to_ticks(kernel).saturating_add(to_ticks(user)))
}

/// Crashes the renderer of `controller` through DevTools (`Page.crash`).
pub fn crash_page(controller: &ICoreWebView2Controller) -> Result<(), PlatformError> {
    // SAFETY: `controller` is a live COM interface on the UI thread.
    let webview: ICoreWebView2 =
        unsafe { controller.CoreWebView2() }.map_err(|e| PlatformError::Os(e.to_string()))?;
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_result, _json| Ok(())));
    // SAFETY: `webview`, the wide strings, and `handler` are valid for the call.
    unsafe { webview.CallDevToolsProtocolMethod(w!("Page.crash"), w!("{}"), &handler) }
        .map_err(|e| PlatformError::Os(e.to_string()))?;
    Ok(())
}

/// Runs a plain native window covering the primary monitor's work area in `color`.
/// Prints `ready`, `hit` on left press, and `key` on key press; obeys `half`, `full`, `back`,
/// `front` on stdin and exits when stdin closes.
pub fn run_backdrop(title: &str, (red, green, blue): (u8, u8, u8)) -> Result<(), PlatformError> {
    let mut area = RECT::default();
    // SAFETY: `area` is a valid `RECT` buffer for `SPI_GETWORKAREA`.
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut area as *mut RECT).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(|e| PlatformError::Os(e.to_string()))?;
    let _ = BACKDROP_AREA.set(area);

    // SAFETY: `None` requests the current module handle.
    let module = unsafe { GetModuleHandleW(None) }.map_err(|e| PlatformError::Os(e.to_string()))?;
    let class_name: Vec<u16> = "FudyLayerBackdrop\0".encode_utf16().collect();
    let title_wide: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let colorref = COLORREF(u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16));
    // SAFETY: creates a solid brush owned by the registered window class.
    let brush = unsafe { CreateSolidBrush(colorref) };

    let wc = WNDCLASSW {
        lpfnWndProc: Some(backdrop_proc),
        hInstance: module.into(),
        hbrBackground: brush,
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: `wc` and `class_name` are valid for registration.
    if unsafe { RegisterClassW(&wc) } == 0 {
        return Err(PlatformError::Os("RegisterClassW failed".to_owned()));
    }

    let width = area.right - area.left;
    let height = area.bottom - area.top;
    // SAFETY: class is registered and all pointers outlive the call.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_wide.as_ptr()),
            WS_POPUP | WS_VISIBLE,
            area.left,
            area.top,
            width,
            height,
            None,
            None,
            Some(module.into()),
            None,
        )
    }
    .map_err(|e| PlatformError::Os(e.to_string()))?;

    // Raise above other ordinary windows once, then drop topmost so pinned layers stay above it.
    // SAFETY: `hwnd` is a live window owned by this thread.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE,
        );
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_NOTOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }

    say("ready");

    let raw_hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let target = HWND(raw_hwnd as *mut _);
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let msg = match line.trim() {
                "half" => Some(WM_BACKDROP_HALF),
                "full" => Some(WM_BACKDROP_FULL),
                "back" => Some(WM_BACKDROP_BACK),
                "front" => Some(WM_BACKDROP_FRONT),
                _ => None,
            };
            if let Some(msg) = msg {
                // SAFETY: posts a custom message to the backdrop window.
                let _ = unsafe { PostMessageW(Some(target), msg, WPARAM(0), LPARAM(0)) };
            }
        }
        // SAFETY: tells the message loop to exit when the parent closes stdin.
        let _ = unsafe { PostMessageW(Some(target), WM_BACKDROP_QUIT, WPARAM(0), LPARAM(0)) };
    });

    let mut message = MSG::default();
    // SAFETY: `message` is a valid place to write to.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: dispatches the message retrieved by `GetMessageW`.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

unsafe extern "system" fn backdrop_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            say("hit");
            LRESULT(0)
        }
        WM_KEYDOWN => {
            say("key");
            LRESULT(0)
        }
        WM_BACKDROP_HALF => {
            if let Some(area) = BACKDROP_AREA.get() {
                let width = (area.right - area.left) / 2;
                let height = area.bottom - area.top;
                // SAFETY: `hwnd` is this thread's live backdrop window.
                let _ = unsafe {
                    SetWindowPos(
                        hwnd,
                        None,
                        area.left,
                        area.top,
                        width,
                        height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
            }
            LRESULT(0)
        }
        WM_BACKDROP_FULL => {
            if let Some(area) = BACKDROP_AREA.get() {
                let width = area.right - area.left;
                let height = area.bottom - area.top;
                // SAFETY: `hwnd` is this thread's live backdrop window.
                let _ = unsafe {
                    SetWindowPos(
                        hwnd,
                        None,
                        area.left,
                        area.top,
                        width,
                        height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
            }
            LRESULT(0)
        }
        WM_BACKDROP_BACK => {
            // SAFETY: a window handle is an opaque value checked by Windows.
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
            LRESULT(0)
        }
        WM_BACKDROP_FRONT => {
            // SAFETY: a window handle is an opaque value checked by Windows.
            let _ =
                unsafe { SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE) };
            LRESULT(0)
        }
        WM_BACKDROP_QUIT | WM_DESTROY => {
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: forwards unhandled messages to Windows.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn say(line: &str) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn mouse_input(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn key_input(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn send_inputs(batch: &[INPUT]) -> Result<(), PlatformError> {
    // SAFETY: the slice and the size of its items are passed together.
    let sent = unsafe { SendInput(batch, size_of::<INPUT>() as i32) };
    if sent as usize == batch.len() {
        Ok(())
    } else {
        Err(PlatformError::Os("SendInput was blocked".to_owned()))
    }
}
