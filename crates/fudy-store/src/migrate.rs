use rusqlite::{Connection, TransactionBehavior};

use crate::StoreError;

/// In order; the position plus one is the schema version. A released one is never edited.
///
/// There is no copy of the file before migrating yet: the first migration only runs on a new
/// database. The second one has to bring that copy with it.
const MIGRATIONS: &[&str] = &[include_str!("migrations/0001_settings.sql")];

/// The schema version of the file, or an error when a newer app wrote it.
pub(crate) fn version(connection: &Connection) -> Result<u32, StoreError> {
    let found: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let supported = MIGRATIONS.len() as u32;
    if found > supported {
        return Err(StoreError::TooNew { found, supported });
    }
    Ok(found)
}

pub(crate) fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current = version(&transaction)?;
    for (version, migration) in (1u32..).zip(MIGRATIONS) {
        if version > current {
            transaction.execute_batch(migration)?;
            transaction.pragma_update(None, "user_version", version)?;
        }
    }
    transaction.commit()?;
    Ok(())
}
