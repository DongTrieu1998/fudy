import { Paper } from '@fudy/paper';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import type { LayerNote as LayerNoteData } from '../../api/bindings';
import { t } from '../../i18n';
import { useBodySave } from './useBodySave';

interface LayerNoteProps {
  note: LayerNoteData;
  /** The size or the lift changed, so the outline of the paper did too. */
  onOutlineChange: () => void;
}

export function LayerNote({ note, onOutlineChange }: LayerNoteProps) {
  const [hovered, setHovered] = useState(false);
  const element = useRef<HTMLElement>(null);
  const save = useBodySave(note.id);
  const state = hovered ? 'hover' : 'rest';
  const fixed = typeof note.height === 'object' ? note.height.fixed : null;

  useEffect(() => {
    if (!element.current) return;
    const observer = new ResizeObserver(() => {
      onOutlineChange();
    });
    observer.observe(element.current);
    return () => {
      observer.disconnect();
    };
  }, [onOutlineChange]);

  useLayoutEffect(() => {
    onOutlineChange();
  }, [state, onOutlineChange]);

  return (
    <article
      ref={element}
      className="layer-paper"
      data-layer-paper=""
      data-note-id={note.id}
      data-state={state}
      data-height={fixed === null ? 'auto' : 'fixed'}
      style={{
        left: `${String(note.x)}px`,
        top: `${String(note.y)}px`,
        width: `${String(note.width)}px`,
        height: fixed === null ? undefined : `${String(fixed)}px`,
      }}
      onPointerEnter={(event) => {
        if (event.pointerType === 'mouse') setHovered(true);
      }}
      onPointerLeave={() => {
        setHovered(false);
      }}
    >
      <Paper noteId={note.id} color={note.color} state={state} />
      <textarea
        className="layer-text"
        aria-label={t('note.body')}
        spellCheck={false}
        // Only when the box is first shown: a reload must never replace what is being typed.
        defaultValue={note.body}
        onChange={(event) => {
          save.onChange(event.currentTarget.value);
        }}
        onBlur={save.onBlur}
        onCompositionStart={save.onCompositionStart}
        onCompositionEnd={save.onCompositionEnd}
      />
    </article>
  );
}
