import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

import type {
  CommandFailure,
  LayoutChange,
  NewNote,
  NoteEdit,
  NoteId,
  NoteLayout,
  NoteList,
  NoteState,
  PlacedNote,
} from './bindings';

// Rust runs commands in the background, so two quick saves could land in the wrong order.
let previousWrite: Promise<unknown> = Promise.resolve();

function write(command: string, args: Record<string, unknown>): Promise<PlacedNote> {
  const result = previousWrite.then(() => invoke<PlacedNote>(command, args));
  // The next write waits for this one, whether it fails or not.
  previousWrite = result.catch(() => undefined);
  return result;
}

/** When `unreadable` is above 0, the user must be told that notes are missing. */
export function listNotes(state: NoteState): Promise<NoteList> {
  return invoke<NoteList>('list_notes', { state });
}

export function createNote(note: NewNote): Promise<PlacedNote> {
  return write('create_note', { note });
}

/** With an `expectedRev`, a note that changed since then is a `note.conflict`. */
export function editNote(
  id: NoteId,
  change: NoteEdit,
  expectedRev: number | null,
): Promise<PlacedNote> {
  return write('edit_note', { id, change, expectedRev });
}

export function changeNoteLayout(id: NoteId, change: LayoutChange): Promise<PlacedNote> {
  return write('change_note_layout', { id, change });
}

export function takeDownNote(id: NoteId): Promise<PlacedNote> {
  return write('take_down_note', { id });
}

export function putUpNote(id: NoteId): Promise<PlacedNote> {
  return write('put_up_note', { id });
}

export function trashNote(id: NoteId): Promise<PlacedNote> {
  return write('trash_note', { id });
}

export function restoreNote(id: NoteId): Promise<PlacedNote> {
  return write('restore_note', { id });
}

/** The `note.changed` event: Tauri does not allow a `.` in event names. */
export function onNoteChanged(handler: (note: PlacedNote) => void): Promise<UnlistenFn> {
  return listen<PlacedNote>('note:changed', (event) => {
    handler(event.payload);
  });
}

/** The `note.layout` event. */
export function onNoteLayout(handler: (layout: NoteLayout) => void): Promise<UnlistenFn> {
  return listen<NoteLayout>('note:layout', (event) => {
    handler(event.payload);
  });
}

/** Whether a rejected call says why in Fudy's own terms. */
export function isCommandFailure(error: unknown): error is CommandFailure {
  return (
    typeof error === 'object' && error !== null && 'code' in error && typeof error.code === 'string'
  );
}
