// Without this, a release build on Windows opens a console next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
#[cfg(test)]
mod bindings;
mod data;
mod desk;
mod exit;
#[cfg(feature = "layer-test")]
mod layer_test;
mod layers;
mod logs;
#[cfg(feature = "layer-test")]
mod note_test;
mod notes;
mod placement;
mod startup;
mod text;
mod tray;

use tauri::{AppHandle, Context, Manager, RunEvent, Runtime};

use crate::data::OpenError;
use crate::layers::Layers;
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

#[cfg(feature = "layer-test")]
fn run_layer_test_mode(mode: layer_test::Mode) -> ! {
    if let layer_test::Mode::Backdrop = mode {
        std::process::exit(layer_test::run_backdrop());
    }
    let builder = tauri::Builder::default()
        .manage(Layers::new())
        .invoke_handler(tauri::generate_handler![
            layers::layer_notes,
            layers::set_layer_papers,
            layers::press_layer,
            layers::layer_ready,
            layers::layer_failed,
            layers::focus_layer,
        ]);
    let app = match builder.build(context()) {
        Ok(app) => app,
        Err(error) => {
            layer_test::report_stderr(&format!("layer_test.app: {error}"));
            std::process::exit(1);
        }
    };
    let mut mode = Some(mode);
    app.run(move |app, event| match event {
        RunEvent::Ready => {
            if let Some(current) = mode.take() {
                let started = match current {
                    layer_test::Mode::Run(dir) => layer_test::start_test(app, dir),
                    layer_test::Mode::SampleNotes(count) => {
                        layer_test::start_sample_notes(app, count)
                    }
                    layer_test::Mode::Backdrop => Ok(()),
                };
                if let Err(error) = started {
                    layer_test::report_stderr(&format!("layer_test.start: {error}"));
                    app.state::<Layers>().begin_exit();
                    app.exit(1);
                }
            }
        }
        // As in the real app: losing the last layer is not quitting.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit => {
            app.state::<Layers>().begin_exit()
        }
        _ => {}
    });
    std::process::exit(0);
}

#[cfg(feature = "layer-test")]
fn run_note_test_mode(dir: std::path::PathBuf) -> ! {
    let builder = tauri::Builder::default()
        .manage(Layers::new())
        .invoke_handler(tauri::generate_handler![
            notes::edit_note,
            layers::layer_notes,
            layers::set_layer_papers,
            layers::press_layer,
            layers::layer_ready,
            layers::layer_failed,
            layers::focus_layer,
        ]);
    let app = match builder.build(context()) {
        Ok(app) => app,
        Err(error) => {
            layer_test::report_stderr(&format!("note_test.app: {error}"));
            std::process::exit(1);
        }
    };
    let mut dir = Some(dir);
    app.run(move |app, event| match event {
        RunEvent::Ready => {
            if let Some(dir) = dir.take()
                && let Err(error) = note_test::start_test(app, dir)
            {
                layer_test::report_stderr(&format!("note_test.start: {error}"));
                app.state::<Layers>().begin_exit();
                app.exit(1);
            }
        }
        // As in the real app: losing the last layer is not quitting.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit => exit::prepare(app),
        _ => {}
    });
    std::process::exit(0);
}

fn main() {
    #[cfg(feature = "layer-test")]
    if let Some(parsed) = note_test::parse_args(std::env::args().skip(1)) {
        match parsed {
            Ok(dir) => run_note_test_mode(dir),
            Err(error) => {
                layer_test::report_stderr(&format!("note_test.args: {error}"));
                std::process::exit(1);
            }
        }
    }

    #[cfg(feature = "layer-test")]
    if let Some(parsed) = layer_test::parse_args(std::env::args().skip(1)) {
        match parsed {
            Ok(mode) => run_layer_test_mode(mode),
            Err(error) => {
                layer_test::report_stderr(&format!("layer_test.args: {error}"));
                std::process::exit(1);
            }
        }
    }

    startup::watch_panics();
    let builder = tauri::Builder::default()
        // Must stay the first plugin: a second process has to exit before anything else runs.
        // TODO(FUDY-64): show the notes again on a second launch; until then, show About.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            about::show(app)
        }))
        .manage(Layers::new())
        .invoke_handler(tauri::generate_handler![
            notes::list_notes,
            notes::create_note,
            notes::edit_note,
            notes::change_note_layout,
            notes::take_down_note,
            notes::put_up_note,
            notes::trash_note,
            notes::restore_note,
            layers::layer_notes,
            layers::set_layer_papers,
            layers::press_layer,
            layers::layer_ready,
            layers::layer_failed,
            layers::focus_layer,
        ]);
    let app = match builder.build(context()) {
        Ok(app) => app,
        Err(error) => startup::fail(startup::APP, &error),
    };
    app.run(|app, event| match event {
        // Not in `setup`: Tauri panics when that returns an error. Here it can be handled.
        // The database first: nothing of Fudy shows before its data is there.
        RunEvent::Ready => {
            // First, so that a request to end is heard while the rest starts.
            exit::watch_session_end(app);
            open_data(app);
            desk::open_notes(app);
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
        // `Exit` does not come in every case, so nothing may rely on it alone.
        RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit => exit::prepare(app),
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
            .manage(crate::layers::Layers::new())
            .invoke_handler(tauri::generate_handler![
                crate::notes::list_notes,
                crate::layers::layer_notes,
            ])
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
        let refused_layer = invoke(&about, "layer_notes").unwrap_err();
        assert!(refused_layer.contains("not allowed"), "{refused_layer}");
    }

    #[test]
    fn a_layer_window_only_calls_layer_commands() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/layers.json")).unwrap();
        assert_eq!(capability["windows"], serde_json::json!(["layer-*"]));
        assert_eq!(
            capability["permissions"],
            serde_json::json!([
                "allow-layer-notes",
                "allow-set-layer-papers",
                "allow-press-layer",
                "allow-layer-ready",
                "allow-layer-failed",
                "allow-focus-layer",
                "allow-edit-note",
                "core:event:allow-listen",
                "core:event:allow-unlisten"
            ])
        );

        let app = mock_builder()
            .manage(crate::layers::Layers::new())
            .invoke_handler(tauri::generate_handler![
                crate::notes::list_notes,
                crate::layers::layer_notes,
            ])
            .build(super::context())
            .unwrap();
        let data = tempfile::tempdir().unwrap();
        let layer = WebviewWindowBuilder::new(&app, "layer-0-pinned", Default::default())
            .data_directory(data.path().join("webview"))
            .build()
            .unwrap();
        assert_eq!(invoke(&layer, "layer_notes"), Ok(()));
        let refused = invoke(&layer, "list_notes").unwrap_err();
        assert!(refused.contains("not allowed"), "{refused}");
        // It may listen for its reload. The call itself fails on the arguments of this test.
        let listen = invoke(&layer, "plugin:event|listen").unwrap_err();
        assert!(!listen.contains("not allowed"), "{listen}");
        let emit = invoke(&layer, "plugin:event|emit").unwrap_err();
        assert!(emit.contains("not allowed"), "{emit}");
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
