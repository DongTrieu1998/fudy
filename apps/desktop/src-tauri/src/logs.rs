//! Technical errors, written to `logs/` in Fudy's data folder (docs/06-kien-truc.md).

use std::fmt::{self, Display, Write as _};
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const FILE: &str = "fudy.log";
const OLD_FILE: &str = "fudy.old.log";
/// For each of the two files, so the log never takes much more than twice this.
const LIMIT: u64 = 512 * 1024;
const DETAIL_CHARS: usize = 2000;

static WRITING: Mutex<()> = Mutex::new(());

/// Records a technical error and returns the log file, unless it could not be written.
///
/// The detail must never contain what the user wrote (note content, titles, tags) or the names
/// of their apps.
pub fn error(code: &'static str, detail: &dyn Display) -> Option<PathBuf> {
    let message = describe(detail);
    report(format_args!("{code}: {message}"));

    let guard = lock(&WRITING);
    // Without the lock, two rotations could overwrite each other, so only append.
    let limit = if guard.is_some() { LIMIT } else { u64::MAX };
    let written = folder().and_then(|folder| {
        let now = OffsetDateTime::now_utc();
        append(&folder, limit, &line(now, &version(), code, &message)?)
    });
    written
        .map_err(|error| report(format_args!("cannot write the log: {error}")))
        .ok()
}

/// Like `to_string`, but a failing `Display` leaves what it wrote so far instead of panicking.
pub fn describe(detail: &dyn Display) -> String {
    let mut text = String::new();
    let _ = write!(text, "{detail}");
    text
}

/// Where a panic happened. Never its message: a string slicing panic, for one, quotes the string,
/// which may be a note.
pub fn place(location: Option<&Location<'_>>) -> String {
    location.map_or_else(|| "unknown location".to_owned(), ToString::to_string)
}

