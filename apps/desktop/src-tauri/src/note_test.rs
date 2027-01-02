//! Automated test for the first real notes on real Windows windows (`--note-test <dir>`).
//!
//! Compiled only behind the `layer-test` feature. Uses the real app paths (`data::open`,
//! `Database`, `desk::open_notes`, `desk::new_note`) against `<dir>/data`, never the user's own
//! database, tray, or single-instance plugin.

#[cfg(windows)]
use std::collections::HashSet;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Child;
#[cfg(windows)]
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
#[cfg(windows)]
use std::time::Instant;

#[cfg(windows)]
use fudy_core::{Command, Height, LayoutChange, NoteState, PaperColor, PlacedNote, Position, Size};
use serde_json::Value;
#[cfg(windows)]
use serde_json::json;
use tauri::{AppHandle, Manager};

#[cfg(windows)]
use crate::data;
#[cfg(windows)]
use crate::desk;
use crate::layer_test;
use crate::layers::Layers;
#[cfg(windows)]
use crate::layers::{self, LayerNote};
#[cfg(windows)]
use crate::notes::{self, Database, Notes};
#[cfg(windows)]
use crate::placement::{self, Screen};

const NOTE_TEST_FLAG: &str = "--note-test";
const OVERALL_LIMIT: Duration = Duration::from_secs(90);

#[cfg(windows)]
const DB_TIMEOUT: Duration = Duration::from_secs(10);
#[cfg(windows)]
const MAIN_THREAD_LIMIT: Duration = Duration::from_secs(10);
#[cfg(windows)]
const FOCUS_WAIT: Duration = Duration::from_secs(5);
#[cfg(windows)]
const FOCUS_LIMIT: Duration = Duration::from_millis(200);
#[cfg(windows)]
const SAVE_WAIT: Duration = Duration::from_secs(5);
#[cfg(windows)]
const PAPER_TOLERANCE: u8 = 10;
#[cfg(windows)]
const VK_ESCAPE: u16 = 0x1B;
#[cfg(windows)]
const LETTER_KEYS: [u16; 5] = [0x41, 0x42, 0x43, 0x44, 0x45];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Create,
    Reopen,
}

impl Phase {
    fn detect(dir: &Path) -> Self {
        if dir.join("data").join(crate::data::FILE).exists() {
            Self::Reopen
        } else {
            Self::Create
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Reopen => "reopen",
        }
    }
}

/// Parses `--note-test <dir>`.
pub fn parse_args(mut args: impl Iterator<Item = String>) -> Option<Result<PathBuf, String>> {
    let first = args.next()?;
    if first != NOTE_TEST_FLAG {
        return None;
    }
    let dir = args
        .next()
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("{NOTE_TEST_FLAG} needs an output directory"));
    Some(match args.next() {
        Some(_) => Err("unknown argument".to_owned()),
        None => dir,
    })
}

/// Starts the automated note test on a background thread and exits with its status code.
pub fn start_test(app: &AppHandle, dir: PathBuf) -> Result<(), String> {
    // Enforce the overall 90 s limit even if a platform or WebView2 call hangs.
    let watchdog_app = app.clone();
    thread::spawn(move || {
        thread::sleep(OVERALL_LIMIT);
        layer_test::report_stderr("note_test: timed out after 90 s");
        watchdog_app.state::<Layers>().begin_exit();
        watchdog_app.exit(1);
    });

    let app = app.clone();
    thread::spawn(move || {
        let code = run(&app, &dir);
        app.state::<Layers>().begin_exit();
        app.exit(code);
    });
    Ok(())
}

fn run(app: &AppHandle, dir: &Path) -> i32 {
    let phase = Phase::detect(dir);
    let filename = format!("note-test-{}.json", phase.as_str());
    layer_test::run_with_report(app, dir, &filename, |app, points| {
        execute(app, dir, phase, points)
    })
}

#[cfg(not(windows))]
fn execute(
    _app: &AppHandle,
    _dir: &Path,
    _phase: Phase,
    _points: &mut Vec<Value>,
) -> Result<(), String> {
    Err("note-test is only supported on Windows".to_owned())
}

