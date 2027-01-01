use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::StoreError;

/// In order; the position plus one is the schema version. A released one is never edited.
///
/// An existing database is copied to `backups` before any of these runs on it.
pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_settings.sql"),
    include_str!("migrations/0002_notes.sql"),
];

/// The schema version of the file, or an error when a newer app wrote it.
pub(crate) fn version(connection: &Connection, supported: u32) -> Result<u32, StoreError> {
    let found: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if found > supported {
        return Err(StoreError::TooNew { found, supported });
    }
    Ok(found)
}

/// Copies the database to `backups` next to it, named after the version it is about to get.
pub(crate) fn backup(
    connection: &Connection,
    path: &Path,
    new_version: u32,
) -> Result<(), StoreError> {
    copy(connection, path, new_version).map_err(StoreError::Backup)
}

fn copy(
    connection: &Connection,
    path: &Path,
    new_version: u32,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let folder = path.parent().unwrap_or(Path::new("")).join("backups");
    fs::create_dir_all(&folder)?;
    let name = format!("before-schema-{new_version}.db");
    // Written under another name, so that a copy cut short never looks like a good one.
    let temporary = folder.join(format!("{name}.tmp"));
    match fs::remove_file(&temporary) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    let written = write_copy(connection, &temporary, &folder.join(name));
    if written.is_err() {
        // A full disk must not be left fuller. The first error is the one worth reporting.
        let _ = fs::remove_file(&temporary);
    }
    written
}

fn write_copy(
    connection: &Connection,
    temporary: &Path,
    finished: &Path,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let target = temporary.to_str().ok_or("the path is not valid UTF-8")?;
    connection.execute("VACUUM INTO ?1", [target])?;
    // SQLite does not sync the output of VACUUM INTO.
    File::options().write(true).open(temporary)?.sync_all()?;
    fs::rename(temporary, finished)?;
    Ok(())
}

pub(crate) fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current = version(&transaction, migrations.len() as u32)?;
    for (version, migration) in (1u32..).zip(migrations) {
        if version > current {
            transaction.execute_batch(migration)?;
            transaction.pragma_update(None, "user_version", version)?;
        }
    }
    // Only after an upgrade: it reads every row, too much for every start.
    if (current as usize) < migrations.len() {
        check_references(&transaction)?;
    }
    transaction.commit()?;
    Ok(())
}

