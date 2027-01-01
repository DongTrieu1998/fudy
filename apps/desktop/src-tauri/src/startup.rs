//! What the user sees when Fudy cannot start. A release build has no console.

use std::fmt::Display;
use std::panic;
use std::path::Path;
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use fudy_store::StoreError;
use rfd::{MessageDialog, MessageLevel};

use crate::data::OpenError;
use crate::logs;
use crate::text::text;

// Each failure is both its code in the log and the key of the reason shown.
pub const APP: &str = "startup.app";
pub const TRAY: &str = "startup.tray";
pub const CRASH: &str = "startup.crash";
pub const DATA_TOO_NEW: &str = "startup.dataTooNew";
pub const DATA_DAMAGED: &str = "startup.dataDamaged";
pub const DATA: &str = "startup.data";

pub const TITLE_TEXT: &str = "startup.title";
pub const ADVICE_TEXT: &str = "startup.advice";
pub const DETAIL_TEXT: &str = "startup.detail";
pub const LOG_TEXT: &str = "startup.log";
pub const DATA_FILE_TEXT: &str = "startup.dataFile";

static STARTED: AtomicBool = AtomicBool::new(false);
static SHOWN: AtomicBool = AtomicBool::new(false);

/// Logs every panic, and reports one that stops Fudy from opening. Call from the main thread.
pub fn watch_panics() {
    let main = thread::current().id();
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // It prints the panic message, which may quote a note.
        if cfg!(debug_assertions) {
            default(info);
        }
        let place = logs::place(info.location());
        // A panic in here aborts, so this cannot recurse.
        if thread::current().id() == main && !STARTED.load(Ordering::SeqCst) {
            fail(CRASH, &place);
        }
        logs::error("panic", &place);
    }));
}

/// From now on, a panic is only logged.
pub fn succeeded() {
    STARTED.store(true, Ordering::SeqCst);
}

/// Logs why Fudy cannot start, tells the user, and exits.
pub fn fail(failure: &'static str, detail: &dyn Display) -> ! {
    show(failure, ADVICE_TEXT, detail, None)
}

/// Like [`fail`], with advice about the data and the path of its file, which is not logged.
pub fn fail_data(failure: &'static str, detail: &dyn Display, file: Option<&Path>) -> ! {
    show(failure, &advice_of(failure), detail, file)
}

pub fn data_failure(error: &OpenError) -> &'static str {
    match error {
        OpenError::Store(StoreError::TooNew { .. }) => DATA_TOO_NEW,
        OpenError::Store(error) if error.code() == "store.corrupt" => DATA_DAMAGED,
        _ => DATA,
    }
}

fn advice_of(failure: &str) -> String {
    format!("{failure}.advice")
}

fn show(failure: &'static str, advice: &str, detail: &dyn Display, file: Option<&Path>) -> ! {
    let log = logs::error(failure, detail);
    // The dialog runs a message loop, where a second failure could arrive.
    if !SHOWN.swap(true, Ordering::SeqCst) {
        MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title(say(TITLE_TEXT))
            .set_description(message(
                &say(failure),
                &say(advice),
                file,
                &logs::describe(detail),
                log.as_deref(),
            ))
            .show();
    }
    process::exit(1)
}

/// A missing text must not hide the failure, so its key stands in.
fn say(key: &str) -> String {
    text(key).unwrap_or_else(|_| key.to_owned())
}

fn message(
    reason: &str,
    advice: &str,
    file: Option<&Path>,
    detail: &str,
    log: Option<&Path>,
) -> String {
    let mut message = format!("{reason}\n\n{advice}\n\n");
    if let Some(path) = file {
        message.push_str(&say(DATA_FILE_TEXT).replace("{path}", &path.display().to_string()));
        message.push('\n');
    }
    message.push_str(&say(DETAIL_TEXT).replace("{detail}", &logs::one_line(detail)));
    if let Some(path) = log {
        message.push('\n');
        message.push_str(&say(LOG_TEXT).replace("{path}", &path.display().to_string()));
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_says_why_and_where_it_was_logged() {
        let log = Path::new("logs/fudy.log");
        assert_eq!(
            message("Why.", "Do this.", None, "no\ntray", Some(log)),
            "Why.\n\nDo this.\n\nChi tiết kỹ thuật: no tray\nĐã ghi lỗi vào: logs/fudy.log"
        );
    }

    #[test]
    fn the_message_names_no_log_that_was_not_written() {
        assert_eq!(
            message("Why.", "Do this.", None, "no tray", None),
            "Why.\n\nDo this.\n\nChi tiết kỹ thuật: no tray"
        );
    }

    #[test]
    fn a_data_failure_names_the_data_file() {
        let file = Path::new("Fudy/fudy.db");
        assert_eq!(
            message("Why.", "Do this.", Some(file), "broken", None),
            "Why.\n\nDo this.\n\nFile dữ liệu: Fudy/fudy.db\nChi tiết kỹ thuật: broken"
        );
    }

    #[test]
    fn data_of_a_newer_or_damaged_kind_has_its_own_failure() {
        // F-DATA-01/A4
        let newer = StoreError::TooNew {
            found: 99,
            supported: 2,
        };
        for (error, failure) in [
            (OpenError::from(newer), DATA_TOO_NEW),
            (StoreError::Damaged.into(), DATA_DAMAGED),
            (StoreError::Corrupt { column: "id" }.into(), DATA_DAMAGED),
            (StoreError::Stale.into(), DATA),
            (std::io::Error::other("no data folder").into(), DATA),
        ] {
            assert_eq!(data_failure(&error), failure, "{error}");
        }
    }

    #[test]
    fn a_missing_text_is_shown_as_its_key() {
        assert_eq!(say("no.such.key"), "no.such.key");
    }
}
