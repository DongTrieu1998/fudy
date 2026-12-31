/// Why the store could not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("the database has version {found}, this app knows up to {supported}")]
    TooNew { found: u32, supported: u32 },
    #[error("the database could not switch to WAL, it uses {0}")]
    JournalMode(String),
}

impl StoreError {
    /// Stable code that the UI translates. Never change one that has been released.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "store.database",
            Self::TooNew { .. } => "store.too_new",
            Self::JournalMode(_) => "store.journal_mode",
        }
    }
}
