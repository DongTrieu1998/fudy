use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use super::*;

const SECRET: &str = "bí mật trong note";

#[derive(Debug, thiserror::Error)]
#[error("disk full")]
struct Full;

impl ErrorCode for Full {
    fn code(&self) -> &'static str {
        "store.full"
    }
}

#[derive(Default)]
struct Data {
    notes: BTreeMap<NoteId, PlacedNote>,
    /// Ids in the order the notes were created.
    created: Vec<NoteId>,
    log: Vec<LogEntry>,
    full: bool,
}

#[derive(Default, Clone)]
struct Memory(Rc<RefCell<Data>>);

impl NoteStore for Memory {
    type Error = Full;

    fn find(&self, id: NoteId) -> Result<Option<PlacedNote>, Full> {
        Ok(self.0.borrow().notes.get(&id).cloned())
    }

    fn list(&self, state: NoteState) -> Result<NoteList, Full> {
        let data = self.0.borrow();
        let notes = data.notes.values().filter(|n| n.note.state == state);
        Ok(NoteList {
            notes: notes.cloned().collect(),
            unreadable: 0,
        })
    }

    fn newest_color(&self) -> Result<Option<PaperColor>, Full> {
        let data = self.0.borrow();
        let newest = data.created.last().and_then(|id| data.notes.get(id));
        Ok(newest.map(|placed| placed.note.color))
    }

    fn save(&mut self, change: &Change, entry: &LogEntry) -> Result<(), Full> {
        let mut data = self.0.borrow_mut();
        if data.full {
            return Err(Full);
        }
        match *change {
            Change::Created(placed) => {
                data.created.push(placed.note.id);
                data.notes.insert(placed.note.id, placed.clone());
            }
            Change::Note { after, .. } => {
                data.notes.get_mut(&after.id).unwrap().note = after.clone();
            }
            Change::Layout { id, after, .. } => {
                data.notes.get_mut(&id).unwrap().layout = after.clone();
            }
        }
        data.log.push(entry.clone());
        Ok(())
    }
}

#[derive(Clone)]
struct Clock(Rc<Cell<i64>>);

impl Environment for Clock {
    fn now(&self) -> i64 {
        self.0.get()
    }

    fn random(&self) -> [u8; 10] {
        [7; 10]
    }
}

struct Fixture {
    core: Core<Memory, Clock>,
    store: Memory,
    clock: Clock,
}

fn fixture() -> Fixture {
    let store = Memory::default();
    let clock = Clock(Rc::new(Cell::new(1_000)));
    Fixture {
        core: Core::new(store.clone(), clock.clone()),
        store,
        clock,
    }
}

fn context(actor: Actor, expected_rev: Option<u64>) -> CommandContext {
    CommandContext {
        actor,
        session_id: SessionId("session".into()),
        expected_rev,
    }
}

fn user() -> CommandContext {
    context(Actor::User, None)
}

fn create(title: &str, layout: Layout) -> Command {
    Command::Create(NewNote {
        title: title.into(),
        body: SECRET.into(),
        color: PaperColor::Sage,
        layout,
    })
}

fn edit_body(id: NoteId, body: &str) -> Command {
    Command::Edit {
        id,
        change: NoteEdit {
            body: Some(body.into()),
            ..Default::default()
        },
    }
}

fn change(id: NoteId, change: LayoutChange) -> Command {
    Command::ChangeLayout { id, change }
}

impl Fixture {
    fn run(&mut self, command: Command) -> Outcome {
        self.core.execute(&user(), command).unwrap()
    }

    fn note(&mut self) -> PlacedNote {
        self.run(create(SECRET, Layout::default())).note
    }

    fn log_length(&self) -> usize {
        self.store.0.borrow().log.len()
    }
}

#[test]
fn only_the_user_and_import_may_write() {
    let mut f = fixture();
    let id = f.note().note.id;
    for actor in [Actor::Mcp, Actor::Plugin("p".into())] {
        // Permission comes first: the command is also invalid and about a missing note.
        let missing = NoteId(uuid::Uuid::nil());
        for command in [
            create("a\nb", Layout::default()),
            edit_body(id, "x"),
            Command::Trash { id: missing },
        ] {
            let error = f
                .core
                .execute(&context(actor.clone(), Some(9)), command)
                .unwrap_err();
            assert_eq!(error.code(), "permission.denied");
        }
    }
    assert_eq!(f.log_length(), 1);
    f.core
        .execute(&context(Actor::Import, None), edit_body(id, "x"))
        .unwrap();
}

