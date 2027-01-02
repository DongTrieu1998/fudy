//! The note commands of the webview: one per operation, so that a window can be granted exactly
//! what it needs. Note layers may only edit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use fudy_core::{
    Actor, Command, CommandContext, CommandError, Core, Event, LayoutChange, NewNote, NoteEdit,
    NoteId, NoteList, NoteState, Outcome, PlacedNote, SessionId,
};
use fudy_store::{Store, StoreError};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use uuid::Uuid;

use crate::data::SystemEnvironment;
use crate::layers::Layers;
use crate::logs;

pub type Notes = Core<Store, SystemEnvironment>;

/// How often `close` looks again.
const CLOSE_PAUSE: Duration = Duration::from_millis(5);

/// The database, open until `close`. The session id is made here, once per process: the webview
/// has no say in who it is.
pub struct Database {
    core: Arc<Mutex<Option<Notes>>>,
    closing: AtomicBool,
    session: SessionId,
}

impl Database {
    pub fn new(core: Notes) -> Self {
        Self {
            core: Arc::new(Mutex::new(Some(core))),
            closing: AtomicBool::new(false),
            session: SessionId(Uuid::new_v4().to_string()),
        }
    }

    /// Runs the work away from the UI thread and the async workers, one at a time.
    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Notes) -> Result<T, CommandFailure> + Send + 'static,
    ) -> impl Future<Output = Result<T, CommandFailure>> {
        // Cloned and spawned now, not at the first poll: `close` waits for every clone.
        let core = Arc::clone(&self.core);
        let task = tauri::async_runtime::spawn_blocking(move || {
            // A poisoned lock is safe to use: an unfinished transaction is rolled back.
            match core.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
                Some(core) => work(core),
                None => Err(CommandFailure::new("app.closing")),
            }
        });
        async {
            task.await.unwrap_or_else(|_| {
                // Not the error itself: it quotes the panic message, which may quote a note.
                logs::error("command.task", &"a background task failed");
                Err(CommandFailure::new("command.task"))
            })
        }
    }

    /// Closes the database once the work accepted so far is done, so that everything is in
    /// `fudy.db`. At the limit it closes with work still waiting, and returns false only if the
    /// database was in use even then. Only the first call does anything: quitting asks twice, and
    /// must not wait twice.
    pub fn close(&self, limit: Duration) -> bool {
        if self.closing.swap(true, Ordering::SeqCst) {
            return true;
        }
        let deadline = Instant::now() + limit;
        loop {
            let late = Instant::now() >= deadline;
            // Never `lock`: work that hangs must not keep the app from ending.
            let guard = match self.core.try_lock() {
                Ok(guard) => Some(guard),
                Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) => None,
            };
            if let Some(mut core) = guard
                && (late || Arc::strong_count(&self.core) == 1)
            {
                // Dropping it makes SQLite copy its log into the database and delete the log.
                core.take();
                return true;
            }
            if late {
                return false;
            }
            thread::sleep(CLOSE_PAUSE);
        }
    }

    /// Like [`Self::run`], for work that starts in Rust: nobody waits for an answer.
    pub fn spawn(&self, work: impl FnOnce(&mut Notes, SessionId) + Send + 'static) {
        let core = Arc::clone(&self.core);
        let session = self.session.clone();
        tauri::async_runtime::spawn_blocking(move || {
            // Nothing is left to do once the database is closed: the app is ending.
            if let Some(core) = core.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
                work(core, session);
            }
        });
    }

    async fn write<R: Runtime>(
        &self,
        app: AppHandle<R>,
        command: Command,
        expected_rev: Option<u64>,
    ) -> Result<PlacedNote, CommandFailure> {
        let session = self.session.clone();
        self.run(move |core| {
            let outcome = execute(core, session, command, expected_rev).map_err(refused)?;
            // Still under the lock, so that events arrive in the order of the writes.
            if let Some(event) = &outcome.event {
                announce(&app, event);
            }
            Ok(outcome.note)
        })
        .await
    }
}

/// Why a command was not carried out, as the webview gets it. No `Debug`: it would print a note.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CommandFailure {
    code: String,
    /// The field that is invalid.
    field: Option<String>,
    /// The note as it is now, after a conflict.
    current: Option<Box<PlacedNote>>,
}

impl CommandFailure {
    fn new(code: &str) -> Self {
        Self {
            code: code.to_owned(),
            field: None,
            current: None,
        }
    }
}

impl From<CommandError<StoreError>> for CommandFailure {
    fn from(error: CommandError<StoreError>) -> Self {
        let mut failure = Self::new(error.code());
        match error {
            CommandError::Invalid(field) => failure.field = Some(field.to_owned()),
            CommandError::Conflict { current } => failure.current = Some(current),
            _ => {}
        }
        failure
    }
}

/// Logs what went wrong with the database. The rest is the caller's doing.
fn refused(error: CommandError<StoreError>) -> CommandFailure {
    if let CommandError::Store(cause) = &error {
        logs::error(cause.code(), cause);
    }
    error.into()
}