#[cfg(windows)]
fn execute(
    app: &AppHandle,
    dir: &Path,
    phase: Phase,
    points: &mut Vec<Value>,
) -> Result<(), String> {
    use fudy_platform::testing;

    let core = data::open(&dir.join("data")).map_err(|e| e.to_string())?;
    app.manage(Database::new(core));

    let (hit_tx, _hit_rx) = mpsc::channel::<String>();
    let (key_tx, _key_rx) = mpsc::channel::<()>();
    let (mut backdrop, backdrop_ready) = layer_test::spawn_backdrop(hit_tx, key_tx)?;

    let result = backdrop_ready
        .recv_timeout(layer_test::READY_LIMIT)
        .map_err(|_| "backdrop did not start".to_owned())
        .and_then(|()| {
            thread::sleep(Duration::from_millis(200));
            let backdrop_handle = testing::find_window(layer_test::BACKDROP_TITLE)
                .ok_or_else(|| "cannot find backdrop window".to_owned())?;
            match phase {
                Phase::Create => run_create(app, dir, &mut backdrop, backdrop_handle, points),
                Phase::Reopen => run_reopen(app, dir, &mut backdrop, backdrop_handle, points),
            }
        });

    let _ = backdrop.kill();
    let _ = backdrop.wait();
    result
}

