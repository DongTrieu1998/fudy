use tauri::AppHandle;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;

use crate::about;
use crate::text::text;

pub const ABOUT_TEXT: &str = "tray.about";
pub const QUIT_TEXT: &str = "tray.quit";
/// Of the tray icon.
pub const ID: &str = "fudy";

const ABOUT: &str = "about";
const QUIT: &str = "quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let about = MenuItemBuilder::with_id(ABOUT, text(ABOUT_TEXT)?).build(app)?;
    let quit = MenuItemBuilder::with_id(QUIT, text(QUIT_TEXT)?).build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&about)
        .separator()
        .item(&quit)
        .build()?;
    TrayIconBuilder::with_id(ID)
        .icon(tauri::include_image!("icons/icon.png"))
        .tooltip("Fudy")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            ABOUT => about::show(app),
            QUIT => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
