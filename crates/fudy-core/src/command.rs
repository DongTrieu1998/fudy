//! What goes into the core, what comes out, and what others implement for it.

use serde::{Deserialize, Serialize};

use crate::note::{Layout, Note, NoteId, NoteState, PaperColor, PlacedNote, Position, Size};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    User,
    Mcp,
    Plugin(String),
    Import,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandContext {
    pub actor: Actor,
    pub session_id: SessionId,
    /// Conflict detection.
    pub expected_rev: Option<u64>,
}

/// A field that is absent stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct LayoutChange {
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub position: Option<Position>,
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub size: Option<Size>,
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub pinned: Option<bool>,
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub collapsed: Option<bool>,
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub opacity: Option<f64>,
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub z_order: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct NewNote {
    pub title: String,
    pub body: String,
    pub color: PaperColor,
    pub layout: Layout,
}

/// A field that is absent stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct NoteEdit {
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub title: Option<String>,
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub body: Option<String>,
    #[cfg_attr(feature = "typescript", ts(optional = nullable))]
    pub color: Option<PaperColor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Create(NewNote),
    Edit { id: NoteId, change: NoteEdit },
    ChangeLayout { id: NoteId, change: LayoutChange },
    TakeDown { id: NoteId },
    PutUp { id: NoteId },
    Trash { id: NoteId },
    Restore { id: NoteId },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct NoteLayout {
    pub id: NoteId,
    pub layout: Layout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    NoteChanged(PlacedNote),
    NoteLayout(NoteLayout),
}

impl Event {
    pub fn name(&self) -> &'static str {
        match self {
            Self::NoteChanged(_) => "note.changed",
            Self::NoteLayout(_) => "note.layout",
        }
    }
}

/// The notes of one state. One row that cannot be read must not hide every other note, so it is
/// counted instead. The UI must tell the user when `unreadable` is above 0: a note is missing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct NoteList {
    pub notes: Vec<PlacedNote>,
    pub unreadable: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub note: PlacedNote,
    /// `None` when the command changed nothing.
    pub event: Option<Event>,
}

/// Passed in so that tests control time and randomness.
pub trait Environment {
    /// UTC milliseconds.
    fn now(&self) -> i64;
    fn random(&self) -> [u8; 10];
}

#[derive(Debug, Clone, Copy)]
pub enum Change<'a> {
    Created(&'a PlacedNote),
    Note {
        before: &'a Note,
        after: &'a Note,
    },
    Layout {
        id: NoteId,
        before: &'a Layout,
        after: &'a Layout,
    },
}

impl Change<'_> {
    pub fn note_id(&self) -> NoteId {
        match self {
            Self::Created(placed) => placed.note.id,
            Self::Note { after, .. } => after.id,
            Self::Layout { id, .. } => *id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Create,
    Edit,
    Layout,
    TakeDown,
    PutUp,
    Trash,
    Restore,
}

impl Operation {
    /// Stored in the change log. Never change one that has been released.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Edit => "edit",
            Self::Layout => "layout",
            Self::TakeDown => "take_down",
            Self::PutUp => "put_up",
            Self::Trash => "trash",
            Self::Restore => "restore",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub actor: Actor,
    pub session_id: SessionId,
    pub operation: Operation,
    pub at: i64,
    /// The store may keep the previous row instead when it is from the same actor, session and
    /// operation.
    pub joins_previous: bool,
}

/// A stable code that the UI translates.
pub trait ErrorCode {
    fn code(&self) -> &'static str;
}

pub trait NoteStore {
    type Error: std::error::Error + ErrorCode;

    fn find(&self, id: NoteId) -> Result<Option<PlacedNote>, Self::Error>;

    fn list(&self, state: NoteState) -> Result<NoteList, Self::Error>;

    /// The color of the note that was created last, in any state. `None` without notes, and when
    /// that color cannot be read: it must not stop the user from making a note.
    fn newest_color(&self) -> Result<Option<PaperColor>, Self::Error>;

    /// Saves the change and its log entry in one transaction.
    fn save(&mut self, change: &Change, entry: &LogEntry) -> Result<(), Self::Error>;
}