#[cfg(windows)]
fn run_create(
    app: &AppHandle,
    dir: &Path,
    backdrop: &mut Child,
    backdrop_handle: fudy_platform::overlay::WindowHandle,
    points: &mut Vec<Value>,
) -> Result<(), String> {
    use fudy_platform::testing;

    let screens = query_screens(app)?;
    let primary = screens
        .first()
        .ok_or_else(|| "no primary monitor".to_owned())?;
    let (logical_w, logical_h) = primary.area();
    let empty_pt = to_screen(primary, (logical_w - 20.0, logical_h - 20.0));

    // 1. Open empty layers with backdrop in front; wait until layer-0-pinned is ready.
    run_on_main_thread_sync(app, desk::open_notes)?;
    let layers_state = app.state::<Layers>();
    let started = Instant::now();
    let mut focus_samples: u32 = 0;
    let mut focus_stolen: u32 = 0;
    let expected_pinned: Vec<String> = (0..screens.len())
        .map(|i| format!("layer-{i}-pinned"))
        .collect();

    loop {
        focus_samples += 1;
        if testing::foreground_window() != Some(backdrop_handle) {
            focus_stolen += 1;
        }
        if expected_pinned.iter().all(|l| layers_state.is_ready(l)) {
            break;
        }
        if started.elapsed() > layer_test::READY_LIMIT {
            return Err("layer-0-pinned did not become ready in time".to_owned());
        }
        thread::sleep(Duration::from_millis(10));
    }

    layer_test::record_point(
        points,
        "opening empty layers keeps keyboard focus on backdrop",
        "F-NOTE-01/A3",
        None,
        json!({ "stolen": 0 }),
        json!({ "samples": focus_samples, "stolen": focus_stolen }),
        focus_samples > 0 && focus_stolen == 0,
    );

    let layer_window_count = app
        .webview_windows()
        .keys()
        .filter(|label| layers::is_layer_label(label))
        .count();
    layer_test::record_point(
        points,
        "exactly one layer window per monitor",
        "layer-window-count",
        None,
        json!(screens.len()),
        json!(layer_window_count),
        layer_window_count == screens.len(),
    );

    // 2. F-SYS-01/A3: idle process-tree CPU (excluding backdrop) over 10 s under 0.5%.
    let _ = testing::set_cursor(empty_pt);
    // Let WebView2 finish starting before measuring idle CPU.
    thread::sleep(Duration::from_secs(3));
    let backdrop_pid = Some(backdrop.id());
    let cpu_before = testing::process_tree_cpu_time(backdrop_pid).map_err(|e| e.to_string())?;
    let measured = Instant::now();
    thread::sleep(Duration::from_secs(10));
    let elapsed = measured.elapsed().as_secs_f64();
    let cpu_after = testing::process_tree_cpu_time(backdrop_pid).map_err(|e| e.to_string())?;
    let logical_cpus = thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1) as f64;
    let cpu_percent =
        (cpu_after.saturating_sub(cpu_before).as_secs_f64() / elapsed / logical_cpus) * 100.0;
    layer_test::record_point(
        points,
        "idle process-tree CPU usage over 10 s",
        "F-SYS-01/A3",
        None,
        json!("< 0.5%"),
        json!(cpu_percent),
        cpu_percent < 0.5,
    );

    // 3. F-NOTE-01/A1: five times, click backdrop, wait 300 ms, call desk::new_note,
    // measure time until layer-0-pinned is foreground (< 200 ms), then type A..E at once.
    let layer_handle = layers_state
        .handle("layer-0-pinned")
        .ok_or_else(|| "missing layer-0-pinned handle".to_owned())?;

    for (idx, vk) in LETTER_KEYS.iter().copied().enumerate() {
        let number = idx + 1;
        testing::click(empty_pt)
            .map_err(|e| format!("click backdrop before note {number}: {e}"))?;
        thread::sleep(Duration::from_millis(300));
        testing::unlock_foreground().map_err(|e| format!("unlock foreground: {e}"))?;

        let t0 = Instant::now();
        let app_for_new = app.clone();
        app.run_on_main_thread(move || desk::new_note(&app_for_new))
            .map_err(|e| e.to_string())?;

        let mut focused_in: Option<Duration> = None;
        while t0.elapsed() < FOCUS_WAIT {
            if testing::foreground_window() == Some(layer_handle) {
                focused_in = Some(t0.elapsed());
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }

        let _ = testing::press_key(vk);

        let actual = focused_in
            .map(|d| json!(d.as_secs_f64() * 1000.0))
            .unwrap_or_else(|| json!("timed out"));
        layer_test::record_point(
            points,
            &format!("new note {number} takes focus within 200 ms"),
            "F-NOTE-01/A1",
            None,
            json!("< 200 ms"),
            actual,
            focused_in.is_some_and(|d| d < FOCUS_LIMIT),
        );
    }

    // 4. Poll Database every 100 ms until the five notes have the expected bodies, up to 5 s.
    let expected_bodies = ["a", "b", "c", "d", "e"];
    let save_started = Instant::now();
    let (notes, bodies, bodies_ok) = loop {
        let notes = read_live_notes(app)?;
        let bodies: Vec<String> = notes.iter().map(|n| n.note.body.clone()).collect();
        let bodies_ok = bodies.len() == expected_bodies.len()
            && bodies.iter().zip(expected_bodies).all(|(a, b)| a == b);
        if bodies_ok || save_started.elapsed() >= SAVE_WAIT {
            break (notes, bodies, bodies_ok);
        }
        thread::sleep(Duration::from_millis(100));
    };
    layer_test::record_point(
        points,
        "typing right after new_note saves bodies a..e in order",
        "F-NOTE-01/A1",
        None,
        json!(expected_bodies),
        json!(bodies),
        bodies_ok,
    );

    // 5. F-NOTE-05/A2: five colors in order, five distinct positions, all on pointer's monitor.
    let colors: Vec<PaperColor> = notes.iter().map(|n| n.note.color).collect();
    layer_test::record_point(
        points,
        "five new notes cycle through all five paper colors",
        "F-NOTE-05/A2",
        None,
        json!(layer_test::PAPER_COLORS),
        json!(colors),
        colors == layer_test::PAPER_COLORS,
    );

    let positions: Vec<(i32, i32)> = notes
        .iter()
        .map(|n| (n.layout.position.x, n.layout.position.y))
        .collect();
    let unique_positions: HashSet<(i32, i32)> = positions.iter().copied().collect();
    layer_test::record_point(
        points,
        "five new notes have distinct positions",
        "F-NOTE-05/A2",
        None,
        json!("5 distinct positions"),
        json!(positions),
        positions.len() == 5 && unique_positions.len() == 5,
    );

    let pointer_screen =
        placement::screen_at(&screens, (f64::from(empty_pt.0), f64::from(empty_pt.1)));
    let expected_monitor_key = screens
        .get(pointer_screen)
        .map(|s| s.key.clone())
        .unwrap_or_default();
    let actual_monitors: Vec<String> = notes
        .iter()
        .map(|n| n.layout.position.monitor_key.clone())
        .collect();
    layer_test::record_point(
        points,
        "every new note is on the monitor that holds the pointer",
        "F-NOTE-05/A2",
        None,
        json!(expected_monitor_key),
        json!(actual_monitors),
        notes.len() == 5
            && notes
                .iter()
                .all(|n| n.layout.position.monitor_key == expected_monitor_key),
    );

    // 6. Alt+Space while a layer has the keyboard opens no system menu (#32768).
    let layer_foreground = testing::foreground_window() == Some(layer_handle);
    let alt_space_sent = testing::press_alt_space();
    thread::sleep(Duration::from_millis(300));
    let menu_visible = testing::has_visible_window_class("#32768");
    let _ = testing::press_key(VK_ESCAPE);
    layer_test::record_point(
        points,
        "Alt+Space on a focused layer opens no system menu",
        "layer-window-style",
        None,
        json!({ "layer_foreground": true, "sent": true, "menu_visible": false }),
        json!({
            "layer_foreground": layer_foreground,
            "sent": alt_space_sent.is_ok(),
            "menu_visible": menu_visible,
        }),
        layer_foreground && alt_space_sent.is_ok() && !menu_visible,
    );

    // 7. Change layout through Database: note 2 -> 300x200 fixed; note 3 -> unpinned at free place.
    let second_id = notes
        .get(1)
        .ok_or_else(|| "missing second note for layout change".to_owned())?
        .note
        .id;
    let third_id = notes
        .get(2)
        .ok_or_else(|| "missing third note for layout change".to_owned())?
        .note
        .id;
    // Place the unpinned note to the right of the staggered pinned notes (which end at x = 412)
    // while keeping it inside the work area at both 100% and 150% scale.
    let free_x = (logical_w - 236.0 - 24.0)
        .max(430.0)
        .min((logical_w - 236.0).max(0.0));
    let (free_mon_x, free_mon_y) = placement::to_monitor((free_x, 48.0), primary);
    let monitor_key = primary.key.clone();

    with_database(app, move |core, session| -> Result<(), String> {
        let resize = Command::ChangeLayout {
            id: second_id,
            change: LayoutChange {
                size: Some(Size {
                    width: 300,
                    height: Height::Fixed(200),
                }),
                ..Default::default()
            },
        };
        notes::execute(core, session.clone(), resize, None)
            .map_err(|e| format!("resize second note: {}", e.code()))?;
        let unpin = Command::ChangeLayout {
            id: third_id,
            change: LayoutChange {
                pinned: Some(false),
                position: Some(Position {
                    monitor_key,
                    x: free_mon_x,
                    y: free_mon_y,
                }),
                ..Default::default()
            },
        };
        notes::execute(core, session, unpin, None)
            .map_err(|e| format!("unpin third note: {}", e.code()))?;
        Ok(())
    })??;

    // 8. Write the five updated PlacedNotes to <dir>/expected.json.
    let expected = read_live_notes(app)?;
    let serialized = serde_json::to_string_pretty(&expected).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("expected.json"), format!("{serialized}\n"))
        .map_err(|e| format!("write expected.json: {e}"))?;

    Ok(())
}

