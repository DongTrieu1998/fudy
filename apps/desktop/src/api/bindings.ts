// Generated from the Rust types. Do not edit: run `npm run types`.

/**
 * A UUIDv7, so ids never clash between machines and sort by creation time.
 */
export type NoteId = string;

/**
 * A new value needs a schema migration even if no table changes, so that an older app says
 * `store.too_new` instead of failing to read.
 */
export type PaperColor = "cream" | "peach" | "sage" | "powder" | "ivory";

/**
 * A new value needs a schema migration even if no table changes, so that an older app says
 * `store.too_new` instead of failing to read.
 */
export type NoteState = "live" | "archived" | "trashed";

/**
 * Times are UTC milliseconds.
 *
 * A field added later needs `#[serde(default)]`: old change log rows hold this JSON.
 */
export type Note = { id: NoteId, title: string, body: string, color: PaperColor, state: NoteState, is_private: boolean, rev: number, created_at: number, updated_at: number, trashed_at: number | null, };

/**
 * Logical pixels from the top left of that monitor.
 */
export type Position = { monitor_key: string, x: number, y: number, };

export type Height = "auto" | { "fixed": number };

/**
 * Logical pixels.
 */
export type Size = { width: number, height: Height, };

/**
 * How a note sits on this machine.
 *
 * A field added later needs `#[serde(default)]`: old change log rows hold this JSON.
 */
export type Layout = { on_screen: boolean, position: Position, size: Size, pinned: boolean, collapsed: boolean, opacity: number, z_order: number, };

/**
 * Two structs because the layout belongs to this machine and will not sync.
 */
export type PlacedNote = { note: Note, layout: Layout, };

export type NewNote = { title: string, body: string, color: PaperColor, layout: Layout, };

/**
 * A field that is absent stays as it is.
 */
export type NoteEdit = { title?: string | null, body?: string | null, color?: PaperColor | null, };

/**
 * A field that is absent stays as it is.
 */
export type LayoutChange = { position?: Position | null, size?: Size | null, pinned?: boolean | null, collapsed?: boolean | null, opacity?: number | null, z_order?: number | null, };

export type NoteLayout = { id: NoteId, layout: Layout, };

/**
 * The notes of one state. One row that cannot be read must not hide every other note, so it is
 * counted instead. The UI must tell the user when `unreadable` is above 0: a note is missing.
 */
export type NoteList = { notes: Array<PlacedNote>, unreadable: number, };

/**
 * Why a command was not carried out, as the webview gets it. No `Debug`: it would print a note.
 */
export type CommandFailure = { code: string, 
/**
 * The field that is invalid.
 */
field: string | null, 
/**
 * The note as it is now, after a conflict.
 */
current: PlacedNote | null, };

export type LayerNote = { id: string, x: number, y: number, width: number, height: Height, color: PaperColor, pinned: boolean, title: string, body: string, };

/**
 * What a layer page shows. No `Debug`: it would print the notes.
 */
export type LayerContent = { notes: Array<LayerNote>, 
/**
 * A note that the user has just made, which should get the keyboard.
 */
focus: string | null, };