/// Whatever comes from the webview is the user's doing.
pub fn execute(
    core: &mut Notes,
    session_id: SessionId,
    command: Command,
    expected_rev: Option<u64>,
) -> Result<Outcome, CommandError<StoreError>> {
    let context = CommandContext {
        actor: Actor::User,
        session_id,
        expected_rev,
    };
    core.execute(&context, command)
}

/// Tauri does not allow a `.` in the name of an event.
fn event_name(event: &Event) -> String {
    event.name().replace('.', ":")
}

/// Tells the windows what changed. Runs under the database lock, so no window is called.
pub fn announce<R: Runtime>(app: &AppHandle<R>, event: &Event) {
    // The layers keep a copy of their notes, which a rebuilt page loads. Tests have none.
    if let Event::NoteChanged(placed) = event
        && let Some(layers) = app.try_state::<Layers>()
    {
        layers.note_changed(placed);
    }
    let name = event_name(event);
    let sent = match event {
        Event::NoteChanged(placed) => app.emit(&name, placed),
        Event::NoteLayout(layout) => app.emit(&name, layout),
    };
    // The data is saved, so the command still succeeds.
    if let Err(error) = sent {
        logs::error("event.emit", &error);
    }
}

#[tauri::command]
pub async fn list_notes(
    database: State<'_, Database>,
    state: NoteState,
) -> Result<NoteList, CommandFailure> {
    database
        .run(move |core| {
            let list = core
                .notes(state)
                .map_err(|error| refused(CommandError::Store(error)))?;
            if list.unreadable > 0 {
                let detail = format!("{} notes could not be read", list.unreadable);
                logs::error("store.corrupt", &detail);
            }
            Ok(list)
        })
        .await
}

#[tauri::command]
pub async fn create_note<R: Runtime>(
    app: AppHandle<R>,
    database: State<'_, Database>,
    note: NewNote,
) -> Result<PlacedNote, CommandFailure> {
    database.write(app, Command::Create(note), None).await
}

#[tauri::command]
pub async fn edit_note<R: Runtime>(
    app: AppHandle<R>,
    database: State<'_, Database>,
    id: NoteId,
    change: NoteEdit,
    expected_rev: Option<u64>,
) -> Result<PlacedNote, CommandFailure> {
    let command = Command::Edit { id, change };
    database.write(app, command, expected_rev).await
}

#[tauri::command]
pub async fn change_note_layout<R: Runtime>(
    app: AppHandle<R>,
    database: State<'_, Database>,
    id: NoteId,
    change: LayoutChange,
) -> Result<PlacedNote, CommandFailure> {
    let command = Command::ChangeLayout { id, change };
    database.write(app, command, None).await
}

#[tauri::command]
pub async fn take_down_note<R: Runtime>(
    app: AppHandle<R>,
    database: State<'_, Database>,
    id: NoteId,
) -> Result<PlacedNote, CommandFailure> {
    database.write(app, Command::TakeDown { id }, None).await
}

#[tauri::command]
pub async fn put_up_note<R: Runtime>(
    app: AppHandle<R>,
    database: State<'_, Database>,
    id: NoteId,
) -> Result<PlacedNote, CommandFailure> {
    database.write(app, Command::PutUp { id }, None).await
}

#[tauri::command]
pub async fn trash_note<R: Runtime>(
    app: AppHandle<R>,
    database: State<'_, Database>,
    id: NoteId,
) -> Result<PlacedNote, CommandFailure> {
    database.write(app, Command::Trash { id }, None).await
}

