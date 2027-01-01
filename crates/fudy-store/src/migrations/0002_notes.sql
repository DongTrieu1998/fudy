CREATE TABLE notes (
  -- Full-text search will need a key that VACUUM does not renumber.
  row_id INTEGER PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  color TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('live', 'archived', 'trashed')),
  is_private INTEGER NOT NULL CHECK (is_private IN (0, 1)),
  rev INTEGER NOT NULL CHECK (rev >= 1),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  trashed_at INTEGER,
  -- Set when the note is deleted for good; the row stays so that other machines learn of it.
  deleted_at INTEGER,
  CHECK ((state = 'trashed') = (trashed_at IS NOT NULL))
) STRICT;

CREATE TABLE note_layout (
  note_id TEXT PRIMARY KEY NOT NULL REFERENCES notes (id),
  on_screen INTEGER NOT NULL CHECK (on_screen IN (0, 1)),
  x INTEGER NOT NULL,
  y INTEGER NOT NULL,
  width INTEGER NOT NULL,
  -- NULL is automatic.
  height INTEGER,
  monitor_key TEXT NOT NULL,
  pinned INTEGER NOT NULL CHECK (pinned IN (0, 1)),
  collapsed INTEGER NOT NULL CHECK (collapsed IN (0, 1)),
  opacity REAL NOT NULL,
  z_order INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE change_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  note_id TEXT NOT NULL REFERENCES notes (id),
  actor TEXT NOT NULL,
  session_id TEXT NOT NULL,
  operation TEXT NOT NULL,
  before TEXT,
  at INTEGER NOT NULL
) STRICT;

CREATE INDEX change_log_note_id ON change_log (note_id);
