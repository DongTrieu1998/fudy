use std::fmt;

use crate::command::ErrorCode;
use crate::note::PlacedNote;

/// Why a command was not carried out. Neither `Display` nor `Debug` shows note text.
#[derive(thiserror::Error)]
pub enum CommandError<E> {
    #[error("this actor may not do that")]
    PermissionDenied,
    #[error("there is no such note")]
    NotFound,
    #[error("the note changed since it was read")]
    Conflict { current: Box<PlacedNote> },
    #[error("invalid {0}")]
    Invalid(&'static str),
    #[error("{0}")]
    Store(E),
}

impl<E: ErrorCode> CommandError<E> {
    /// Stable code that the UI translates. Never change one that has been released.
    pub fn code(&self) -> &'static str {
        match self {
            Self::PermissionDenied => "permission.denied",
            Self::NotFound => "note.not_found",
            Self::Conflict { .. } => "note.conflict",
            Self::Invalid(_) => "note.invalid",
            Self::Store(error) => error.code(),
        }
    }
}

// Written by hand: a derived one would print the note inside `Conflict`.
impl<E: fmt::Debug> fmt::Debug for CommandError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PermissionDenied => f.write_str("PermissionDenied"),
            Self::NotFound => f.write_str("NotFound"),
            Self::Conflict { current } => f
                .debug_struct("Conflict")
                .field("id", &current.note.id)
                .field("rev", &current.note.rev)
                .finish_non_exhaustive(),
            Self::Invalid(field) => f.debug_tuple("Invalid").field(field).finish(),
            Self::Store(error) => f.debug_tuple("Store").field(error).finish(),
        }
    }
}