#[cfg(windows)]
fn run_reopen(
    app: &AppHandle,
    dir: &Path,
    backdrop: &mut Child,
    backdrop_handle: fudy_platform::overlay::WindowHandle,
    points: &mut Vec<Value>,
) -> Result<(), String> {
    use fudy_platform::testing;

    let screens = query_screens(app)?;
    let primary = screens
        .first()
        .ok_or_else(|| "no primary monitor".to_owned())?;
    let (logical_w, logical_h) = primary.area();
    let empty_pt = to_screen(primary, (logical_w - 20.0, logical_h - 20.0));

    // 1. Backdrop in front, open notes, sample foreground every 10 ms until all layers ready + 1 s.
    let started = Instant::now();
    run_on_main_thread_sync(app, desk::open_notes)?;
    let layers_state = app.state::<Layers>();
    let mut expected_labels = vec!["layer-0-normal".to_owned(), "layer-0-pinned".to_owned()];
    for i in 1..screens.len() {
        expected_labels.push(format!("layer-{i}-pinned"));
    }

    let mut ready_at: Option<Instant> = None;
    let mut ready_elapsed: Option<Duration> = None;
    let mut focus_samples: u32 = 0;
    let mut focus_stolen: u32 = 0;

    loop {
        focus_samples += 1;
        if testing::foreground_window() != Some(backdrop_handle) {
            focus_stolen += 1;
        }
        if ready_at.is_none()
            && layers_state.screens().is_some()
            && expected_labels.iter().all(|l| layers_state.is_ready(l))
        {
            ready_at = Some(Instant::now());
            ready_elapsed = Some(started.elapsed());
        }
        if let Some(at) = ready_at
            && at.elapsed() >= Duration::from_secs(1)
        {
            break;
        }
        if started.elapsed() > layer_test::READY_LIMIT {
            return Err("layers did not become ready in time on reopen".to_owned());
        }
        thread::sleep(Duration::from_millis(10));
    }

    layer_test::record_point(
        points,
        "reopening notes keeps keyboard focus on backdrop",
        "F-NOTE-01/A3",
        None,
        json!({ "stolen": 0 }),
        json!({ "samples": focus_samples, "stolen": focus_stolen }),
        focus_samples > 0 && focus_stolen == 0,
    );

    let ready_ms = ready_elapsed
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0);
    // NFR-01 (< 1.5 s) is recorded for observation without failing the run.
    layer_test::record_point(
        points,
        "time until all layers are ready",
        "NFR-01",
        None,
        json!("< 1500 ms (recorded only)"),
        json!(ready_ms),
        true,
    );

    // 2. F-NOTE-01/A2: live notes equal expected.json.
    let raw = std::fs::read_to_string(dir.join("expected.json"))
        .map_err(|e| format!("read expected.json: {e}"))?;
    let mut expected: Vec<PlacedNote> =
        serde_json::from_str(&raw).map_err(|e| format!("parse expected.json: {e}"))?;
    expected.sort_by_key(|placed| (placed.note.created_at, placed.note.id));
    let live = read_live_notes(app)?;
    let notes_equal = live == expected;
    layer_test::record_point(
        points,
        "reopened live notes equal expected.json",
        "F-NOTE-01/A2",
        None,
        json!("equal to expected.json"),
        if notes_equal {
            json!("equal")
        } else {
            json!({ "expected_count": expected.len(), "actual_count": live.len() })
        },
        notes_equal,
    );

    // 3. F-NOTE-01/A2 as drawn: verify pixels for pinned and normal notes.
    let _ = testing::set_cursor(empty_pt);
    thread::sleep(Duration::from_millis(200));

    let pinned_notes = layers_state.notes_of("layer-0-pinned");
    let normal_notes = layers_state.notes_of("layer-0-normal");
    layer_test::record_point(
        points,
        "reopened layers hold 4 pinned notes and 1 normal note",
        "F-NOTE-01/A2",
        None,
        json!({ "pinned": 4, "normal": 1 }),
        json!({ "pinned": pinned_notes.len(), "normal": normal_notes.len() }),
        pinned_notes.len() == 4 && normal_notes.len() == 1,
    );

    let all_notes: Vec<LayerNote> = pinned_notes
        .iter()
        .chain(normal_notes.iter())
        .cloned()
        .collect();

    for note in &pinned_notes {
        let expected_rgb = paper_rgb(note.color);
        // Left of the text and clear of the next staggered note, which starts 32 px further.
        let top_left = to_screen(primary, (note.x + 10.0, note.y + 48.0));
        let pixel = testing::screen_pixel(top_left);
        layer_test::record_point(
            points,
            &format!("pinned note {} top-left shows paper color", note.id),
            "F-NOTE-01/A2",
            Some(top_left),
            json!(expected_rgb),
            json!(pixel),
            pixel.is_some_and(|c| is_expected_paper(c, note.color)),
        );

        if let Height::Fixed(fixed_h) = note.height {
            let h = f64::from(fixed_h);
            // Sample near top-right and bottom-left corners, staying clear of later staggered notes.
            let top_right = to_screen(primary, (note.x + note.width - 8.0, note.y + 8.0));
            let tr_pixel = testing::screen_pixel(top_right);
            layer_test::record_point(
                points,
                &format!("fixed-size note {} top-right shows paper color", note.id),
                "F-NOTE-01/A2",
                Some(top_right),
                json!(expected_rgb),
                json!(tr_pixel),
                tr_pixel.is_some_and(|c| is_expected_paper(c, note.color)),
            );

            let bottom_left = to_screen(primary, (note.x + 8.0, note.y + h - 8.0));
            let bl_pixel = testing::screen_pixel(bottom_left);
            layer_test::record_point(
                points,
                &format!("fixed-size note {} bottom-left shows paper color", note.id),
                "F-NOTE-01/A2",
                Some(bottom_left),
                json!(expected_rgb),
                json!(bl_pixel),
                bl_pixel.is_some_and(|c| is_expected_paper(c, note.color)),
            );

            for (where_outside, outside_css) in [
                ("30 px right of", (note.x + note.width + 30.0, note.y + 8.0)),
                ("30 px below", (note.x + 8.0, note.y + h + 30.0)),
            ] {
                if !is_covered_by_other(&all_notes, &note.id, outside_css) {
                    let outside_pt = to_screen(primary, outside_css);
                    let out_pixel = testing::screen_pixel(outside_pt);
                    layer_test::record_point(
                        points,
                        &format!(
                            "{where_outside} fixed-size note {} is not its paper color",
                            note.id
                        ),
                        "F-NOTE-01/A2",
                        Some(outside_pt),
                        json!(format!("not near {expected_rgb:?}")),
                        json!(out_pixel),
                        out_pixel.is_some_and(|c| {
                            !layer_test::is_near_within(c, expected_rgb, PAPER_TOLERANCE)
                        }),
                    );
                }
            }
        }
    }

    // Normal note must be hidden behind the backdrop while the backdrop is in front.
    for note in &normal_notes {
        let top_left = to_screen(primary, (note.x + 10.0, note.y + 48.0));
        let behind_pixel = testing::screen_pixel(top_left);
        layer_test::record_point(
            points,
            &format!("normal note {} is behind backdrop initially", note.id),
            "F-NOTE-01/A2",
            Some(top_left),
            json!(layer_test::BACKDROP_COLOR),
            json!(behind_pixel),
            behind_pixel.is_some_and(|c| layer_test::is_near(c, layer_test::BACKDROP_COLOR)),
        );
    }

    layer_test::tell_backdrop(backdrop, "back")?;

    for note in &normal_notes {
        let expected_rgb = paper_rgb(note.color);
        let top_left = to_screen(primary, (note.x + 10.0, note.y + 48.0));
        let shown_pixel = testing::screen_pixel(top_left);
        layer_test::record_point(
            points,
            &format!(
                "normal note {} top-left shows paper color after backdrop goes back",
                note.id
            ),
            "F-NOTE-01/A2",
            Some(top_left),
            json!(expected_rgb),
            json!(shown_pixel),
            shown_pixel.is_some_and(|c| is_expected_paper(c, note.color)),
        );
    }

    Ok(())
}

