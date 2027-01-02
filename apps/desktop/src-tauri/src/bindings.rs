//! Writes `src/api/bindings.ts`, so that no type is written twice by hand.

use std::fs;

use fudy_core::{
    Height, Layout, LayoutChange, NewNote, Note, NoteEdit, NoteId, NoteLayout, NoteList, NoteState,
    PaperColor, PlacedNote, Position, Size,
};
use ts_rs::{Config, TS};

use crate::layers::{LayerContent, LayerNote};
use crate::notes::CommandFailure;

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/api/bindings.ts");

const HEADER: &str = "// Generated from the Rust types. Do not edit: run `npm run types`.\n";

fn declare<T: TS>(config: &Config) -> String {
    let docs = T::docs().unwrap_or_default();
    format!("\n{docs}export {}\n", T::decl(config))
}

fn generate() -> String {
    // Times and revisions stay far below 2^53, and JSON has no `bigint`.
    let config = Config::new().with_large_int("number");
    let types = [
        declare::<NoteId>(&config),
        declare::<PaperColor>(&config),
        declare::<NoteState>(&config),
        declare::<Note>(&config),
        declare::<Position>(&config),
        declare::<Height>(&config),
        declare::<Size>(&config),
        declare::<Layout>(&config),
        declare::<PlacedNote>(&config),
        declare::<NewNote>(&config),
        declare::<NoteEdit>(&config),
        declare::<LayoutChange>(&config),
        declare::<NoteLayout>(&config),
        declare::<NoteList>(&config),
        declare::<CommandFailure>(&config),
        declare::<LayerNote>(&config),
        declare::<LayerContent>(&config),
    ];
    format!("{HEADER}{}", types.concat())
}

#[test]
fn the_bindings_are_up_to_date() {
    let written = fs::read_to_string(PATH).unwrap_or_default();
    assert!(
        written.replace("\r\n", "\n") == generate(),
        "src/api/bindings.ts is out of date: run `npm run types`"
    );
}

#[test]
#[ignore = "writes the file: run `npm run types`"]
fn write_bindings() {
    fs::write(PATH, generate()).unwrap();
}
