// Without this, a release build on Windows opens a console next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
#[cfg(test)]
mod bindings;
mod data;
mod logs;
mod notes;
mod startup;
mod text;
mod tray;

use tauri::{AppHandle, Context, Manager, RunEvent, Runtime};

use crate::data::OpenError;
use crate::notes::Database;

fn context<R: Runtime>() -> Context<R> {
    tauri::generate_context!()
}

/// Opens the database for the commands, or says why Fudy cannot start.
fn open_data(app: &AppHandle) {
    let folder = match data::folder() {
        Ok(folder) => folder,
        Err(error) => startup::fail_data(startup::DATA, &OpenError::from(error), None),
    };
    match data::open(&folder) {
        Ok(core) => {
            app.manage(Database::new(core));
        }
        Err(error) => startup::fail_data(
            startup::data_failure(&error),
            &error.detail(&folder),
            Some(&folder.join(data::FILE)),
        ),
    }
}

fn main() {
    startup::watch_panics();
    let builder = tauri::Builder::default()
        // Must stay the first plugin: a second process has to exit before anything else runs.
        // It has no arguments to act on yet, and there are no notes, so show About.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            about::show(app)
        }))
        .invoke_handler(tauri::generate_handler![
            notes::list_notes,
            notes::create_note,
            notes::edit_note,
            notes::change_note_layout,
            notes::take_down_note,
            notes::put_up_note,
            notes::trash_note,
            notes::restore_note,
        ]);
    let app = match builder.build(context()) {
        Ok(app) => app,
        Err(error) => startup::fail(startup::APP, &error),
    };
    app.run(|app, event| match event {
        // Not in `setup`: Tauri panics when that returns an error. Here it can be handled.
        // The database first: nothing of Fudy shows before its data is there.
        RunEvent::Ready => {
            open_data(app);
            match tray::create(app) {
                Ok(()) => startup::succeeded(),
                Err(error) => startup::fail(startup::TRAY, &error),
            }
        }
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
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewWindow, WebviewWindowBuilder};

    fn invoke(window: &WebviewWindow<MockRuntime>, command: &str) -> Result<(), String> {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(serde_json::json!({ "state": "live" })),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        get_ipc_response(window, request)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    #[test]
    fn the_about_window_only_reads_the_version() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/about.json")).unwrap();
        assert_eq!(
            capability["permissions"],
            serde_json::json!(["core:app:allow-version"])
        );

        let app = mock_builder()
            .invoke_handler(tauri::generate_handler![crate::notes::list_notes])
            .build(super::context())
            .unwrap();
        // On Windows, even a mock window creates this folder. By default it is the one of the
        // installed app.
        let data = tempfile::tempdir().unwrap();
        let about = WebviewWindowBuilder::new(&app, "about", Default::default())
            .data_directory(data.path().join("webview"))
            .build()
            .unwrap();
        // The one thing it may do, to prove that the check is reached.
        assert_eq!(invoke(&about, "plugin:app|version"), Ok(()));
        let refused = invoke(&about, "list_notes").unwrap_err();
        assert!(refused.contains("not allowed"), "{refused}");
    }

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
