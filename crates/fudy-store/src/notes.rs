//! Notes, their layout on this machine and the change log.

use fudy_core::{
    Actor, Change, Height, Layout, LogEntry, Note, NoteId, NoteList, NoteState, NoteStore,
    PaperColor, PlacedNote, Position, Size,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, named_params, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Store, StoreError};

/// Fudy stays in the tray for weeks: without a limit, one log row would reach back to the first
/// edit of the session.
const JOIN_WINDOW_MS: i64 = 60 * 60 * 1000;

const SELECT: &str = "SELECT n.id, n.title, n.body, n.color, n.state, n.is_private, n.rev,
    n.created_at, n.updated_at, n.trashed_at, l.on_screen, l.monitor_key, l.x, l.y, l.width,
    l.height, l.pinned, l.collapsed, l.opacity, l.z_order
    FROM notes n LEFT JOIN note_layout l ON l.note_id = n.id
    WHERE n.deleted_at IS NULL";

impl NoteStore for Store {
    type Error = StoreError;

    fn find(&self, id: NoteId) -> Result<Option<PlacedNote>, StoreError> {
        let sql = format!("{SELECT} AND n.id = ?1");
        let mut statement = self.connection.prepare(&sql)?;
        let mut rows = statement.query([id.to_string()])?;
        rows.next()?.map(placed_note).transpose()
    }

    fn list(&self, state: NoteState) -> Result<NoteList, StoreError> {
        let sql = format!("{SELECT} AND n.state = ?1 ORDER BY n.id");
        let mut statement = self.connection.prepare(&sql)?;
        let mut rows = statement.query([text(&state)?])?;
        let mut list = NoteList::default();
        while let Some(row) = rows.next()? {
            match placed_note(row) {
                Ok(note) => list.notes.push(note),
                Err(error) if is_about_the_row(&error) => list.unreadable += 1,
                Err(error) => return Err(error),
            }
        }
        Ok(list)
    }

    fn newest_color(&self) -> Result<Option<PaperColor>, StoreError> {
        let color: Option<String> = self
            .connection
            .query_row(
                "SELECT color FROM notes ORDER BY row_id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        // A color that cannot be read is no color: it must not stop a new note.
        Ok(color.and_then(|text| parse(text, "color").ok()))
    }

    fn save(&mut self, change: &Change, entry: &LogEntry) -> Result<(), StoreError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let before = match *change {
            Change::Created(placed) => {
                insert_note(&transaction, &placed.note)?;
                put_layout(&transaction, placed.note.id, &placed.layout)?;
                None
            }
            Change::Note { before, after } => {
                update_note(&transaction, before.rev, after)?;
                Some(json(before)?)
            }
            Change::Layout { id, before, after } => {
                put_layout(&transaction, id, after)?;
                Some(json(before)?)
            }
        };
        log(&transaction, change.note_id(), entry, before)?;
        transaction.commit()?;
        Ok(())
    }
}

/// Whether only the values of that one row are at fault, so the others can still be read.
fn is_about_the_row(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::Corrupt { .. }
            | StoreError::Database(
                rusqlite::Error::InvalidColumnType(..)
                    | rusqlite::Error::FromSqlConversionFailure(..)
                    | rusqlite::Error::IntegralValueOutOfRange(..)
                    | rusqlite::Error::Utf8Error(..)
            )
    )
}

fn placed_note(row: &Row) -> Result<PlacedNote, StoreError> {
    let id: String = row.get("id")?;
    let rev: i64 = row.get("rev")?;
    let note = Note {
        id: id
            .parse()
            .map_err(|_| StoreError::Corrupt { column: "id" })?,
        title: row.get("title")?,
        body: row.get("body")?,
        color: parse(row.get("color")?, "color")?,
        state: parse(row.get("state")?, "state")?,
        is_private: row.get("is_private")?,
        rev: u64::try_from(rev).map_err(|_| StoreError::Corrupt { column: "rev" })?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        trashed_at: row.get("trashed_at")?,
    };
    // A note without a layout, as one from another machine would be, is still a note.
    let layout = match row.get::<_, Option<bool>>("on_screen")? {
        None => Layout::default(),
        Some(on_screen) => Layout {
            on_screen,
            position: Position {
                monitor_key: row.get("monitor_key")?,
                x: row.get("x")?,
                y: row.get("y")?,
            },
            size: Size {
                width: row.get("width")?,
                height: row
                    .get::<_, Option<i32>>("height")?
                    .map_or(Height::Auto, Height::Fixed),
            },
            pinned: row.get("pinned")?,
            collapsed: row.get("collapsed")?,
            opacity: row.get("opacity")?,
            z_order: row.get("z_order")?,
        },
    };
    Ok(PlacedNote { note, layout })
}