/// The text on one line, cut short if it is very long.
pub fn one_line(text: &str) -> String {
    text.chars()
        .take(DETAIL_CHARS)
        .map(|c| match c {
            '\u{2028}' | '\u{2029}' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect()
}

fn lock(mutex: &Mutex<()>) -> Option<MutexGuard<'_, ()>> {
    if !thread::panicking() {
        return Some(mutex.lock().unwrap_or_else(PoisonError::into_inner));
    }
    // The panic may have happened while this thread held the lock: waiting would hang.
    match mutex.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

fn report(message: fmt::Arguments<'_>) {
    // Not `eprintln!`, which panics when stderr is a closed pipe. Nowhere is left to report that.
    let _ = writeln!(io::stderr(), "{message}");
}

/// The table in docs/06-kien-truc.md, "Vị trí".
fn folder() -> io::Result<PathBuf> {
    let name = if cfg!(target_os = "linux") {
        "fudy"
    } else {
        "Fudy"
    };
    let data = dirs::data_dir().ok_or_else(|| io::Error::other("no data folder"))?;
    Ok(data.join(name).join("logs"))
}

/// A release changes the version in `tauri.conf.json` only, not the one of the crate.
fn version() -> String {
    serde_json::from_str::<serde_json::Value>(include_str!("../tauri.conf.json"))
        .ok()
        .and_then(|config| config["version"].as_str().map(str::to_owned))
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned())
}

fn line(now: OffsetDateTime, version: &str, code: &str, detail: &str) -> io::Result<String> {
    let now = now.format(&Rfc3339).map_err(io::Error::other)?;
    Ok(format!("{now} {version} {code} {}\n", one_line(detail)))
}

/// Creates the folder only now that there is something to write.
fn append(folder: &Path, limit: u64, line: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let path = folder.join(FILE);
    let size = match fs::metadata(&path) {
        Ok(metadata) => metadata.len(),
        Err(error) if error.kind() == ErrorKind::NotFound => 0,
        Err(error) => return Err(error),
    };
    if size > 0 && size + line.len() as u64 > limit {
        match fs::rename(&path, folder.join(OLD_FILE)) {
            // Another copy of Fudy has just moved it.
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            moved => moved?,
        }
    }
    // One write, so that lines from two copies of Fudy do not mix.
    OpenOptions::new()
        .append(true)
        .create(true)
        .open(&path)?
        .write_all(line.as_bytes())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_new_year() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_798_761_600).unwrap()
    }

    #[test]
    fn a_line_has_the_time_the_version_the_code_and_the_detail() {
        assert_eq!(
            line(at_new_year(), "1.2.3", "about.open", "no window").unwrap(),
            "2027-01-01T00:00:00Z 1.2.3 about.open no window\n"
        );
    }

    #[test]
    fn line_breaks_and_control_characters_are_flattened() {
        assert_eq!(one_line("a\r\nb\tc\u{2028}d\0e"), "a  b c d e");
    }

    #[test]
    fn a_long_detail_is_cut_between_characters() {
        let long = "ệ".repeat(DETAIL_CHARS + 500);
        assert_eq!(one_line(&long), "ệ".repeat(DETAIL_CHARS));
    }

    #[test]
    fn a_detail_that_fails_to_print_does_not_panic() {
        struct Broken;
        impl Display for Broken {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("half")?;
                Err(fmt::Error)
            }
        }
        assert_eq!(describe(&Broken), "half");
    }

    #[test]
    fn the_folder_is_created_on_the_first_write() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join("Fudy").join("logs");
        assert!(!folder.exists());

        let path = append(&folder, LIMIT, "first\n").unwrap();
        append(&folder, LIMIT, "second\n").unwrap();

        assert_eq!(path, folder.join(FILE));
        assert_eq!(fs::read_to_string(path).unwrap(), "first\nsecond\n");
    }

    #[test]
    fn a_full_file_replaces_the_older_one() {
        let folder = tempfile::tempdir().unwrap();
        let read = |name| fs::read_to_string(folder.path().join(name)).unwrap();

        append(folder.path(), 8, "one\n").unwrap();
        append(folder.path(), 8, "two\n").unwrap();
        assert!(!folder.path().join(OLD_FILE).exists());

        append(folder.path(), 8, "three\n").unwrap();
        assert_eq!(read(OLD_FILE), "one\ntwo\n");
        assert_eq!(read(FILE), "three\n");

        append(folder.path(), 8, "four\n").unwrap();
        assert_eq!(read(OLD_FILE), "three\n");
        assert_eq!(read(FILE), "four\n");
    }

    #[test]
    fn the_log_stays_bounded() {
        let folder = tempfile::tempdir().unwrap();
        let line = line(at_new_year(), "1.2.3", "test", &"ệ".repeat(DETAIL_CHARS)).unwrap();

        for _ in 0..300 {
            append(folder.path(), LIMIT, &line).unwrap();
        }

        for name in [FILE, OLD_FILE] {
            let size = fs::metadata(folder.path().join(name)).unwrap().len();
            assert!(size <= LIMIT, "{name} has {size} bytes");
        }
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_an_error() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join("logs");
        fs::write(&folder, "a file where the folder should be").unwrap();

        assert!(append(&folder, LIMIT, "lost\n").is_err());
    }

    #[test]
    fn a_panic_is_recorded_by_its_location_only() {
        let here = Location::caller();
        assert_eq!(
            place(Some(here)),
            format!("{}:{}:{}", here.file(), here.line(), here.column())
        );
        assert_eq!(place(None), "unknown location");
    }

    #[test]
    fn a_panic_while_writing_does_not_wait_for_the_lock() {
        struct LocksWhilePanicking<'a>(&'a Mutex<()>);
        impl Drop for LocksWhilePanicking<'_> {
            fn drop(&mut self) {
                assert!(lock(self.0).is_none());
            }
        }

        let mutex = Mutex::new(());
        let _held = mutex.lock().unwrap();
        let unwound = std::panic::catch_unwind(|| {
            let _locks = LocksWhilePanicking(&mutex);
            std::panic::resume_unwind(Box::new(()));
        });
        assert!(unwound.is_err());
    }
}