#[tauri::command]
pub async fn restore_note<R: Runtime>(
    app: AppHandle<R>,
    database: State<'_, Database>,
    id: NoteId,
) -> Result<PlacedNote, CommandFailure> {
    database.write(app, Command::Restore { id }, None).await
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc;

    use fudy_core::{Layout, NoteLayout, PaperColor};
    use uuid::Uuid;

    use super::*;
    use crate::data;

    fn run(core: &mut Notes, command: Command, expected_rev: Option<u64>) -> Outcome {
        execute(core, SessionId("session".into()), command, expected_rev).unwrap()
    }

    fn create(core: &mut Notes) -> PlacedNote {
        let note = NewNote {
            title: "Đi chợ".into(),
            body: "rau".into(),
            color: PaperColor::Sage,
            layout: Layout::default(),
        };
        run(core, Command::Create(note), None).note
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

    fn open(folder: &Path) -> Notes {
        data::open(folder).unwrap()
    }

    const LONG: Duration = Duration::from_secs(60);
    const SHORT: Duration = Duration::from_millis(20);

    fn live_notes(folder: &Path) -> usize {
        open(folder).notes(NoteState::Live).unwrap().notes.len()
    }

    /// Accepts work that creates a note.
    fn accept_create(database: &Database) -> impl Future<Output = Result<(), CommandFailure>> {
        database.run(|core| {
            create(core);
            Ok(())
        })
    }

    #[test]
    fn closing_leaves_everything_in_the_database_file() {
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join("fudy.db-wal");
        let database = Database::new(open(folder.path()));
        assert!(tauri::async_runtime::block_on(accept_create(&database)).is_ok());
        assert!(log.exists());

        assert!(database.close(LONG));

        assert!(!log.exists());
        assert_eq!(live_notes(folder.path()), 1);
    }

    #[test]
    fn a_command_after_closing_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let database = Database::new(open(folder.path()));
        assert!(database.close(LONG));

        let refused = tauri::async_runtime::block_on(accept_create(&database));

        assert_eq!(refused.err().unwrap().code, "app.closing");
        assert_eq!(live_notes(folder.path()), 0);
    }

    #[test]
    fn closing_waits_for_the_work_accepted_before() {
        let folder = tempfile::tempdir().unwrap();
        let database = Database::new(open(folder.path()));
        let (release, held) = mpsc::channel::<()>();
        let slow = database.run(move |core| {
            held.recv().unwrap();
            create(core);
            Ok(())
        });
        // Accepted too, but most likely still waiting for its turn.
        let queued = accept_create(&database);

        thread::scope(|scope| {
            let closing = scope.spawn(|| database.close(LONG));
            // Long enough for a close that does not wait to be over.
            thread::sleep(Duration::from_millis(50));
            assert!(!closing.is_finished());
            release.send(()).unwrap();
            assert!(closing.join().unwrap());
        });

        assert!(tauri::async_runtime::block_on(slow).is_ok());
        assert!(tauri::async_runtime::block_on(queued).is_ok());
        assert_eq!(live_notes(folder.path()), 2);
    }

    #[test]
    fn closing_gives_up_while_the_database_is_in_use() {
        let folder = tempfile::tempdir().unwrap();
        let database = Database::new(open(folder.path()));
        let (started, has_started) = mpsc::channel();
        let (release, held) = mpsc::channel::<()>();
        let stuck = database.run(move |core| {
            create(core);
            started.send(()).unwrap();
            held.recv().unwrap();
            Ok(())
        });
        has_started.recv().unwrap();

        assert!(!database.close(SHORT));
        // It has given up, so a second request does not wait again.
        assert!(database.close(LONG));

        release.send(()).unwrap();
        assert!(tauri::async_runtime::block_on(stuck).is_ok());
        let read = database.run(|core| {
            let list = core.notes(NoteState::Live);
            list.map(|list| list.notes.len())
                .map_err(|error| refused(CommandError::Store(error)))
        });
        assert_eq!(tauri::async_runtime::block_on(read).ok(), Some(1));
    }

    #[test]
    fn at_the_limit_closing_does_not_wait_for_work_that_has_not_begun() {
        let folder = tempfile::tempdir().unwrap();
        let database = Database::new(open(folder.path()));
        // What every accepted command holds.
        let _waiting = Arc::clone(&database.core);

        assert!(database.close(SHORT));

        let refused = tauri::async_runtime::block_on(accept_create(&database));
        assert_eq!(refused.err().unwrap().code, "app.closing");
    }

    #[test]
    fn a_note_that_was_created_and_edited_is_there_after_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let mut core = open(folder.path());
        let id = create(&mut core).note.id;
        let edited = run(&mut core, edit(id, "cá"), Some(1)).note;
        drop(core);

        let list = open(folder.path()).notes(NoteState::Live).unwrap();
        assert_eq!(list.notes, [edited]);
        assert_eq!(list.notes[0].note.body, "cá");
    }

    #[test]
    fn a_conflict_carries_the_note_as_it_is_now() {
        let folder = tempfile::tempdir().unwrap();
        let mut core = open(folder.path());
        let id = create(&mut core).note.id;
        let now = run(&mut core, edit(id, "cá"), None).note;

        let session = SessionId("session".into());
        let error = execute(&mut core, session, edit(id, "thịt"), Some(1)).unwrap_err();
        let failure = CommandFailure::from(error);

        assert_eq!(failure.code, "note.conflict");
        assert_eq!(failure.current, Some(Box::new(now)));
        assert_eq!(failure.field, None);
    }

    #[test]
    fn an_invalid_value_names_its_field() {
        let failure = CommandFailure::from(CommandError::Invalid("title"));
        assert_eq!(failure.code, "note.invalid");
        assert_eq!(failure.field.as_deref(), Some("title"));
        assert!(failure.current.is_none());
    }

    #[test]
    fn every_event_has_a_name_that_tauri_accepts() {
        let folder = tempfile::tempdir().unwrap();
        let placed = create(&mut open(folder.path()));
        let layout = NoteLayout {
            id: NoteId(Uuid::nil()),
            layout: Layout::default(),
        };
        let app = tauri::test::mock_app();
        for (event, name) in [
            (Event::NoteChanged(placed), "note:changed"),
            (Event::NoteLayout(layout), "note:layout"),
        ] {
            assert_eq!(event_name(&event), name);
            app.emit(&event_name(&event), ()).unwrap();
        }
    }
}
