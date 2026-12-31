// Without this, a release build on Windows opens a console next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod text;
mod tray;

use tauri::RunEvent;

fn main() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        .setup(|app| Ok(tray::create(app.handle())?))
        .build(tauri::generate_context!())?;
    app.run(|_, event| {
        // Fudy lives in the tray: closing the last window is not quitting. Only an exit that
        // the app asked for has a code.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Windows takes an app with another identifier for another app.
    #[test]
    fn the_identifier_never_changes() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], "app.fudy.desktop");
    }
}
