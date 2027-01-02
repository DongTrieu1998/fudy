//! Closing the database before Fudy ends.

use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};

use crate::layers::Layers;
use crate::notes::Database;
use crate::{logs, tray};

/// Windows ends a program that does not answer for 5 seconds.
const CLOSE_LIMIT: Duration = Duration::from_secs(3);

/// What has to happen before the app ends by itself, as when the user quits.
pub fn prepare<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Layers>().begin_exit();
    close_data(app);
}

/// Waits for accepted writes, then closes the database. Does nothing without one: Fudy may still
/// be starting, or showing why it cannot.
fn close_data<R: Runtime>(app: &AppHandle<R>) {
    if let Some(database) = app.try_state::<Database>()
        && !database.close(CLOSE_LIMIT)
    {
        logs::error("data.close", &"the database was still busy");
    }
}

/// Closes the data and ends the app when Windows, or the installer, asks for it. Call it on the
/// thread of the event loop.
pub fn watch_session_end(app: &AppHandle) {
    let handle = app.clone();
    let watched = fudy_platform::session::on_end(move || {
        close_data(&handle);
        // Otherwise the icon stays in the tray until the pointer passes over it.
        handle.remove_tray_by_id(tray::ID);
        // Not `app.exit()`: the event loop may be in the middle of an event, and Windows ends
        // the process as soon as the message is answered.
        std::process::exit(0);
    });
    if let Err(error) = watched {
        logs::error("exit.watch", &error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;

    #[test]
    fn quitting_closes_the_database() {
        let folder = tempfile::tempdir().unwrap();
        let log = folder.path().join("fudy.db-wal");
        let app = tauri::test::mock_app();
        app.manage(Layers::new());
        // Nothing to close yet: the app may quit before its data is open.
        prepare(app.handle());
        app.manage(Database::new(data::open(folder.path()).unwrap()));
        assert!(log.exists());

        prepare(app.handle());

        assert!(!log.exists());
    }
}
