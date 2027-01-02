//! Windows sends `WM_ENDSESSION` to a hidden window of tao, which in 0.38.1 panics when that
//! happens while a window is being created (https://trello.com/c/yVF57eix). So the message is
//! taken from that window before tao sees it.

use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GetClassNameW, WM_ENDSESSION, WM_NCDESTROY,
};
use windows::core::BOOL;

use crate::PlatformError;

/// The class tao gives the window that hears of the end of the session.
const EVENT_TARGET_CLASS: &str = "Tao Thread Event Target";
const SUBCLASS_ID: usize = 1;

type Close = Box<dyn Fn()>;

pub fn on_end(close: impl Fn() + 'static) -> Result<(), PlatformError> {
    let window = event_target()
        .ok_or_else(|| PlatformError::Os("no event loop window on this thread".to_owned()))?;
    let close: *const Close = Rc::into_raw(Rc::new(Box::new(close)));
    // SAFETY: the window belongs to this thread, and `procedure` owns `close` until the window
    // is destroyed.
    let subclassed =
        unsafe { SetWindowSubclass(window, Some(procedure), SUBCLASS_ID, close as usize) };
    if !subclassed.as_bool() {
        // SAFETY: from `Rc::into_raw` above, and Windows did not keep it.
        drop(unsafe { Rc::from_raw(close) });
        return Err(PlatformError::Os("SetWindowSubclass failed".to_owned()));
    }
    Ok(())
}

fn event_target() -> Option<HWND> {
    let mut found: Option<HWND> = None;
    // SAFETY: `found` outlives the call, which is the only time `find` gets its address. The
    // result only says whether `find` stopped early.
    let _ = unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(find),
            LPARAM(&raw mut found as isize),
        )
    };
    found
}

unsafe extern "system" fn find(window: HWND, found: LPARAM) -> BOOL {
    let mut name = [0; 64];
    // SAFETY: Windows writes no more than the buffer holds.
    let length = unsafe { GetClassNameW(window, &mut name) };
    let name = &name[..usize::try_from(length).unwrap_or(0)];
    if !name.iter().copied().eq(EVENT_TARGET_CLASS.encode_utf16()) {
        return true.into();
    }
    // SAFETY: `found` is the address that `event_target` passed, and it is still waiting.
    unsafe { *(found.0 as *mut Option<HWND>) = Some(window) };
    false.into()
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    let close = data as *const Close;
    // A zero `wparam` says that the end was cancelled.
    if message == WM_ENDSESSION && wparam.0 != 0 {
        // SAFETY: `data` is from `Rc::into_raw`, and the subclass still owns it. The extra count
        // keeps it alive should the window be destroyed during the call.
        let close = unsafe {
            Rc::increment_strong_count(close);
            Rc::from_raw(close)
        };
        // Unwinding into Windows would abort. The panic hook has logged it already.
        let _ = panic::catch_unwind(AssertUnwindSafe(|| close()));
        return LRESULT(0);
    }
    if message == WM_NCDESTROY {
        // SAFETY: the window is the one this procedure was set on. Once it is removed, no later
        // message brings `data` back, so the count of `on_end` is given up exactly once.
        unsafe {
            if RemoveWindowSubclass(window, Some(procedure), SUBCLASS_ID).as_bool() {
                drop(Rc::from_raw(close));
            }
        }
    }
    // SAFETY: passes on what Windows gave this procedure.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SendMessageW,
        WINDOW_EX_STYLE, WM_APP, WNDCLASSW, WS_OVERLAPPED,
    };
    use windows::core::{PCWSTR, w};

    use super::*;

    thread_local! {
        /// What reached the window's own procedure. Every test has its own thread.
        static RECEIVED: RefCell<Vec<(u32, usize)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn record(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        RECEIVED.with_borrow_mut(|received| received.push((message, wparam.0)));
        // SAFETY: passes on what Windows gave this procedure.
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    /// A hidden window like the one of tao.
    fn event_loop_window() -> HWND {
        const CLASS: PCWSTR = w!("Tao Thread Event Target");
        let class = WNDCLASSW {
            lpfnWndProc: Some(record),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: the name and the procedure live as long as the process. Registering fails when
        // another test was first, with the same class.
        unsafe { RegisterClassW(&class) };
        // SAFETY: the class is registered, and every other argument may be empty.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                PCWSTR::null(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    fn send(window: HWND, message: u32, wparam: usize) {
        // SAFETY: the window is of this thread, and the messages sent here carry no pointers.
        unsafe { SendMessageW(window, message, Some(WPARAM(wparam)), Some(LPARAM(0))) };
    }

    fn received(message: u32) -> Vec<usize> {
        RECEIVED.with_borrow(|received| {
            received
                .iter()
                .filter(|(received, _)| *received == message)
                .map(|(_, wparam)| *wparam)
                .collect()
        })
    }

    /// Watches the window and counts the calls.
    fn watch() -> Rc<Cell<u32>> {
        let calls = Rc::new(Cell::new(0));
        let counted = Rc::clone(&calls);
        on_end(move || counted.set(counted.get() + 1)).unwrap();
        calls
    }

    #[test]
    fn without_an_event_loop_window_there_is_nothing_to_watch() {
        assert!(matches!(on_end(|| {}), Err(PlatformError::Os(_))));
    }

    #[test]
    fn only_a_real_end_closes_and_the_window_never_hears_of_it() {
        let window = event_loop_window();
        let calls = watch();

        send(window, WM_ENDSESSION, 0);
        assert_eq!(calls.get(), 0);
        send(window, WM_ENDSESSION, 1);
        assert_eq!(calls.get(), 1);

        assert_eq!(received(WM_ENDSESSION), [0]);
    }

    #[test]
    fn other_messages_reach_the_window() {
        let window = event_loop_window();
        let calls = watch();

        send(window, WM_APP, 7);

        assert_eq!(received(WM_APP), [7]);
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn destroying_the_window_drops_the_closure() {
        let window = event_loop_window();
        let calls = watch();
        assert_eq!(Rc::strong_count(&calls), 2);

        // SAFETY: the window is of this thread.
        unsafe { DestroyWindow(window) }.unwrap();

        assert_eq!(Rc::strong_count(&calls), 1);
        assert_eq!(received(WM_NCDESTROY).len(), 1);
    }

    #[test]
    fn a_panic_while_closing_does_not_reach_windows() {
        let window = event_loop_window();
        on_end(|| panic::resume_unwind(Box::new(()))).unwrap();

        send(window, WM_ENDSESSION, 1);

        assert!(received(WM_ENDSESSION).is_empty());
    }
}
