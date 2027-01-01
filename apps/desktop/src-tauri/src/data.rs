//! Where Fudy's data is, and how it is opened.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fudy_core::{Core, Environment};
use fudy_store::{Store, StoreError};
use time::OffsetDateTime;
use uuid::Uuid;

pub const FILE: &str = "fudy.db";

/// The table in docs/06-kien-truc.md, "Vị trí".
pub fn folder() -> io::Result<PathBuf> {
    let name = if cfg!(target_os = "linux") {
        "fudy"
    } else {
        "Fudy"
    };
    let data = dirs::data_dir().ok_or_else(|| io::Error::other("no data folder"))?;
    Ok(data.join(name))
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("no data folder: {0}")]
    Folder(#[from] io::Error),
    #[error("{code}: {0}", code = .0.code())]
    Store(#[from] StoreError),
}

impl OpenError {
    /// For the log: SQLite names the file it cannot open, and the path holds the user's name.
    pub fn detail(&self, folder: &Path) -> String {
        self.to_string()
            .replace(&folder.display().to_string(), "<data>")
    }
}

/// Opens the database in that folder, creating both as needed.
pub fn open(folder: &Path) -> Result<Core<Store, SystemEnvironment>, OpenError> {
    fs::create_dir_all(folder)?;
    let store = Store::open(&folder.join(FILE))?;
    Ok(Core::new(store, SystemEnvironment))
}

pub struct SystemEnvironment;

impl Environment for SystemEnvironment {
    fn now(&self) -> i64 {
        // Fits until the year 292 million.
        (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
    }

    fn random(&self) -> [u8; 10] {
        // `new_v4` panics rather than hand out weak randomness. Its bytes 6 to 9 are skipped:
        // some of their bits are fixed.
        let id = Uuid::new_v4().into_bytes();
        let mut random = [0; 10];
        random[..6].copy_from_slice(&id[..6]);
        random[6..].copy_from_slice(&id[10..14]);
        random
    }
}

#[cfg(test)]
mod tests {
    use fudy_core::NoteState;

    use super::*;

    #[test]
    fn the_folder_and_the_database_are_created() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join("Fudy");

        let core = open(&folder).unwrap();

        assert!(folder.join(FILE).is_file());
        assert!(core.notes(NoteState::Live).unwrap().notes.is_empty());
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join("Fudy");
        fs::write(&folder, "a file where the folder should be").unwrap();

        assert!(matches!(open(&folder), Err(OpenError::Folder(_))));
    }

    #[test]
    fn the_detail_names_the_code_but_not_the_path() {
        let data = tempfile::tempdir().unwrap();
        // A folder where the database should be, so SQLite cannot open it.
        fs::create_dir(data.path().join(FILE)).unwrap();

        let error = open(data.path()).err().unwrap();
        let detail = error.detail(data.path());

        assert!(detail.starts_with("store.database: "), "{detail}");
        let path = data.path().display().to_string();
        assert!(!detail.contains(&path), "{detail}");
    }

    #[test]
    fn the_time_is_in_milliseconds_and_the_bytes_are_random() {
        // 2020-01-01, and far enough ahead to tell milliseconds from micro- or seconds.
        let now = SystemEnvironment.now();
        assert!((1_577_836_800_000..100_000_000_000_000).contains(&now));
        assert_ne!(SystemEnvironment.random(), SystemEnvironment.random());
    }
}
