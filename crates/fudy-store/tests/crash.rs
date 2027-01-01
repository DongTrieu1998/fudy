//! Kills a process while it writes, again and again, and checks that nothing it was told was
//! saved got lost.
//!
//! This proves that a killed process loses nothing. It does not cover power loss: what the
//! operating system had not yet put on disk survives a kill.

#![allow(clippy::unwrap_used)]

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command as Process, Stdio};
use std::time::{Duration, Instant};

use fudy_core::{
    Actor, Command, CommandContext, Core, Environment, Height, Layout, NewNote, NoteEdit, NoteId,
    NoteState, Outcome, PaperColor, Position, SessionId, Size,
};
use fudy_store::Store;
use rusqlite::Connection;

const DATABASE: &str = "FUDY_CRASH_DB";
const ROUND: &str = "FUDY_CRASH_ROUND";
const ROUNDS: u64 = 20;
/// SQLite copies the log back into the database once it holds this many pages.
const CHECKPOINT_FRAMES: u64 = 1_000;

/// Different in every round, so that ids never repeat on the shared database.
struct Counter {
    round: u64,
    calls: Cell<u64>,
}

impl Environment for Counter {
    fn now(&self) -> i64 {
        (self.round * 1_000_000 + self.calls.get()).cast_signed()
    }

    fn random(&self) -> [u8; 10] {
        self.calls.set(self.calls.get() + 1);
        let mut bytes = [0; 10];
        bytes[2..].copy_from_slice(&self.calls.get().to_be_bytes());
        bytes
    }
}

/// Long enough that the later rounds pass the automatic checkpoint.
fn body(rev: u64) -> String {
    format!("rev {rev}\n{}", "chữ ".repeat(10_000))
}

/// Not the default, which is also what a lost row reads as.
fn layout() -> Layout {
    Layout {
        on_screen: true,
        position: Position {
            monitor_key: "DISPLAY1".into(),
            x: 40,
            y: 50,
        },
        size: Size {
            width: 300,
            height: Height::Fixed(200),
        },
        ..Layout::default()
    }
}

/// The process that gets killed. Does nothing unless the test below started it.
#[test]
#[ignore = "run by acknowledged_writes_survive_a_kill"]
fn writer() {
    let Ok(path) = std::env::var(DATABASE) else {
        return;
    };
    let round = std::env::var(ROUND).unwrap().parse().unwrap();
    let environment = Counter {
        round,
        calls: Cell::new(0),
    };
    let mut core = Core::new(Store::open(Path::new(&path)).unwrap(), environment);
    let context = CommandContext {
        actor: Actor::Import,
        session_id: SessionId("crash".into()),
        expected_rev: None,
    };
    let mut output = std::io::stdout();
    // Reports only what `execute` returned. A closed pipe means the parent is gone: stop.
    let mut acknowledge = |outcome: Outcome| {
        let note = outcome.note.note;
        writeln!(output, "ack {} {}", note.id, note.rev)
            .and_then(|()| output.flush())
            .is_ok()
    };
    loop {
        let create = Command::Create(NewNote {
            title: String::new(),
            body: body(1),
            color: PaperColor::Cream,
            layout: layout(),
        });
        let outcome = core.execute(&context, create).unwrap();
        let id = outcome.note.note.id;
        if !acknowledge(outcome) {
            return;
        }
        for rev in 2..=4 {
            let edit = Command::Edit {
                id,
                change: NoteEdit {
                    body: Some(body(rev)),
                    ..Default::default()
                },
            };
            if !acknowledge(core.execute(&context, edit).unwrap()) {
                return;
            }
        }
    }
}

/// Adds the acknowledgement on this line, if it is a whole one, to what was promised.
fn record(line: &str, promised: &mut BTreeMap<NoteId, u64>) -> bool {
    let Some((_, acknowledged)) = line.split_once("ack ") else {
        return false;
    };
    let Some((id, rev)) = acknowledged
        .strip_suffix('\n')
        .and_then(|text| text.split_once(' '))
    else {
        return false;
    };
    promised.insert(id.parse().unwrap(), rev.parse().unwrap());
    true
}

#[test]
fn acknowledged_writes_survive_a_kill() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("fudy.db");
    let mut promised = BTreeMap::new();
    let mut checkpointed = 0;

    for round in 1..=ROUNDS {
        let mut child = Process::new(std::env::current_exe().unwrap())
            .args(["writer", "--exact", "--ignored", "--nocapture"])
            .env(DATABASE, &path)
            .env(ROUND, round.to_string())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        // A different number each round, so the kill lands at different places.
        let mut wanted = 3 * round - 2;
        while wanted > 0 {
            line.clear();
            assert_ne!(
                output.read_line(&mut line).unwrap(),
                0,
                "the writer stopped"
            );
            if record(&line, &mut promised) {
                wanted -= 1;
            }
        }
        // So that kills land at different points inside a write, not right after one. Nothing
        // is synchronised by this wait.
        let delay = Duration::from_micros(round * 487 % 7_000);
        let started = Instant::now();
        while started.elapsed() < delay {
            std::hint::spin_loop();
        }
        child.kill().unwrap();
        child.wait().unwrap();
        loop {
            line.clear();
            if output.read_line(&mut line).unwrap() == 0 {
                break;
            }
            record(&line, &mut promised);
        }
        // Read before anything opens the database again and empties the log.
        let frames = log_frames(&folder.path().join("fudy.db-wal"));
        println!("round {round}: {frames} frames in the log");
        if frames >= CHECKPOINT_FRAMES {
            checkpointed += 1;
        }
        check(&path, &promised);
    }
    assert!(
        checkpointed >= 3,
        "only {checkpointed} rounds reached a checkpoint"
    );
}

/// A 32-byte header, then frames of a 24-byte header and one page each.
fn log_frames(log: &Path) -> u64 {
    let length = std::fs::metadata(log).map_or(0, |metadata| metadata.len());
    length.saturating_sub(32) / (24 + 4096)
}

fn check(path: &Path, promised: &BTreeMap<NoteId, u64>) {
    let core = Core::new(
        Store::open(path).unwrap(),
        Counter {
            round: 0,
            calls: Cell::new(0),
        },
    );
    let connection = Connection::open(path).unwrap();
    let integrity: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let mut references = connection.prepare("PRAGMA foreign_key_check").unwrap();
    assert!(!references.exists([]).unwrap(), "broken references");

    for (&id, &rev) in promised {
        // Unwraps to nothing when an acknowledged note is gone.
        let note = core.note(id).unwrap().unwrap().note;
        assert!(note.rev >= rev, "{id}: {} < {rev}", note.rev);
    }
    // Also the notes whose last write was not acknowledged: whole, and with their log.
    let listed = core.notes(NoteState::Live).unwrap();
    assert_eq!(listed.unreadable, 0);
    for placed in listed.notes {
        let note = placed.note;
        assert_eq!(placed.layout, layout(), "{}", note.id);
        assert!(note.body == body(note.rev), "{}: torn body", note.id);
        let logged: i64 = connection
            .query_row(
                "SELECT count(*) FROM change_log WHERE note_id = ?1",
                [note.id.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(logged.cast_unsigned(), note.rev, "{}", note.id);
    }
}