#[test]
fn invalid_data_is_rejected_not_clamped() {
    let mut f = fixture();
    let id = f.note().note.id;
    let missing = NoteId(uuid::Uuid::nil());
    let size = |width, height| LayoutChange {
        size: Some(Size { width, height }),
        ..Default::default()
    };
    let opacity = |opacity| LayoutChange {
        opacity: Some(opacity),
        ..Default::default()
    };
    let title = |title: &str| Command::Edit {
        id,
        change: NoteEdit {
            title: Some(title.into()),
            ..Default::default()
        },
    };
    let created = |edit: fn(&mut Layout)| {
        let mut layout = Layout::default();
        edit(&mut layout);
        create("t", layout)
    };
    let commands = [
        create("a\nb", Layout::default()),
        create("a\rb", Layout::default()),
        created(|l| l.opacity = 0.34),
        created(|l| l.size.width = MIN_WIDTH - 1),
        created(|l| l.size.height = Height::Fixed(MIN_HEIGHT - 1)),
        title("a\n"),
        change(id, opacity(1.01)),
        change(id, opacity(f64::NAN)),
        change(id, size(MIN_WIDTH - 1, Height::Auto)),
        change(id, size(180, Height::Fixed(MIN_HEIGHT - 1))),
        // Validation comes before the search for the note.
        change(missing, opacity(0.0)),
    ];
    for command in commands {
        let error = f.core.execute(&user(), command).unwrap_err();
        assert_eq!(error.code(), "note.invalid");
    }
    assert_eq!(f.log_length(), 1);
    f.run(change(id, opacity(0.35)));
    f.run(change(id, size(MIN_WIDTH, Height::Fixed(MIN_HEIGHT))));
}

#[test]
fn a_missing_note_and_an_old_rev_are_refused() {
    let mut f = fixture();
    let missing = NoteId(uuid::Uuid::nil());
    let error = f
        .core
        .execute(
            &context(Actor::User, Some(1)),
            Command::PutUp { id: missing },
        )
        .unwrap_err();
    assert_eq!(error.code(), "note.not_found");

    let id = f.note().note.id;
    let stale = context(Actor::User, Some(2));
    for command in [
        edit_body(id, "x"),
        change(id, LayoutChange::default()),
        Command::TakeDown { id },
        Command::PutUp { id },
        Command::Trash { id },
        Command::Restore { id },
    ] {
        let error = f.core.execute(&stale, command).unwrap_err();
        assert_eq!(error.code(), "note.conflict");
        assert!(matches!(error, CommandError::Conflict { current } if current.note.rev == 1));
    }
    assert_eq!(f.log_length(), 1);
    f.core
        .execute(&context(Actor::User, Some(1)), edit_body(id, "x"))
        .unwrap();
}

#[test]
fn a_new_note_has_a_v7_id_made_from_the_given_time() {
    let mut f = fixture();
    f.clock.0.set(0x0123_4567_89ab);
    let outcome = f.run(create("Tiêu đề", Layout::default()));
    let note = &outcome.note.note;
    assert_eq!(note.id.0.get_version_num(), 7);
    assert_eq!(
        &note.id.0.as_bytes()[..6],
        &[0x01, 0x23, 0x45, 0x67, 0x89, 0xab]
    );
    assert_eq!(note.rev, 1);
    assert_eq!(note.state, NoteState::Live);
    assert_eq!(note.created_at, 0x0123_4567_89ab);
    assert_eq!(note.updated_at, note.created_at);
    assert_eq!(outcome.event.unwrap().name(), "note.changed");
    assert_eq!(f.core.note(note.id).unwrap(), Some(outcome.note.clone()));
    assert_eq!(f.core.notes(NoteState::Live).unwrap().notes, [outcome.note]);
}

