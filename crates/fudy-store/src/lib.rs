//! Keeps Fudy's data in one SQLite file. Only the app process opens it (ADR 0002).

mod error;
mod migrate;
mod notes;

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OptionalExtension};

pub use error::StoreError;

pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens the database, creating or upgrading it as needed. The folder must exist.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::open_with(path, migrate::MIGRATIONS)
    }

    // Tests pass their own list, to see what a broken migration leaves behind.
    fn open_with(path: &Path, migrations: &[&str]) -> Result<Self, StoreError> {
        let supported = migrations.len() as u32;
        check_log_has_database(path)?;
        let mut connection = Connection::open(path)?;
        // Before anything that writes: a file from a newer app stays as it is. That includes the
        // checkpoint SQLite would run when closing the connection.
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
        let found = migrate::version(&connection, supported)?;
        // Before the upgrade and the switch to WAL, so that a damaged file stays as it is.
        check_integrity(&connection)?;
        if found > 0 && found < supported {
            migrate::backup(&connection, path, supported)?;
        }
        // SQLite answers with the mode it really uses instead of failing.
        let mode: String =
            connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
        if mode != "wal" {
            return Err(StoreError::JournalMode(mode));
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        // Off while migrating, because rebuilding a table drops it. It cannot change inside a
        // transaction, so `migrate` checks the references itself.
        connection.pragma_update(None, "foreign_keys", false)?;
        migrate::migrate(&mut connection, migrations)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        // Only now: a failed upgrade, too, copies nothing back into the database.
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, false)?;
        Ok(Self { connection })
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        let value = self
            .connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(value)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }
}

/// SQLite deletes the log of a database that is empty or missing, and with it the notes that were
/// only there. A new database never has one.
fn check_log_has_database(path: &Path) -> Result<(), StoreError> {
    let mut log = path.as_os_str().to_owned();
    log.push("-wal");
    if size(path)? == 0 && size(Path::new(&log))? > 0 {
        return Err(StoreError::Damaged);
    }
    Ok(())
}

/// A missing file has size 0.
fn size(path: &Path) -> io::Result<u64> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.len()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error),
    }
}

// One problem is enough to refuse the file, so SQLite stops there.
fn check_integrity(connection: &Connection) -> Result<(), StoreError> {
    let report: String = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if report != "ok" {
        return Err(StoreError::Damaged);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;

    fn database() -> (TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("fudy.db");
        (folder, path)
    }

    #[test]
    fn settings_survive_reopening() {
        let (_folder, path) = database();
        let store = Store::open(&path).unwrap();
        assert_eq!(store.setting("theme").unwrap(), None);
        store.set_setting("theme", "sáng").unwrap();
        store.set_setting("theme", "tối").unwrap();
        drop(store);

        let store = Store::open(&path).unwrap();
        assert_eq!(store.setting("theme").unwrap().as_deref(), Some("tối"));
    }

    #[test]
    fn tables_match_the_schema() {
        let (_folder, path) = database();
        let store = Store::open(&path).unwrap();
        let tables: String = store
            .connection
            .query_row(
                "SELECT group_concat(name ORDER BY name) FROM sqlite_schema WHERE type = 'table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            tables,
            "change_log,note_layout,notes,settings,sqlite_sequence"
        );
    }

    #[test]
    fn writes_are_durable() {
        let (_folder, path) = database();
        let store = Store::open(&path).unwrap();
        let pragma = |name: &str| -> String {
            store
                .connection
                .query_row(
                    &format!("SELECT CAST({name} AS TEXT) FROM pragma_{name}"),
                    [],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(pragma("journal_mode"), "wal");
        assert_eq!(pragma("synchronous"), "2", "2 is FULL");
        assert_eq!(pragma("foreign_keys"), "1");
    }

    #[test]
    fn a_database_from_a_newer_app_is_left_alone() {
        let (_folder, path) = database();
        let raw = Connection::open(&path).unwrap();
        raw.pragma_update(None, "user_version", 99).unwrap();
        drop(raw);

        let error = Store::open(&path).err().unwrap();
        assert_eq!(error.code(), "store.too_new");
        let raw = Connection::open(&path).unwrap();
        let version: u32 = raw
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 99);
        let mode: String = raw
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "delete", "still the mode it had");
    }

    #[test]
    fn a_damaged_file_is_not_overwritten() {
        let (_folder, path) = database();
        let damaged = "not a database ".repeat(100);
        std::fs::write(&path, &damaged).unwrap();

        let error = Store::open(&path).err().unwrap();
        assert_eq!(error.code(), "store.corrupt");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), damaged);
    }

    /// A database of that schema version with a page in its middle overwritten, and with a
    /// later write still in the log, as after a crash.
    fn with_a_damaged_page(path: &Path, version: usize) {
        const PAGE: usize = 4096;
        drop(Store::open_with(path, &migrate::MIGRATIONS[..version]).unwrap());
        let connection = Connection::open(path).unwrap();
        connection
            .execute_batch(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 400)
                 INSERT INTO settings SELECT printf('%04d', i), hex(zeroblob(200)) FROM n",
            )
            .unwrap();
        drop(connection);
        let mut bytes = std::fs::read(path).unwrap();
        let middle = bytes.len() / PAGE / 2 * PAGE;
        bytes[middle..middle + PAGE].fill(0xA5);
        std::fs::write(path, bytes).unwrap();

        let connection = Connection::open(path).unwrap();
        connection
            .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
            .unwrap();
        // The first key is on a page far from the damaged one.
        connection
            .execute("UPDATE settings SET value = 'late' WHERE key = '0001'", [])
            .unwrap();
    }

    #[test]
    fn a_database_with_a_damaged_page_is_left_byte_for_byte() {
        // Of the newest version, and one that would be upgraded.
        for version in [migrate::MIGRATIONS.len(), 1] {
            let (folder, path) = database();
            with_a_damaged_page(&path, version);
            let log = folder.path().join("fudy.db-wal");
            let read = || (std::fs::read(&path).unwrap(), std::fs::read(&log).unwrap());
            let before = read();
            assert!(!before.1.is_empty());

            let error = Store::open(&path).err().unwrap();
            assert_eq!(error.code(), "store.corrupt", "version {version}: {error}");
            assert!(read() == before, "version {version}: the files changed");
            assert!(!folder.path().join("backups").exists());
        }
    }

    #[test]
    fn a_log_without_its_database_is_not_thrown_away() {
        for is_missing in [false, true] {
            let (folder, path) = database();
            drop(Store::open(&path).unwrap());
            let connection = Connection::open(&path).unwrap();
            connection
                .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
                .unwrap();
            connection
                .execute("INSERT INTO settings VALUES ('theme', 'tối')", [])
                .unwrap();
            drop(connection);
            let log = folder.path().join("fudy.db-wal");
            let before = std::fs::read(&log).unwrap();
            assert!(!before.is_empty());
            if is_missing {
                std::fs::remove_file(&path).unwrap();
            } else {
                std::fs::write(&path, "").unwrap();
            }

            let result = Store::open(&path);
            assert_eq!(
                result.err().map(|error| error.code()),
                Some("store.corrupt")
            );
            assert!(std::fs::read(&log).unwrap() == before);
            assert_eq!(path.exists(), !is_missing);
        }
    }

    #[test]
    fn an_empty_file_without_a_log_is_a_new_database() {
        let (_folder, path) = database();
        std::fs::write(&path, "").unwrap();
        assert_eq!(Store::open(&path).unwrap().setting("theme").unwrap(), None);
    }
}
