//! The folder the owner sends back.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};

const FOLDER: &str = "Fudy-P0-ket-qua";
/// A virus scanner or a sync client may hold a file for a moment.
const RENAME_TRIES: u32 = 5;
const RENAME_PAUSE: Duration = Duration::from_millis(100);

/// What went wrong with a file, for the user. Without the path, which the error
/// of the file system would name.
pub fn describe(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::PermissionDenied => "không có quyền",
        ErrorKind::AlreadyExists => "đã có file cùng tên",
        ErrorKind::NotFound => "không tìm thấy",
        ErrorKind::IsADirectory => "đang là thư mục",
        ErrorKind::NotADirectory => "không phải thư mục",
        ErrorKind::StorageFull => "ổ đĩa đầy",
        ErrorKind::ReadOnlyFilesystem => "ổ đĩa chỉ đọc",
        _ => "file đang bị giữ hoặc ổ đĩa lỗi",
    }
}

/// The pages of the other windows have no business with files or tests.
pub fn only_control(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == crate::CONTROL_LABEL {
        Ok(())
    } else {
        Err(format!("window {} may not do this", window.label()))
    }
}

/// In Documents, or in the home folder where there is none. Not created here.
pub fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    let paths = app.path();
    paths
        .document_dir()
        .or_else(|_| paths.home_dir())
        .map(|dir| dir.join(FOLDER))
        .map_err(|_| "Không tìm được thư mục Documents hay thư mục nhà.".to_string())
}

pub fn create_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = folder(app)?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Không tạo được thư mục kết quả ({}).", describe(e.kind())))?;
    Ok(dir)
}

/// Renames over `to`, trying again while the file is held.
pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    for _ in 1..RENAME_TRIES {
        if std::fs::rename(from, to).is_ok() {
            return Ok(());
        }
        std::thread::sleep(RENAME_PAUSE);
    }
    std::fs::rename(from, to)
}

/// Through a second file, so that a crash leaves the last complete one.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let mut draft = path.as_os_str().to_owned();
    draft.push(".tmp");
    std::fs::write(&draft, text)?;
    rename(Path::new(&draft), path)
}

/// The folder as shown on the control window.
#[tauri::command]
pub fn results_folder(window: WebviewWindow) -> Result<String, String> {
    only_control(&window)?;
    folder(window.app_handle()).map(|dir| dir.display().to_string())
}

/// Shows the folder in the file manager of the system.
#[tauri::command]
pub fn open_results(window: WebviewWindow) -> Result<(), String> {
    only_control(&window)?;
    let dir = create_folder(window.app_handle())?;
    let mut opener = if cfg!(windows) {
        // By its full path: Windows would first look beside the downloaded .exe.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Command::new(PathBuf::from(root).join("explorer.exe"))
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    // Explorer takes a comma for the start of another argument unless the path
    // is quoted, which the usual quoting only does for spaces.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut quoted = std::ffi::OsString::from("\"");
        quoted.push(&dir);
        quoted.push("\"");
        opener.raw_arg(quoted);
    }
    #[cfg(not(windows))]
    opener.arg(&dir);
    let mut child = opener
        .spawn()
        .map_err(|e| format!("Không mở được thư mục ({}).", describe(e.kind())))?;
    // Reaped so that no zombie is left; Explorer's exit code means nothing.
    std::thread::spawn(move || child.wait());
    Ok(())
}