#[test]
fn content_and_state_raise_rev_and_layout_does_not() {
    let mut f = fixture();
    let id = f.note().note.id;

    f.clock.0.set(2_000);
    let pin = LayoutChange {
        pinned: Some(false),
        ..Default::default()
    };
    for command in [
        change(id, pin),
        Command::PutUp { id },
        Command::TakeDown { id },
    ] {
        let outcome = f.run(command);
        assert_eq!(outcome.event.unwrap().name(), "note.layout");
        assert_eq!(outcome.note.note.rev, 1);
        assert_eq!(outcome.note.note.updated_at, 1_000);
    }

    for (rev, command) in [
        (2, edit_body(id, "mới")),
        (3, Command::Trash { id }),
        (4, Command::Restore { id }),
    ] {
        f.clock.0.set(1_000 * rev);
        let outcome = f.run(command);
        assert_eq!(outcome.event.unwrap().name(), "note.changed");
        assert_eq!(outcome.note.note.rev, rev as u64);
        assert_eq!(outcome.note.note.updated_at, 1_000 * rev);
    }
}

#[test]
fn trash_and_restore_leave_the_layout_alone() {
    // F-DATA-02/A1
    let mut f = fixture();
    let mut layout = Layout {
        on_screen: true,
        ..Default::default()
    };
    layout.position.x = 40;
    let before = f.run(create("t", layout)).note;
    let id = before.note.id;

    let trashed = f.run(Command::Trash { id }).note;
    assert_eq!(trashed.note.state, NoteState::Trashed);
    assert_eq!(trashed.note.trashed_at, Some(1_000));
    let restored = f.run(Command::Restore { id }).note;
    assert_eq!(restored.note.state, NoteState::Live);
    assert_eq!(restored.note.trashed_at, None);
    assert_eq!(restored.layout, before.layout);
}

#[test]
fn a_command_that_changes_nothing_writes_nothing() {
    let mut f = fixture();
    let id = f.note().note.id;
    let same = Command::Edit {
        id,
        change: NoteEdit {
            title: Some(SECRET.into()),
            body: Some(SECRET.into()),
            color: Some(PaperColor::Sage),
        },
    };
    for command in [
        same,
        change(id, LayoutChange::default()),
        Command::TakeDown { id },
        Command::Restore { id },
    ] {
        let outcome = f.run(command);
        assert_eq!(outcome.event, None);
        assert_eq!(outcome.note.note.rev, 1);
    }
    assert_eq!(f.log_length(), 1);

    f.run(Command::Trash { id });
    f.clock.0.set(9_000);
    let again = f.run(Command::Trash { id });
    assert_eq!(again.event, None);
    assert_eq!(again.note.note.trashed_at, Some(1_000));
    assert_eq!(f.log_length(), 2);
}

#[test]
fn a_trashed_note_can_still_be_edited() {
    let mut f = fixture();
    let id = f.note().note.id;
    f.run(Command::Trash { id });
    let note = f.run(edit_body(id, "chữ đến muộn")).note.note;
    assert_eq!(note.body, "chữ đến muộn");
    assert_eq!(note.state, NoteState::Trashed);
}

#[test]
fn only_the_users_edits_and_moves_join_the_previous_entry() {
    let mut f = fixture();
    let id = f.note().note.id;
    let moved = LayoutChange {
        z_order: Some(3),
        ..Default::default()
    };
    f.run(edit_body(id, "một"));
    f.run(change(id, moved));
    f.run(Command::PutUp { id });
    f.run(Command::TakeDown { id });
    f.run(Command::Trash { id });
    f.run(Command::Restore { id });
    f.core
        .execute(&context(Actor::Import, None), edit_body(id, "hai"))
        .unwrap();

    let log = &f.store.0.borrow().log;
    let seen: Vec<_> = log
        .iter()
        .map(|e| (e.operation.as_str(), e.joins_previous))
        .collect();
    assert_eq!(
        seen,
        [
            ("create", false),
            ("edit", true),
            ("layout", true),
            ("put_up", false),
            ("take_down", false),
            ("trash", false),
            ("restore", false),
            ("edit", false),
        ]
    );
}

#[test]
fn errors_do_not_show_note_text() {
    let mut f = fixture();
    let id = f.note().note.id;
    let conflict = f
        .core
        .execute(&context(Actor::User, Some(7)), edit_body(id, SECRET))
        .unwrap_err();
    let invalid = f
        .core
        .execute(&user(), create(&format!("{SECRET}\n"), Layout::default()))
        .unwrap_err();
    f.store.0.borrow_mut().full = true;
    let store = f.core.execute(&user(), edit_body(id, "khác")).unwrap_err();
    assert_eq!(store.code(), "store.full");
    for error in [conflict, invalid, store] {
        let text = format!("{error} {error:?} {error:#?}");
        assert!(!text.contains("bí mật"), "{text}");
    }
}

