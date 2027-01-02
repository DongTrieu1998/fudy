//! Fudy's rules. Every change goes through [`Core::execute`], so no way in can skip permission,
//! validation or the change log. No UI, database or OS here (docs/06).

mod command;
mod error;
mod note;

use uuid::Builder;

pub use command::{
    Actor, Change, Command, CommandContext, Environment, ErrorCode, Event, LayoutChange, LogEntry,
    NewNote, NoteEdit, NoteLayout, NoteList, NoteStore, Operation, Outcome, SessionId,
};
pub use error::CommandError;
pub use note::{Height, Layout, Note, NoteId, NoteState, PaperColor, PlacedNote, Position, Size};

const MIN_WIDTH: i32 = 180;
const MIN_HEIGHT: i32 = 96;
const MIN_OPACITY: f64 = 0.35;

pub struct Core<S, E> {
    store: S,
    environment: E,
}

impl<S: NoteStore, E: Environment> Core<S, E> {
    pub fn new(store: S, environment: E) -> Self {
        Self { store, environment }
    }

    pub fn note(&self, id: NoteId) -> Result<Option<PlacedNote>, S::Error> {
        self.store.find(id)
    }

    pub fn notes(&self, state: NoteState) -> Result<NoteList, S::Error> {
        self.store.list(state)
    }

    /// The color for the next new note: the one after the newest note's, so that notes in a row
    /// differ. The newest counts in any state: trashing it must not bring its color back.
    pub fn next_color(&self) -> Result<PaperColor, S::Error> {
        Ok(self
            .store
            .newest_color()?
            .map_or(PaperColor::Cream, PaperColor::next))
    }

    /// Carries out one command. The caller sends the event to the windows.
    pub fn execute(
        &mut self,
        context: &CommandContext,
        command: Command,
    ) -> Result<Outcome, CommandError<S::Error>> {
        // Default deny: MCP and plugins stay out until they have switches of their own.
        if !matches!(context.actor, Actor::User | Actor::Import) {
            return Err(CommandError::PermissionDenied);
        }
        validate(&command).map_err(CommandError::Invalid)?;
        match command {
            Command::Create(new) => self.create(context, new),
            // A trashed note can be edited: an autosave that arrives late must not lose text.
            Command::Edit { id, change } => {
                self.change_note(context, id, Operation::Edit, |note, _| {
                    if let Some(title) = change.title {
                        note.title = title;
                    }
                    if let Some(body) = change.body {
                        note.body = body;
                    }
                    if let Some(color) = change.color {
                        note.color = color;
                    }
                })
            }
            // Trashing twice keeps the first time: the 30 days count from it.
            Command::Trash { id } => {
                self.change_note(context, id, Operation::Trash, |note, now| {
                    if note.state != NoteState::Trashed {
                        note.state = NoteState::Trashed;
                        note.trashed_at = Some(now);
                    }
                })
            }
            Command::Restore { id } => {
                self.change_note(context, id, Operation::Restore, |note, _| {
                    note.state = NoteState::Live;
                    note.trashed_at = None;
                })
            }
            Command::ChangeLayout { id, change } => {
                self.change_layout(context, id, Operation::Layout, |layout| {
                    if let Some(position) = change.position {
                        layout.position = position;
                    }
                    if let Some(size) = change.size {
                        layout.size = size;
                    }
                    if let Some(pinned) = change.pinned {
                        layout.pinned = pinned;
                    }
                    if let Some(collapsed) = change.collapsed {
                        layout.collapsed = collapsed;
                    }
                    if let Some(opacity) = change.opacity {
                        layout.opacity = opacity;
                    }
                    if let Some(z_order) = change.z_order {
                        layout.z_order = z_order;
                    }
                })
            }
            Command::TakeDown { id } => {
                self.change_layout(context, id, Operation::TakeDown, |layout| {
                    layout.on_screen = false;
                })
            }
            Command::PutUp { id } => self.change_layout(context, id, Operation::PutUp, |layout| {
                layout.on_screen = true;
            }),
        }
    }

    fn create(
        &mut self,
        context: &CommandContext,
        new: NewNote,
    ) -> Result<Outcome, CommandError<S::Error>> {
        let now = self.environment.now();
        let millis = u64::try_from(now).unwrap_or_default();
        let id = Builder::from_unix_timestamp_millis(millis, &self.environment.random());
        let placed = PlacedNote {
            note: Note {
                id: NoteId(id.into_uuid()),
                title: new.title,
                body: new.body,
                color: new.color,
                state: NoteState::Live,
                is_private: false,
                rev: 1,
                created_at: now,
                updated_at: now,
                trashed_at: None,
            },
            layout: new.layout,
        };
        self.save(context, Operation::Create, now, &Change::Created(&placed))?;
        Ok(Outcome {
            event: Some(Event::NoteChanged(placed.clone())),
            note: placed,
        })
    }

