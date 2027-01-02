// A command that is declared here is refused to every window without a permission for it.
const COMMANDS: &[&str] = &[
    "list_notes",
    "create_note",
    "edit_note",
    "change_note_layout",
    "take_down_note",
    "put_up_note",
    "trash_note",
    "restore_note",
    "layer_notes",
    "set_layer_papers",
    "press_layer",
    "layer_ready",
    "layer_failed",
    "focus_layer",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