fn assert_json<T>(value: T, json: &str)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_string(&value).unwrap(), json);
    assert_eq!(serde_json::from_str::<T>(json).unwrap(), value);
}

// The database and old change log rows hold these: a change here breaks existing data.
#[test]
fn stored_names_and_json_do_not_change() {
    assert_json(PaperColor::Cream, r#""cream""#);
    assert_json(PaperColor::Peach, r#""peach""#);
    assert_json(PaperColor::Sage, r#""sage""#);
    assert_json(PaperColor::Powder, r#""powder""#);
    assert_json(PaperColor::Ivory, r#""ivory""#);
    assert_json(NoteState::Live, r#""live""#);
    assert_json(NoteState::Archived, r#""archived""#);
    assert_json(NoteState::Trashed, r#""trashed""#);

    let note = Note {
        id: "0192f0c1-0000-7000-8000-000000000001".parse().unwrap(),
        title: "t".into(),
        body: "b".into(),
        color: PaperColor::Cream,
        state: NoteState::Trashed,
        is_private: true,
        rev: 2,
        created_at: 3,
        updated_at: 4,
        trashed_at: Some(5),
    };
    assert_json(
        note,
        concat!(
            r#"{"id":"0192f0c1-0000-7000-8000-000000000001","title":"t","body":"b","#,
            r#""color":"cream","state":"trashed","is_private":true,"rev":2,"#,
            r#""created_at":3,"updated_at":4,"trashed_at":5}"#,
        ),
    );

    let mut layout = Layout::default();
    assert_json(
        layout.clone(),
        concat!(
            r#"{"on_screen":false,"position":{"monitor_key":"","x":0,"y":0},"#,
            r#""size":{"width":236,"height":"auto"},"pinned":true,"collapsed":false,"#,
            r#""opacity":1.0,"z_order":0}"#,
        ),
    );
    layout.size.height = Height::Fixed(200);
    assert_json(
        layout,
        concat!(
            r#"{"on_screen":false,"position":{"monitor_key":"","x":0,"y":0},"#,
            r#""size":{"width":236,"height":{"fixed":200}},"pinned":true,"collapsed":false,"#,
            r#""opacity":1.0,"z_order":0}"#,
        ),
    );
}

#[test]
fn the_colors_go_round_in_the_order_of_the_design() {
    // F-NOTE-05/A2
    let order = [
        PaperColor::Cream,
        PaperColor::Peach,
        PaperColor::Sage,
        PaperColor::Powder,
        PaperColor::Ivory,
    ];
    for (index, color) in order.into_iter().enumerate() {
        assert_eq!(color.next(), order[(index + 1) % order.len()]);
    }
}

impl Fixture {
    /// Creates a note of that color one millisecond after the last call, because the id is made
    /// from the time.
    fn note_of(&mut self, color: PaperColor) -> PlacedNote {
        self.clock.0.set(self.clock.0.get() + 1);
        let new = NewNote {
            title: String::new(),
            body: String::new(),
            color,
            layout: Layout::default(),
        };
        self.run(Command::Create(new)).note
    }
}

#[test]
fn the_first_note_is_cream_and_the_next_follows_the_newest() {
    // F-NOTE-05/A2
    let mut f = fixture();
    assert_eq!(f.core.next_color().unwrap(), PaperColor::Cream);
    f.note_of(PaperColor::Sage);
    assert_eq!(f.core.next_color().unwrap(), PaperColor::Powder);
    f.note_of(PaperColor::Ivory);
    assert_eq!(f.core.next_color().unwrap(), PaperColor::Cream);
}

#[test]
fn trashing_the_newest_note_does_not_repeat_its_color() {
    // F-NOTE-05/A2
    let mut f = fixture();
    f.note_of(PaperColor::Cream);
    let newest = f.note_of(PaperColor::Peach).note.id;
    f.run(Command::Trash { id: newest });
    assert_eq!(f.core.next_color().unwrap(), PaperColor::Sage);
}

#[test]
fn editing_an_older_note_does_not_change_the_next_color() {
    let mut f = fixture();
    let older = f.note_of(PaperColor::Cream).note.id;
    f.note_of(PaperColor::Peach);
    let recolor = Command::Edit {
        id: older,
        change: NoteEdit {
            color: Some(PaperColor::Ivory),
            ..Default::default()
        },
    };
    f.run(recolor);
    assert_eq!(f.core.next_color().unwrap(), PaperColor::Sage);
}
