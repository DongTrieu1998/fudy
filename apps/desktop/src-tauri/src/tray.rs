use tauri::AppHandle;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;

use crate::about;
use crate::desk;
use crate::text::text;

pub const NEW_NOTE_TEXT: &str = "tray.newNote";
pub const ABOUT_TEXT: &str = "tray.about";
pub const QUIT_TEXT: &str = "tray.quit";
/// Of the tray icon.
pub const ID: &str = "fudy";

const NEW_NOTE: &str = "new-note";
const ABOUT: &str = "about";
const QUIT: &str = "quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let new_note = MenuItemBuilder::with_id(NEW_NOTE, text(NEW_NOTE_TEXT)?).build(app)?;
    let about = MenuItemBuilder::with_id(ABOUT, text(ABOUT_TEXT)?).build(app)?;
    let quit = MenuItemBuilder::with_id(QUIT, text(QUIT_TEXT)?).build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&new_note)
        .separator()
        .item(&about)
        .separator()
        .item(&quit)
        .build()?;
    TrayIconBuilder::with_id(ID)
        .icon(tauri::include_image!("icons/icon.png"))
        .tooltip("Fudy")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            NEW_NOTE => desk::new_note(app),
            ABOUT => about::show(app),
            QUIT => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