fn check_references(connection: &Connection) -> Result<(), StoreError> {
    let broken: Option<String> = connection
        .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
        .optional()?;
    match broken {
        Some(table) => Err(StoreError::ForeignKey { table }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;
    use crate::Store;

    const NOTE: &str = "INSERT INTO notes
        (id, title, body, color, state, is_private, rev, created_at, updated_at)
        VALUES ('0192f0c1-0000-7000-8000-000000000000', 'tiêu đề', 'chữ', 'cream', 'live',
                0, 1, 5, 5)";

    /// A database as the app of that schema version left it.
    fn old_database(version: u32) -> (TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("fudy.db");
        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .unwrap();
        for migration in &MIGRATIONS[..version as usize] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .pragma_update(None, "user_version", version)
            .unwrap();
        connection
            .execute("INSERT INTO settings VALUES ('theme', 'tối')", [])
            .unwrap();
        if version >= 2 {
            connection.execute(NOTE, []).unwrap();
        }
        (folder, path)
    }

    /// Version, table names, settings and notes, read without going through `Store`.
    fn contents(path: &Path) -> (u32, String, String, Option<String>) {
        let connection = Connection::open(path).unwrap();
        let text = |sql: &str| -> Option<String> {
            connection.query_row(sql, [], |row| row.get(0)).unwrap()
        };
        let found = version(&connection, u32::MAX).unwrap();
        let tables =
            text("SELECT group_concat(name ORDER BY name) FROM sqlite_schema WHERE type = 'table'");
        let settings = text("SELECT group_concat(key || '=' || value) FROM settings");
        let notes = if found >= 2 {
            text("SELECT group_concat(title || ':' || body) FROM notes")
        } else {
            None
        };
        (found, tables.unwrap(), settings.unwrap(), notes)
    }

    #[test]
    fn every_older_version_opens_with_its_data_and_leaves_a_copy() {
        // F-DATA-01/A2
        let supported = MIGRATIONS.len() as u32;
        for old in 1..supported {
            let (folder, path) = old_database(old);
            let before = contents(&path);

            let store = Store::open(&path).unwrap();
            assert_eq!(store.setting("theme").unwrap().as_deref(), Some("tối"));
            drop(store);

            let after = contents(&path);
            assert_eq!(after.0, supported);
            assert_eq!(after.2, before.2);
            if old >= 2 {
                assert_eq!(after.3, before.3);
            }
            let backups = folder.path().join("backups");
            let copy = backups.join(format!("before-schema-{supported}.db"));
            assert_eq!(contents(&copy), before);
            assert_eq!(fs::read_dir(backups).unwrap().count(), 1);
        }
    }

    #[test]
    fn a_new_database_is_not_copied() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("fudy.db");
        drop(Store::open(&path).unwrap());
        drop(Store::open(&path).unwrap());
        assert!(!folder.path().join("backups").exists());
    }

    #[test]
    fn a_failed_upgrade_changes_nothing() {
        // F-DATA-01/A3
        let (folder, path) = old_database(2);
        let before = contents(&path);
        let mut broken = MIGRATIONS.to_vec();
        broken.push(
            "CREATE TABLE extra (x INTEGER);
             UPDATE settings SET value = 'hỏng';
             UPDATE notes SET body = 'hỏng';
             INSERT INTO missing VALUES (1);",
        );

        let error = Store::open_with(&path, &broken).err().unwrap();
        assert_eq!(error.code(), "store.database");
        assert_eq!(contents(&path), before);
        // A leftover from an interrupted copy does not get in the way.
        fs::write(folder.path().join("backups/before-schema-3.db.tmp"), "dở").unwrap();
        let error = Store::open_with(&path, &broken).err().unwrap();
        assert_eq!(error.code(), "store.database");

        drop(Store::open(&path).unwrap());
        assert_eq!(contents(&path), before);
    }

    #[test]
    fn a_failed_upgrade_of_an_older_version_changes_nothing() {
        // F-DATA-01/A3
        let (_folder, path) = old_database(1);
        let before = contents(&path);
        let broken = [
            MIGRATIONS[0],
            MIGRATIONS[1],
            "INSERT INTO missing VALUES (1)",
        ];

        let error = Store::open_with(&path, &broken).err().unwrap();
        assert_eq!(error.code(), "store.database");
        assert_eq!(contents(&path), before);
        drop(Store::open(&path).unwrap());
        assert_eq!(contents(&path).0, MIGRATIONS.len() as u32);
    }

    /// A database of the newest version with a note, its layout and a log row.
    fn database_with_children() -> (TempDir, PathBuf) {
        let (folder, path) = old_database(2);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "INSERT INTO note_layout SELECT id, 1, 0, 0, 236, NULL, '', 1, 0, 1.0, 0
                     FROM notes;
                 INSERT INTO change_log (note_id, actor, session_id, operation, at)
                     SELECT id, 'user', 's', 'create', 5 FROM notes;",
            )
            .unwrap();
        (folder, path)
    }

    #[test]
    fn a_migration_can_rebuild_a_table_that_others_refer_to() {
        let (_folder, path) = database_with_children();
        let before = contents(&path);
        let mut rebuild = MIGRATIONS.to_vec();
        rebuild.push(
            "CREATE TABLE notes_new (
                 row_id INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, title TEXT NOT NULL,
                 body TEXT NOT NULL, color TEXT NOT NULL, state TEXT NOT NULL,
                 is_private INTEGER NOT NULL, rev INTEGER NOT NULL, created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL, trashed_at INTEGER, deleted_at INTEGER
             ) STRICT;
             INSERT INTO notes_new SELECT * FROM notes;
             DROP TABLE notes;
             ALTER TABLE notes_new RENAME TO notes;",
        );

        let store = Store::open_with(&path, &rebuild).unwrap();
        let joined: u32 = store
            .connection
            .query_row(
                "SELECT count(*) FROM notes n JOIN note_layout l ON l.note_id = n.id
                 JOIN change_log c ON c.note_id = n.id",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(joined, 1);
        // Enforced again once the upgrade is done.
        assert!(store.connection.execute("DELETE FROM notes", []).is_err());
        drop(store);
        assert_eq!(contents(&path).3, before.3);
    }

    #[test]
    fn a_migration_that_leaves_an_orphan_changes_nothing() {
        let (_folder, path) = database_with_children();
        let before = contents(&path);
        let mut orphaning = MIGRATIONS.to_vec();
        orphaning.push("DELETE FROM notes");

        let error = Store::open_with(&path, &orphaning).err().unwrap();
        assert_eq!(error.code(), "store.foreign_key");
        assert!(!error.to_string().contains("chữ"));
        assert_eq!(contents(&path), before);
    }

    #[test]
    fn a_copy_that_cannot_be_finished_is_removed() {
        let (folder, path) = old_database(1);
        let backups = folder.path().join("backups");
        // A folder where the copy should end up, so the last step fails.
        fs::create_dir_all(backups.join("before-schema-2.db")).unwrap();

        let error = Store::open(&path).err().unwrap();
        assert_eq!(error.code(), "store.backup");
        assert!(!backups.join("before-schema-2.db.tmp").exists());
    }

    #[test]
    fn no_upgrade_without_a_copy() {
        // F-DATA-01/A3
        let (folder, path) = old_database(1);
        let before = contents(&path);
        fs::write(folder.path().join("backups"), "a file, not a folder").unwrap();

        let error = Store::open(&path).err().unwrap();
        assert_eq!(error.code(), "store.backup");
        assert_eq!(contents(&path), before);
    }

    #[test]
    fn the_unsaved_log_of_a_newer_app_is_left_alone() {
        // F-DATA-01/A4
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("newer.db");
        let newer = Connection::open(&source).unwrap();
        newer.pragma_update(None, "journal_mode", "WAL").unwrap();
        newer.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
        newer
            .execute_batch(
                "CREATE TABLE future (x TEXT);
                 INSERT INTO future VALUES ('chưa checkpoint');
                 PRAGMA user_version = 99;",
            )
            .unwrap();
        // Copied while the other app is still open, as after a crash.
        let path = folder.path().join("fudy.db");
        let log = folder.path().join("fudy.db-wal");
        fs::copy(&source, &path).unwrap();
        fs::copy(folder.path().join("newer.db-wal"), &log).unwrap();
        let before = (fs::read(&path).unwrap(), fs::read(&log).unwrap());
        assert!(!before.1.is_empty());

        let error = Store::open(&path).err().unwrap();
        assert_eq!(error.code(), "store.too_new");
        assert_eq!((fs::read(&path).unwrap(), fs::read(&log).unwrap()), before);
    }
}
