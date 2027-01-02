import { useCallback, useEffect, useRef } from 'react';

import { editNote } from '../../api/notes';

const PAUSE_MS = 500;

/**
 * Saves the text of a note after a pause in typing, on blur, and on unmount, but never in the
 * middle of an input method composing a word except when unmounting. FUDY-58 replaces this with
 * the saving of the editor.
 */
export function useBodySave(id: string) {
  const text = useRef('');
  const unsaved = useRef(false);
  const composing = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const saveTurn = useRef(0);

  const save = useCallback(
    (force = false): void => {
      clearTimeout(timer.current);
      if ((!force && composing.current) || !unsaved.current) return;
      const turn = ++saveTurn.current;
      unsaved.current = false;
      // Writes are queued in order, so a later one always wins. Rust has logged why one failed.
      editNote(id, { body: text.current }, null).catch(() => {
        if (saveTurn.current === turn) unsaved.current = true;
      });
    },
    [id],
  );

  function saveLater(): void {
    clearTimeout(timer.current);
    if (!composing.current) {
      timer.current = setTimeout(() => {
        save();
      }, PAUSE_MS);
    }
  }

  useEffect(
    () => () => {
      // Unmounting cannot wait for a timer or composition to end without losing typed text.
      save(true);
    },
    [save],
  );

  return {
    onChange: (value: string): void => {
      text.current = value;
      unsaved.current = true;
      saveLater();
    },
    onBlur: (): void => {
      save();
    },
    onCompositionStart: (): void => {
      composing.current = true;
      clearTimeout(timer.current);
    },
    onCompositionEnd: (): void => {
      composing.current = false;
      if (unsaved.current) saveLater();
    },
  };
}
