import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  changeNoteLayout,
  createNote,
  editNote,
  isCommandFailure,
  listNotes,
  onNoteChanged,
  onNoteLayout,
  putUpNote,
  restoreNote,
  takeDownNote,
  trashNote,
} from './notes';

afterEach(() => {
  clearMocks();
});

const newNote = {
  title: '',
  body: '',
  color: 'cream' as const,
  layout: {
    on_screen: true,
    position: { monitor_key: '', x: 0, y: 0 },
    size: { width: 236, height: 'auto' as const },
    pinned: true,
    collapsed: false,
    opacity: 1,
    z_order: 0,
  },
};

/** Lets every queued promise run. */
const settle = () => new Promise((done) => setTimeout(done));

/** Records the calls and leaves each one open until the test answers it. */
function holdCalls() {
  const calls: {
    command: string;
    answer: (value: unknown) => void;
    refuse: (error: unknown) => void;
  }[] = [];
  mockIPC(
    (command) =>
      new Promise((answer, refuse) => {
        calls.push({ command, answer, refuse });
      }),
  );
  return calls;
}

describe('the note commands', () => {
  it('sends a write only after the one before it settled', async () => {
    const calls = holdCalls();

    const first = editNote('a', { body: 'một' }, null);
    const second = editNote('a', { body: 'hai' }, null);
    await settle();
    expect(calls).toHaveLength(1);

    calls[0]?.answer('first');
    await settle();
    expect(calls).toHaveLength(2);
    calls[1]?.answer('second');

    await expect(first).resolves.toBe('first');
    await expect(second).resolves.toBe('second');
  });

  it('goes on after a write that failed', async () => {
    const calls = holdCalls();

    const failed = expect(trashNote('a')).rejects.toBe('no');
    const next = restoreNote('a');
    await settle();
    calls[0]?.refuse('no');
    await failed;
    await settle();
    expect(calls[1]?.command).toBe('restore_note');
    calls[1]?.answer('done');

    await expect(next).resolves.toBe('done');
  });

  it('does not make a read wait for a write', async () => {
    const calls = holdCalls();

    const written = putUpNote('a');
    await settle();
    // Sent although the write has no answer yet.
    const read = listNotes('live');
    await settle();
    expect(calls.map((call) => call.command)).toEqual(['put_up_note', 'list_notes']);

    calls.forEach((call) => {
      call.answer(null);
    });
    await Promise.all([written, read]);
  });

  it('names the arguments as the Rust commands do', async () => {
    const calls: [string, unknown][] = [];
    mockIPC((command, args) => {
      calls.push([command, args]);
    });

    await listNotes('trashed');
    await createNote(newNote);
    await editNote('a', { title: 't' }, 3);
    await changeNoteLayout('a', { z_order: 1 });
    await takeDownNote('a');
    await putUpNote('a');
    await trashNote('a');
    await restoreNote('a');

    expect(calls).toEqual([
      ['list_notes', { state: 'trashed' }],
      ['create_note', { note: newNote }],
      ['edit_note', { id: 'a', change: { title: 't' }, expectedRev: 3 }],
      ['change_note_layout', { id: 'a', change: { z_order: 1 } }],
      ['take_down_note', { id: 'a' }],
      ['put_up_note', { id: 'a' }],
      ['trash_note', { id: 'a' }],
      ['restore_note', { id: 'a' }],
    ]);
  });

  it('hears the events under the names Rust sends them by', async () => {
    mockIPC(() => undefined, { shouldMockEvents: true });
    const changed = vi.fn();
    const moved = vi.fn();
    await onNoteChanged(changed);
    const unlisten = await onNoteLayout(moved);

    await emit('note:changed', 'note');
    await emit('note:layout', 'layout');
    unlisten();
    await emit('note:layout', 'again');

    expect(changed.mock.calls).toEqual([['note']]);
    expect(moved.mock.calls).toEqual([['layout']]);
  });

  it('tells a failure of Fudy from any other error', () => {
    expect(isCommandFailure({ code: 'note.invalid', field: 'title', current: null })).toBe(true);
    for (const other of ['command not found', new Error('x'), null, undefined, { code: 1 }]) {
      expect(isCommandFailure(other)).toBe(false);
    }
  });
});
