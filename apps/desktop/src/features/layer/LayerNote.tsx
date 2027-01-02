import type { LayerNote as LayerNoteData } from '../../api/bindings';

interface LayerNoteProps {
  note: LayerNoteData;
}

export function LayerNote({ note }: LayerNoteProps) {
  return (
    <article
      className="layer-paper"
      data-layer-paper=""
      data-note-id={note.id}
      data-color={note.color}
      style={{
        left: `${String(note.x)}px`,
        top: `${String(note.y)}px`,
        width: `${String(note.width)}px`,
        height: `${String(note.height)}px`,
      }}
    />
  );
}