    fn change_note(
        &mut self,
        context: &CommandContext,
        id: NoteId,
        operation: Operation,
        apply: impl FnOnce(&mut Note, i64),
    ) -> Result<Outcome, CommandError<S::Error>> {
        let current = self.current(context, id)?;
        let now = self.environment.now();
        let mut note = current.note.clone();
        apply(&mut note, now);
        if note == current.note {
            return Ok(Outcome {
                note: current,
                event: None,
            });
        }
        note.rev += 1;
        note.updated_at = now;
        let change = Change::Note {
            before: &current.note,
            after: &note,
        };
        self.save(context, operation, now, &change)?;
        let placed = PlacedNote {
            note,
            layout: current.layout,
        };
        Ok(Outcome {
            event: Some(Event::NoteChanged(placed.clone())),
            note: placed,
        })
    }

    // Leaves rev and updated_at alone: moving a note must not conflict with editing it.
    fn change_layout(
        &mut self,
        context: &CommandContext,
        id: NoteId,
        operation: Operation,
        apply: impl FnOnce(&mut Layout),
    ) -> Result<Outcome, CommandError<S::Error>> {
        let current = self.current(context, id)?;
        let mut layout = current.layout.clone();
        apply(&mut layout);
        if layout == current.layout {
            return Ok(Outcome {
                note: current,
                event: None,
            });
        }
        let change = Change::Layout {
            id,
            before: &current.layout,
            after: &layout,
        };
        let now = self.environment.now();
        self.save(context, operation, now, &change)?;
        Ok(Outcome {
            event: Some(Event::NoteLayout(NoteLayout {
                id,
                layout: layout.clone(),
            })),
            note: PlacedNote {
                note: current.note,
                layout,
            },
        })
    }

    /// The note a command is about, if the caller saw its latest version.
    fn current(
        &self,
        context: &CommandContext,
        id: NoteId,
    ) -> Result<PlacedNote, CommandError<S::Error>> {
        let current = self
            .store
            .find(id)
            .map_err(CommandError::Store)?
            .ok_or(CommandError::NotFound)?;
        if context
            .expected_rev
            .is_some_and(|rev| rev != current.note.rev)
        {
            return Err(CommandError::Conflict {
                current: Box::new(current),
            });
        }
        Ok(current)
    }

    fn save(
        &mut self,
        context: &CommandContext,
        operation: Operation,
        at: i64,
        change: &Change,
    ) -> Result<(), CommandError<S::Error>> {
        let entry = LogEntry {
            actor: context.actor.clone(),
            session_id: context.session_id.clone(),
            operation,
            at,
            // Autosave runs every second, and a copy of the body per save would fill the disk.
            // Other actors get a row per write because each one can be undone (F-MCP-05).
            joins_previous: context.actor == Actor::User
                && matches!(operation, Operation::Edit | Operation::Layout),
        };
        self.store.save(change, &entry).map_err(CommandError::Store)
    }
}

/// Rejects, never clamps. The error names the field.
fn validate(command: &Command) -> Result<(), &'static str> {
    match command {
        Command::Create(new) => {
            check_title(&new.title)?;
            check_size(new.layout.size)?;
            check_opacity(new.layout.opacity)
        }
        Command::Edit { change, .. } => change.title.as_deref().map_or(Ok(()), check_title),
        Command::ChangeLayout { change, .. } => {
            change.size.map_or(Ok(()), check_size)?;
            change.opacity.map_or(Ok(()), check_opacity)
        }
        _ => Ok(()),
    }
}

fn check_title(title: &str) -> Result<(), &'static str> {
    if title.contains(['\n', '\r']) {
        return Err("title");
    }
    Ok(())
}

fn check_size(size: Size) -> Result<(), &'static str> {
    if size.width < MIN_WIDTH {
        return Err("width");
    }
    if matches!(size.height, Height::Fixed(height) if height < MIN_HEIGHT) {
        return Err("height");
    }
    Ok(())
}

fn check_opacity(opacity: f64) -> Result<(), &'static str> {
    // NaN is in no range.
    if !(MIN_OPACITY..=1.0).contains(&opacity) {
        return Err("opacity");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