/// The serde name of an enum value, which is also how it is stored.
fn text(value: &impl Serialize) -> Result<String, StoreError> {
    match serde_json::to_value(value).map_err(unwritable)? {
        Value::String(text) => Ok(text),
        _ => Err(rusqlite::Error::ToSqlConversionFailure("not stored as text".into()).into()),
    }
}

fn parse<T: DeserializeOwned>(text: String, column: &'static str) -> Result<T, StoreError> {
    // The serde error quotes the value, so it is dropped.
    serde_json::from_value(Value::String(text)).map_err(|_| StoreError::Corrupt { column })
}

fn json(value: &impl Serialize) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(unwritable)
}

fn unwritable(error: serde_json::Error) -> StoreError {
    rusqlite::Error::ToSqlConversionFailure(Box::new(error)).into()
}

fn insert_note(connection: &Connection, note: &Note) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO notes (id, title, body, color, state, is_private, rev, created_at,
             updated_at, trashed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            note.id.to_string(),
            note.title,
            note.body,
            text(&note.color)?,
            text(&note.state)?,
            note.is_private,
            note.rev.cast_signed(),
            note.created_at,
            note.updated_at,
            note.trashed_at,
        ],
    )?;
    Ok(())
}

// created_at and the id never change.
fn update_note(connection: &Connection, old_rev: u64, note: &Note) -> Result<(), StoreError> {
    let changed = connection.execute(
        "UPDATE notes SET title = :title, body = :body, color = :color, state = :state,
             is_private = :is_private, rev = :rev, updated_at = :updated_at,
             trashed_at = :trashed_at
         WHERE id = :id AND rev = :old_rev AND deleted_at IS NULL",
        named_params! {
            ":id": note.id.to_string(),
            ":old_rev": old_rev.cast_signed(),
            ":title": note.title,
            ":body": note.body,
            ":color": text(&note.color)?,
            ":state": text(&note.state)?,
            ":is_private": note.is_private,
            ":rev": note.rev.cast_signed(),
            ":updated_at": note.updated_at,
            ":trashed_at": note.trashed_at,
        },
    )?;
    if changed == 0 {
        return Err(StoreError::Stale);
    }
    Ok(())
}

fn put_layout(connection: &Connection, id: NoteId, layout: &Layout) -> Result<(), StoreError> {
    let height = match layout.size.height {
        Height::Auto => None,
        Height::Fixed(height) => Some(height),
    };
    connection.execute(
        "INSERT INTO note_layout (note_id, on_screen, x, y, width, height, monitor_key, pinned,
             collapsed, opacity, z_order)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT (note_id) DO UPDATE SET on_screen = excluded.on_screen, x = excluded.x,
             y = excluded.y, width = excluded.width, height = excluded.height,
             monitor_key = excluded.monitor_key, pinned = excluded.pinned,
             collapsed = excluded.collapsed, opacity = excluded.opacity,
             z_order = excluded.z_order",
        params![
            id.to_string(),
            layout.on_screen,
            layout.position.x,
            layout.position.y,
            layout.size.width,
            height,
            layout.position.monitor_key,
            layout.pinned,
            layout.collapsed,
            layout.opacity,
            layout.z_order,
        ],
    )?;
    Ok(())
}

