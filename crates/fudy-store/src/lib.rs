//! Keeps Fudy's data in one SQLite file. Only the app process opens it (ADR 0002).

mod error;
mod migrate;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

pub use error::StoreError;

pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens the database, creating or upgrading it as needed. The folder must exist.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path)?;
        // Before anything that writes: a file from a newer app stays as it is.
        migrate::version(&connection)?;
        // SQLite answers with the mode it really uses instead of failing.
        let mode: String =
            connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
        if mode != "wal" {
            return Err(StoreError::JournalMode(mode));
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        migrate::migrate(&mut connection)?;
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
    fn settings_is_the_only_table() {
        let (_folder, path) = database();
        let store = Store::open(&path).unwrap();
        let tables: String = store
            .connection
            .query_row(
                "SELECT group_concat(name) FROM sqlite_schema WHERE type = 'table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, "settings");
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
        assert_eq!(error.code(), "store.database");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), damaged);
    }
}
