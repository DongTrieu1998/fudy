//! What a note is. The serde names are stored and reach TypeScript, so they never change.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// docs/04, "Bố cục".
const DEFAULT_WIDTH: i32 = 236;

/// A UUIDv7, so ids never clash between machines and sort by creation time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct NoteId(#[cfg_attr(feature = "typescript", ts(type = "string"))] pub Uuid);

impl fmt::Display for NoteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for NoteId {
    type Err = uuid::Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Uuid::try_parse(text).map(Self)
    }
}

/// A new value needs a schema migration even if no table changes, so that an older app says
/// `store.too_new` instead of failing to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum PaperColor {
    Cream,
    Peach,
    Sage,
    Powder,
    Ivory,
}

impl PaperColor {
    /// The color after this one in the order that new notes take (docs/04, "Màu giấy").
    pub fn next(self) -> Self {
        match self {
            Self::Cream => Self::Peach,
            Self::Peach => Self::Sage,
            Self::Sage => Self::Powder,
            Self::Powder => Self::Ivory,
            Self::Ivory => Self::Cream,
        }
    }
}

/// A new value needs a schema migration even if no table changes, so that an older app says
/// `store.too_new` instead of failing to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum NoteState {
    Live,
    Archived,
    Trashed,
}

/// Times are UTC milliseconds.
///
/// A field added later needs `#[serde(default)]`: old change log rows hold this JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Note {
    pub id: NoteId,
    pub title: String,
    pub body: String,
    pub color: PaperColor,
    pub state: NoteState,
    pub is_private: bool,
    pub rev: u64,
    pub created_at: i64,
    pub updated_at: i64,
    pub trashed_at: Option<i64>,
}

/// Logical pixels from the top left of that monitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Position {
    pub monitor_key: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum Height {
    Auto,
    Fixed(i32),
}

/// Logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Size {
    pub width: i32,
    pub height: Height,
}

/// How a note sits on this machine.
///
/// A field added later needs `#[serde(default)]`: old change log rows hold this JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Layout {
    pub on_screen: bool,
    pub position: Position,
    pub size: Size,
    pub pinned: bool,
    pub collapsed: bool,
    pub opacity: f64,
    pub z_order: i32,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            on_screen: false,
            position: Position {
                monitor_key: String::new(),
                x: 0,
                y: 0,
            },
            size: Size {
                width: DEFAULT_WIDTH,
                height: Height::Auto,
            },
            pinned: true,
            collapsed: false,
            opacity: 1.0,
            z_order: 0,
        }
    }
}

/// Two structs because the layout belongs to this machine and will not sync.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct PlacedNote {
    pub note: Note,
    pub layout: Layout,
}