#[cfg(windows)]
fn query_screens(app: &AppHandle) -> Result<Vec<Screen>, String> {
    let (tx, rx) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(desk::screens(&handle));
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(MAIN_THREAD_LIMIT)
        .map_err(|_| "screens query timed out".to_owned())?
}

#[cfg(windows)]
fn run_on_main_thread_sync(
    app: &AppHandle,
    work: impl FnOnce(&AppHandle) + Send + 'static,
) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        work(&handle);
        let _ = tx.send(());
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(MAIN_THREAD_LIMIT)
        .map_err(|_| "main thread task timed out".to_owned())
}

#[cfg(windows)]
fn with_database<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&mut Notes, fudy_core::SessionId) -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = mpsc::channel();
    app.state::<Database>().spawn(move |core, session| {
        let _ = tx.send(work(core, session));
    });
    rx.recv_timeout(DB_TIMEOUT)
        .map_err(|_| "database request timed out".to_owned())
}

#[cfg(windows)]
fn read_live_notes(app: &AppHandle) -> Result<Vec<PlacedNote>, String> {
    let mut notes = with_database(app, |core, _| {
        core.notes(NoteState::Live).map_err(|e| e.to_string())
    })??
    .notes;
    notes.sort_by_key(|placed| (placed.note.created_at, placed.note.id));
    Ok(notes)
}

