// Without this, a release build on Windows opens a console next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod logs;
mod startup;
mod text;
mod tray;

use tauri::RunEvent;

fn main() {
    startup::watch_panics();
    let builder = tauri::Builder::default()
        // Must stay the first plugin: a second process has to exit before anything else runs.
        // It has no arguments to act on yet, and there are no notes, so show About.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            about::show(app)
        }));
    let app = match builder.build(tauri::generate_context!()) {
        Ok(app) => app,
        Err(error) => startup::fail(startup::APP, &error),
    };
    app.run(|app, event| match event {
        // Not in `setup`: Tauri panics when that returns an error. Here it can be handled.
        RunEvent::Ready => match tray::create(app) {
            Ok(()) => startup::succeeded(),
            Err(error) => startup::fail(startup::TRAY, &error),
        },
        // Fudy lives in the tray: closing the last window is not quitting. Only an exit that
        // the app asked for has a code.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    fn config() -> serde_json::Value {
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
    }

    /// Windows takes an app with another identifier for another app.
    #[test]
    fn the_identifier_never_changes() {
        assert_eq!(config()["identifier"], "app.fudy.desktop");
    }

    /// F-REL-01: installs for the current user, without administrator rights, in both languages.
    #[test]
    fn the_installer_is_per_user_and_speaks_both_languages() {
        let config = config();
        let nsis = &config["bundle"]["windows"]["nsis"];
        assert_eq!(nsis["installMode"], "currentUser");
        // The first language is the fallback for a Windows in any other language.
        assert_eq!(
            nsis["languages"],
            serde_json::json!(["English", "Vietnamese"])
        );
        // Without these files, the installer silently falls back to the wording of Tauri.
        assert_eq!(
            nsis["customLanguageFiles"],
            serde_json::json!({
                "English": "installer/English.nsh",
                "Vietnamese": "installer/Vietnamese.nsh"
            })
        );
    }
}
