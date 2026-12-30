//! Command line parsing, kept free of Tauri so it can be unit tested.

/// How the app was asked to run.
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    /// Open the window and stay open.
    Window,
    /// Open the window, exit as soon as the UI reports that it has loaded.
    Smoke,
}

/// Parses the arguments that follow the program name.
///
/// Returns the first unknown argument as the error, so that a typo in CI
/// fails instead of opening a window that nobody will ever close.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Mode, String> {
    let mut mode = Mode::Window;
    for arg in args {
        match arg.as_str() {
            "--smoke" => mode = Mode::Smoke,
            // macOS adds a process serial number when an app is opened from Finder.
            other if other.starts_with("-psn_") => {}
            _ => return Err(arg),
        }
    }
    Ok(mode)
}

/// Exit code of the process once the event loop has ended.
///
/// In smoke mode a clean exit is not enough: closing the window before the UI
/// has loaded must still count as a failure.
pub fn exit_code(mode: &Mode, ui_loaded: bool, event_loop_code: i32) -> i32 {
    if *mode == Mode::Smoke && !ui_loaded && event_loop_code == 0 {
        1
    } else {
        event_loop_code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Mode, String> {
        parse(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn no_arguments_opens_the_window() {
        assert_eq!(parse_strs(&[]), Ok(Mode::Window));
    }

    #[test]
    fn smoke_flag_selects_smoke_mode() {
        assert_eq!(parse_strs(&["--smoke"]), Ok(Mode::Smoke));
    }

    #[test]
    fn unknown_argument_is_rejected_even_next_to_smoke() {
        assert_eq!(
            parse_strs(&["--smoke", "--smok"]),
            Err("--smok".to_string())
        );
    }

    #[test]
    fn smoke_fails_when_the_ui_never_loaded() {
        assert_eq!(exit_code(&Mode::Smoke, false, 0), 1);
        assert_eq!(exit_code(&Mode::Smoke, true, 0), 0);
        assert_eq!(exit_code(&Mode::Window, false, 0), 0);
        assert_eq!(exit_code(&Mode::Smoke, true, 3), 3);
    }
}