#[cfg(windows)]
fn to_screen(screen: &Screen, (x, y): (f64, f64)) -> (i32, i32) {
    (
        (f64::from(screen.area_position.0) + x * screen.scale).floor() as i32,
        (f64::from(screen.area_position.1) + y * screen.scale).floor() as i32,
    )
}

#[cfg(windows)]
fn paper_rgb(color: PaperColor) -> (u8, u8, u8) {
    // Matches `packages/paper/src/tokens.css`.
    match color {
        PaperColor::Cream => (0xf2, 0xe4, 0xb7),
        PaperColor::Peach => (0xf2, 0xd5, 0xce),
        PaperColor::Sage => (0xd5, 0xe5, 0xd5),
        PaperColor::Powder => (0xd4, 0xe2, 0xf0),
        PaperColor::Ivory => (0xea, 0xe7, 0xdf),
    }
}

#[cfg(windows)]
fn color_distance_sq(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let dr = u32::from(a.0.abs_diff(b.0));
    let dg = u32::from(a.1.abs_diff(b.1));
    let db = u32::from(a.2.abs_diff(b.2));
    dr * dr + dg * dg + db * db
}

/// Checks that `pixel` is within `PAPER_TOLERANCE` of `expected` and strictly closer to it than
/// to any other paper color, so neighboring shades cannot masquerade as each other.
#[cfg(windows)]
fn is_expected_paper(pixel: (u8, u8, u8), expected: PaperColor) -> bool {
    let expected_rgb = paper_rgb(expected);
    if !layer_test::is_near_within(pixel, expected_rgb, PAPER_TOLERANCE) {
        return false;
    }
    let expected_dist = color_distance_sq(pixel, expected_rgb);
    layer_test::PAPER_COLORS
        .iter()
        .copied()
        .filter(|&other| other != expected)
        .all(|other| expected_dist < color_distance_sq(pixel, paper_rgb(other)))
}

#[cfg(windows)]
fn is_covered_by_other(notes: &[LayerNote], self_id: &str, point: (f64, f64)) -> bool {
    notes.iter().any(|other| {
        if other.id == self_id {
            return false;
        }
        let other_h = match other.height {
            Height::Fixed(h) => f64::from(h),
            // Conservative upper bound for a single-line auto-height note.
            Height::Auto => 220.0,
        };
        point.0 >= other.x
            && point.0 <= other.x + other.width
            && point.1 >= other.y
            && point.1 <= other.y + other_h
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Result<PathBuf, String>> {
        parse_args(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn parses_note_test_flag() {
        assert_eq!(
            parse(&["--note-test", "notes/100"]),
            Some(Ok(PathBuf::from("notes/100")))
        );
        assert!(matches!(parse(&["--note-test"]), Some(Err(_))));
        assert!(matches!(parse(&["--note-test", ""]), Some(Err(_))));
        assert!(matches!(parse(&["--note-test", "a", "b"]), Some(Err(_))));
        assert!(parse(&["--layer-test", "out"]).is_none());
        assert!(parse(&[]).is_none());
    }
}