fn log(
    connection: &Connection,
    id: NoteId,
    entry: &LogEntry,
    before: Option<String>,
) -> Result<(), StoreError> {
    let actor = match &entry.actor {
        Actor::User => "user".to_owned(),
        Actor::Mcp => "mcp".to_owned(),
        Actor::Plugin(plugin) => format!("plugin:{plugin}"),
        Actor::Import => "import".to_owned(),
    };
    let session = &entry.session_id.0;
    let operation = entry.operation.as_str();
    if entry.joins_previous {
        let joins: Option<bool> = connection
            .query_row(
                "SELECT actor = ?2 AND session_id = ?3 AND operation = ?4
                     AND ?5 - at >= 0 AND ?5 - at < ?6
                 FROM change_log WHERE note_id = ?1 ORDER BY id DESC LIMIT 1",
                params![
                    id.to_string(),
                    actor,
                    session,
                    operation,
                    entry.at,
                    JOIN_WINDOW_MS
                ],
                |row| row.get(0),
            )
            .optional()?;
        // The older row stays: its `before` is where an undo goes back to.
        if joins == Some(true) {
            return Ok(());
        }
    }
    connection.execute(
        "INSERT INTO change_log (note_id, actor, session_id, operation, before, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id.to_string(), actor, session, operation, before, entry.at],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use fudy_core::{
        Command, CommandContext, Core, Environment, LayoutChange, NewNote, NoteEdit, Outcome,
        PaperColor, SessionId,
    };
    use tempfile::TempDir;

    use super::*;

    struct Fixed(i64);

    impl Environment for Fixed {
        fn now(&self) -> i64 {
            self.0
        }

        fn random(&self) -> [u8; 10] {
            [7; 10]
        }
    }

    fn database() -> (TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("fudy.db");
        (folder, path)
    }

    /// Opens the database anew, as after a restart.
    fn core(path: &Path) -> Core<Store, Fixed> {
        core_at(path, 1_000)
    }

    fn core_at(path: &Path, now: i64) -> Core<Store, Fixed> {
        Core::new(Store::open(path).unwrap(), Fixed(now))
    }

    fn run_as(path: &Path, actor: Actor, command: Command) -> Outcome {
        run_at(path, 1_000, actor, command)
    }

    fn run_at(path: &Path, now: i64, actor: Actor, command: Command) -> Outcome {
        let context = CommandContext {
            actor,
            session_id: SessionId("session".into()),
            expected_rev: None,
        };
        core_at(path, now).execute(&context, command).unwrap()
    }

    fn run(path: &Path, command: Command) -> Outcome {
        run_as(path, Actor::User, command)
    }

    fn create(path: &Path) -> PlacedNote {
        let command = Command::Create(NewNote {
            title: "Đi chợ 🛒".into(),
            body: "rau\n- [ ] cá".into(),
            color: PaperColor::Powder,
            layout: Layout {
                on_screen: true,
                position: Position {
                    monitor_key: "DISPLAY1".into(),
                    x: -40,
                    y: 25,
                },
                size: Size {
                    width: 300,
                    height: Height::Fixed(200),
                },
                pinned: false,
                collapsed: true,
                opacity: 0.5,
                z_order: 4,
            },
        });
        run(path, command).note
    }

    fn edit(id: NoteId, body: &str) -> Command {
        Command::Edit {
            id,
            change: NoteEdit {
                body: Some(body.into()),
                ..Default::default()
            },
        }
    }

    fn move_to(id: NoteId, z_order: i32) -> Command {
        Command::ChangeLayout {
            id,
            change: LayoutChange {
                z_order: Some(z_order),
                ..Default::default()
            },
        }
    }

    /// `actor operation before` of every log row.
    fn rows(path: &Path) -> Vec<(String, String, Option<String>)> {
        let connection = Connection::open(path).unwrap();
        let mut statement = connection
            .prepare("SELECT actor, operation, before FROM change_log ORDER BY id")
            .unwrap();
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn sql(path: &Path, sql: &str) {
        Connection::open(path).unwrap().execute_batch(sql).unwrap();
    }

    fn found(path: &Path, id: NoteId) -> Option<PlacedNote> {
        core(path).note(id).unwrap()
    }

    /// Every note of that state, all of which must be readable.
    fn listed(path: &Path, state: NoteState) -> Vec<PlacedNote> {
        let list = core(path).notes(state).unwrap();
        assert_eq!(list.unreadable, 0);
        list.notes
    }

    #[test]
    fn every_field_survives_reopening_after_every_command() {
        let (_folder, path) = database();
        let created = create(&path);
        let id = created.note.id;
        assert_eq!(found(&path, id), Some(created.clone()));

        let commands = [
            Command::Edit {
                id,
                change: NoteEdit {
                    title: Some("Tiêu đề mới".into()),
                    body: Some("nội dung mới".into()),
                    color: Some(PaperColor::Ivory),
                },
            },
            Command::ChangeLayout {
                id,
                change: LayoutChange {
                    position: Some(Position {
                        monitor_key: "DISPLAY2".into(),
                        x: 7,
                        y: 8,
                    }),
                    size: Some(Size {
                        width: 180,
                        height: Height::Auto,
                    }),
                    pinned: Some(true),
                    collapsed: Some(false),
                    opacity: Some(0.35),
                    z_order: Some(-2),
                },
            },
            // F-NOTE-10/A1
            Command::TakeDown { id },
            Command::PutUp { id },
            // F-DATA-02/A2: the note is still there to restore after the app closed.
            Command::Trash { id },
            Command::Restore { id },
        ];
        let mut last = created;
        for command in commands {
            last = run(&path, command).note;
            assert_eq!(found(&path, id), Some(last.clone()));
            assert_eq!(listed(&path, last.note.state), [last.clone()]);
        }
        assert_eq!(last.note.rev, 4);
    }

    #[test]
    fn notes_are_listed_by_state_in_the_order_of_their_ids() {
        let (_folder, path) = database();
        let first = create(&path).note.id;
        // Same time, other random bytes: the fixed environment cannot make a second id.
        sql(
            &path,
            "INSERT INTO notes (id, title, body, color, state, is_private, rev, created_at,
                 updated_at)
             VALUES ('00000000-0000-7000-8000-000000000000', '', '', 'cream', 'live', 0, 1, 0, 0)",
        );
        let ids: Vec<_> = listed(&path, NoteState::Live)
            .iter()
            .map(|placed| placed.note.id)
            .collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[1], first);
        assert!(listed(&path, NoteState::Trashed).is_empty());
    }

    #[test]
    fn a_change_is_not_saved_without_its_log_row() {
        let (_folder, path) = database();
        let before = create(&path);
        let id = before.note.id;
        sql(
            &path,
            "CREATE TRIGGER no_log BEFORE INSERT ON change_log
             BEGIN SELECT RAISE(ABORT, 'no log'); END",
        );
        let context = CommandContext {
            actor: Actor::Import,
            session_id: SessionId("session".into()),
            expected_rev: None,
        };
        for command in [edit(id, "mất"), move_to(id, 9), Command::Trash { id }] {
            let error = core(&path).execute(&context, command).unwrap_err();
            assert_eq!(error.code(), "store.database");
        }
        assert_eq!(found(&path, id), Some(before));
    }

    #[test]
    fn an_old_version_of_a_note_is_not_written_over_a_newer_one() {
        let (_folder, path) = database();
        let old = create(&path).note;
        let new = run(&path, edit(old.id, "mới")).note.note;
        let entry = LogEntry {
            actor: Actor::User,
            session_id: SessionId("other".into()),
            operation: fudy_core::Operation::Edit,
            at: 2_000,
            joins_previous: false,
        };
        let change = Change::Note {
            before: &old,
            after: &old,
        };

        let error = Store::open(&path)
            .unwrap()
            .save(&change, &entry)
            .unwrap_err();
        assert_eq!(error.code(), "store.stale");
        assert_eq!(found(&path, old.id).unwrap().note, new);
        assert_eq!(rows(&path).len(), 2);
    }

    #[test]
    fn edits_in_a_row_share_one_log_row() {
        let (_folder, path) = database();
        let created = create(&path);
        let id = created.note.id;
        run(&path, edit(id, "một"));
        run(&path, edit(id, "hai"));
        run(&path, move_to(id, 1));
        run(&path, move_to(id, 2));
        run(&path, edit(id, "ba"));
        run_as(&path, Actor::Import, edit(id, "nhập"));
        run(&path, edit(id, "bốn"));

        let rows = rows(&path);
        let seen: Vec<_> = rows
            .iter()
            .map(|(actor, operation, _)| format!("{actor} {operation}"))
            .collect();
        assert_eq!(
            seen,
            [
                "user create",
                "user edit",
                "user layout",
                "user edit",
                "import edit",
                "user edit",
            ]
        );
        assert_eq!(rows[0].2, None);
        let note =
            |row: usize| -> Note { serde_json::from_str(rows[row].2.as_deref().unwrap()).unwrap() };
        // The joined row kept the text from before the first of the two edits.
        assert_eq!(note(1), created.note);
        assert_eq!(note(3).body, "hai");
        assert_eq!(note(5).body, "nhập");
        let layout: Layout = serde_json::from_str(rows[2].2.as_deref().unwrap()).unwrap();
        assert_eq!(layout, created.layout);
    }

    #[test]
    fn a_log_row_takes_no_more_edits_after_an_hour() {
        let (_folder, path) = database();
        let id = create(&path).note.id;
        let first = 2_000;
        let second = first + JOIN_WINDOW_MS;
        for (at, body, expected) in [
            (first, "một", 2),
            (second - 1, "hai", 2),
            (second, "ba", 3),
            // The clock went back.
            (second - 1, "bốn", 4),
        ] {
            run_at(&path, at, Actor::User, edit(id, body));
            assert_eq!(rows(&path).len(), expected, "{body}");
        }
    }

    #[test]
    fn a_deleted_note_is_hidden_and_a_missing_layout_is_the_default() {
        let (_folder, path) = database();
        let created = create(&path);
        let id = created.note.id;

        sql(&path, "DELETE FROM note_layout");
        let expected = PlacedNote {
            note: created.note,
            layout: Layout::default(),
        };
        assert_eq!(found(&path, id), Some(expected.clone()));
        assert_eq!(listed(&path, NoteState::Live), [expected]);

        sql(&path, "UPDATE notes SET deleted_at = 5");
        assert_eq!(found(&path, id), None);
        assert!(listed(&path, NoteState::Live).is_empty());
    }

    #[test]
    fn an_unreadable_note_is_counted_and_the_others_are_listed() {
        let (_folder, path) = database();
        let good = create(&path);
        let row = "INSERT INTO notes (id, title, body, color, state, is_private, rev,
             created_at, updated_at) VALUES";
        for values in [
            // An unknown color, an id that is none and text that is not UTF-8.
            "('00000000-0000-7000-8000-000000000001', '', '', 'bí mật', 'live', 0, 1, 0, 0)",
            "('bí mật', '', '', 'cream', 'live', 0, 1, 0, 0)",
            "('00000000-0000-7000-8000-000000000002', CAST(x'ff' AS TEXT), '', 'cream',
                 'live', 0, 1, 0, 0)",
        ] {
            sql(&path, &format!("{row} {values}"));
        }
        // A position that does not fit in 32 bits.
        sql(
            &path,
            &format!(
                "{row} ('00000000-0000-7000-8000-000000000003', '', '', 'cream', 'live',
                     0, 1, 0, 0);
                 INSERT INTO note_layout VALUES ('00000000-0000-7000-8000-000000000003',
                     1, 3000000000, 0, 236, NULL, '', 1, 0, 1.0, 0)"
            ),
        );

        let list = core(&path).notes(NoteState::Live).unwrap();
        assert_eq!(list.notes, [good]);
        assert_eq!(list.unreadable, 4);
    }

    /// A note made by hand, so that it is the newest row whatever the clock says.
    fn insert_note_row(path: &Path, id: &str, color: &str, state: &str) {
        sql(
            path,
            &format!(
                "INSERT INTO notes (id, title, body, color, state, is_private, rev, created_at,
                     updated_at, trashed_at)
                 VALUES ('{id}', '', '', '{color}', '{state}', 0, 1, 0, 0,
                     iif('{state}' = 'trashed', 0, NULL))"
            ),
        );
    }

    #[test]
    fn the_newest_color_is_the_one_of_the_last_note_in_any_state() {
        // F-NOTE-05/A2
        let (_folder, path) = database();
        assert_eq!(core(&path).next_color().unwrap(), PaperColor::Cream);
        assert_eq!(Store::open(&path).unwrap().newest_color().unwrap(), None);

        create(&path);
        let newest = || Store::open(&path).unwrap().newest_color().unwrap();
        assert_eq!(newest(), Some(PaperColor::Powder));

        // An id that sorts first, and still the newest row.
        insert_note_row(
            &path,
            "00000000-0000-7000-8000-000000000000",
            "sage",
            "live",
        );
        assert_eq!(newest(), Some(PaperColor::Sage));
        assert_eq!(core(&path).next_color().unwrap(), PaperColor::Powder);

        insert_note_row(
            &path,
            "00000000-0000-7000-8000-000000000001",
            "peach",
            "trashed",
        );
        assert_eq!(newest(), Some(PaperColor::Peach));
        assert_eq!(core(&path).next_color().unwrap(), PaperColor::Sage);
    }

    #[test]
    fn a_color_that_cannot_be_read_gives_no_newest_color() {
        let (_folder, path) = database();
        // Opening makes the tables.
        drop(Store::open(&path).unwrap());
        insert_note_row(
            &path,
            "00000000-0000-7000-8000-000000000000",
            "bí mật",
            "live",
        );
        let store = Store::open(&path).unwrap();
        assert_eq!(store.newest_color().unwrap(), None);
        assert_eq!(core(&path).next_color().unwrap(), PaperColor::Cream);
    }

    #[test]
    fn unreadable_text_is_reported_without_the_value() {
        let (_folder, path) = database();
        let id = create(&path).note.id;
        sql(&path, "UPDATE notes SET color = 'bí mật'");
        let error = core(&path).note(id).unwrap_err();
        assert_eq!(error.code(), "store.corrupt");
        let text = format!("{error} {error:?}");
        assert!(text.contains("color"), "{text}");
        assert!(!text.contains("bí mật"), "{text}");
    }
}
