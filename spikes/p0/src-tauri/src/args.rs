//! Command line parsing, kept free of Tauri so it can be unit tested.

use std::ops::RangeInclusive;

/// How many notes a scene may hold.
pub const NOTE_COUNTS: RangeInclusive<u32> = 1..=30;

/// The ways of putting notes on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approach {
    /// Approach A: one window per note.
    Windows,
    /// Approach B: one overlay window per monitor.
    Overlay,
    /// Approach B with two overlays per monitor: pinned and normal notes.
    Layers,
}

impl Approach {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "windows" => Ok(Self::Windows),
            "overlay" => Ok(Self::Overlay),
            "layers" => Ok(Self::Layers),
            _ => Err(format!(
                "unknown scene: {name} (expected windows, overlay or layers)"
            )),
        }
    }
}

/// How the app was asked to run.
#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    /// Exit as soon as every window reports that it has painted.
    pub smoke: bool,
    /// Open these notes instead of the control window.
    pub scene: Option<(Approach, u32)>,
}

pub fn check_count(count: u32) -> Result<u32, String> {
    if NOTE_COUNTS.contains(&count) {
        Ok(count)
    } else {
        Err(format!(
            "the number of notes must be {} to {}, got {count}",
            NOTE_COUNTS.start(),
            NOTE_COUNTS.end()
        ))
    }
}

/// Parses the arguments that follow the program name.
///
/// Anything unexpected is an error, so that a typo in CI fails instead of
/// opening windows that nobody will ever close.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut smoke = false;
    let mut approach = None;
    let mut count = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--smoke" => smoke = true,
            "--scene" => {
                let name = args.next().ok_or("--scene needs a value")?;
                approach = Some(Approach::parse(&name)?);
            }
            "--notes" => {
                let text = args.next().ok_or("--notes needs a value")?;
                let number = text
                    .parse()
                    .map_err(|_| format!("not a number of notes: {text}"))?;
                count = Some(check_count(number)?);
            }
            // macOS adds a process serial number when an app is opened from Finder.
            other if other.starts_with("-psn_") => {}
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    let scene = match (approach, count) {
        (Some(approach), Some(count)) => Some((approach, count)),
        (None, None) => None,
        _ => return Err("--scene and --notes must be given together".to_string()),
    };
    Ok(Args { smoke, scene })
}

/// Exit code of the process once the event loop has ended.
///
/// In smoke mode a clean exit is not enough: closing a window before the UI
/// has loaded must still count as a failure.
pub fn exit_code(smoke: bool, ui_loaded: bool, event_loop_code: i32) -> i32 {
    if smoke && !ui_loaded && event_loop_code == 0 {
        1
    } else {
        event_loop_code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Args, String> {
        parse(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn no_arguments_opens_the_control_window() {
        assert_eq!(
            parse_strs(&[]),
            Ok(Args {
                smoke: false,
                scene: None
            })
        );
    }

    #[test]
    fn smoke_and_scene_combine_in_any_order() {
        assert_eq!(
            parse_strs(&["--notes", "10", "--smoke", "--scene", "overlay"]),
            Ok(Args {
                smoke: true,
                scene: Some((Approach::Overlay, 10))
            })
        );
    }

    #[test]
    fn each_scene_has_a_name() {
        for (name, approach) in [
            ("windows", Approach::Windows),
            ("overlay", Approach::Overlay),
            ("layers", Approach::Layers),
        ] {
            assert_eq!(Approach::parse(name), Ok(approach));
        }
    }

    #[test]
    fn note_count_is_limited_to_1_through_30() {
        for good in ["1", "30"] {
            assert!(parse_strs(&["--scene", "windows", "--notes", good]).is_ok());
        }
        for bad in ["0", "31", "-1", "ten", ""] {
            assert!(parse_strs(&["--scene", "windows", "--notes", bad]).is_err());
        }
    }

    #[test]
    fn incomplete_or_unknown_arguments_are_rejected() {
        for bad in [
            &["--scene", "windows"][..],
            &["--notes", "3"],
            &["--scene"],
            &["--scene", "grid", "--notes", "3"],
            &["--smoke", "--smok"],
        ] {
            assert!(parse_strs(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn smoke_fails_when_the_ui_never_loaded() {
        assert_eq!(exit_code(true, false, 0), 1);
        assert_eq!(exit_code(true, true, 0), 0);
        assert_eq!(exit_code(false, false, 0), 0);
        assert_eq!(exit_code(true, true, 3), 3);
    }
}
