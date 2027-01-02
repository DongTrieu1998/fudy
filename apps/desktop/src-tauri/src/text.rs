//! Text shown by the native side, from the same file as the UI's.

use std::collections::HashMap;

const VI: &str = include_str!("../../locales/vi.json");

pub fn text(key: &str) -> tauri::Result<String> {
    let mut messages: HashMap<String, String> = serde_json::from_str(VI)?;
    messages.remove(key).ok_or_else(|| {
        let message = format!("no text for {key}");
        std::io::Error::new(std::io::ErrorKind::NotFound, message).into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_the_native_side_shows_exists() {
        for key in [
            crate::tray::NEW_NOTE_TEXT,
            crate::desk::UNREADABLE_TITLE_TEXT,
            crate::desk::UNREADABLE_TEXT,
            crate::desk::UNAVAILABLE_TITLE_TEXT,
            crate::desk::UNAVAILABLE_TEXT,
            crate::tray::ABOUT_TEXT,
            crate::tray::QUIT_TEXT,
            crate::about::TITLE_TEXT,
            crate::startup::TITLE_TEXT,
            crate::startup::APP,
            crate::startup::TRAY,
            crate::startup::CRASH,
            crate::startup::ADVICE_TEXT,
            crate::startup::DETAIL_TEXT,
            crate::startup::LOG_TEXT,
            crate::startup::DATA_FILE_TEXT,
        ] {
            assert!(!text(key).unwrap().is_empty());
        }
        // Each failure of the data has advice of its own.
        for failure in [
            crate::startup::DATA_TOO_NEW,
            crate::startup::DATA_DAMAGED,
            crate::startup::DATA,
        ] {
            for key in [failure.to_owned(), format!("{failure}.advice")] {
                assert!(!text(&key).unwrap().is_empty());
            }
        }
    }

    #[test]
    fn a_missing_text_is_an_error() {
        assert!(text("no.such.key").is_err());
    }
}
