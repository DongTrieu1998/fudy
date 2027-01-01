use fudy_core::ErrorCode;

/// Why the store could not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("the database has version {found}, this app knows up to {supported}")]
    TooNew { found: u32, supported: u32 },
    #[error("the database could not switch to WAL, it uses {0}")]
    JournalMode(String),
    #[error("could not copy the database before upgrading it: {0}")]
    Backup(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("the note changed in the database since it was read")]
    Stale,
    #[error("the upgrade left a row in {table} that refers to nothing")]
    ForeignKey { table: String },
    /// Names the column only: the value may be something the user typed.
    #[error("the database holds an unreadable value in column {column}")]
    Corrupt { column: &'static str },
}

impl StoreError {
    /// Stable code that the UI translates. Never change one that has been released.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "store.database",
            Self::TooNew { .. } => "store.too_new",
            Self::JournalMode(_) => "store.journal_mode",
            Self::Backup(_) => "store.backup",
            Self::Stale => "store.stale",
            Self::ForeignKey { .. } => "store.foreign_key",
            Self::Corrupt { .. } => "store.corrupt",
        }
    }
}

impl ErrorCode for StoreError {
    fn code(&self) -> &'static str {
        self.code()
    }
}
