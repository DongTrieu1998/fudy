//! Automated test on real Windows windows (`--layer-test <dir>`), its native backdrop process
//! (`--layer-backdrop`), and manual preview (`--sample-notes <count>`).
//!
//! Compiled only behind the `layer-test` feature. Never opens the user's database, tray, or
//! single-instance plugin.

use std::io::Write;
#[cfg(windows)]
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::{Child, Command, Stdio};
#[cfg(windows)]
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
#[cfg(windows)]
use std::time::{Duration, Instant};

use fudy_core::{Height, PaperColor};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::desk;
use crate::layers::{self, LayerNote, Layers};
use crate::placement::Screen;

const TEST_FLAG: &str = "--layer-test";
const BACKDROP_FLAG: &str = "--layer-backdrop";
const SAMPLE_FLAG: &str = "--sample-notes";

#[cfg(windows)]
const BACKDROP_LABEL: &str = "backdrop";
#[cfg(windows)]
pub(crate) const BACKDROP_TITLE: &str = "fudy-layer-backdrop";
#[cfg(windows)]
pub(crate) const BACKDROP_COLOR: (u8, u8, u8) = (255, 0, 255);
#[cfg(windows)]
pub(crate) const READY_LIMIT: Duration = Duration::from_secs(20);
#[cfg(windows)]
const REBUILD_LIMIT: Duration = Duration::from_secs(10);
#[cfg(windows)]
const CLICK_WAIT: Duration = Duration::from_secs(2);
#[cfg(windows)]
const SHORT_CLICK_WAIT: Duration = Duration::from_millis(500);
#[cfg(windows)]
const VK_A: u16 = 0x41;

pub(crate) const PAPER_COLORS: [PaperColor; 5] = [
    PaperColor::Cream,
    PaperColor::Peach,
    PaperColor::Sage,
    PaperColor::Powder,
    PaperColor::Ivory,
];

pub enum Mode {
    Run(PathBuf),
    Backdrop,
    SampleNotes(usize),
}

/// Writes a test-mode error line to stderr, never to the user's log file.
pub fn report_stderr(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}

/// Parses `--layer-test <dir>`, `--layer-backdrop`, or `--sample-notes <count>`.
pub fn parse_args(mut args: impl Iterator<Item = String>) -> Option<Result<Mode, String>> {
    let first = args.next()?;
    let mode = match first.as_str() {
        TEST_FLAG => args
            .next()
            .filter(|dir| !dir.is_empty())
            .map(|dir| Mode::Run(PathBuf::from(dir)))
            .ok_or_else(|| format!("{TEST_FLAG} needs an output directory")),
        BACKDROP_FLAG => Ok(Mode::Backdrop),
        SAMPLE_FLAG => args
            .next()
            .ok_or_else(|| format!("{SAMPLE_FLAG} needs a note count"))
            .and_then(|raw| {
                raw.parse::<usize>()
                    .map(Mode::SampleNotes)
                    .map_err(|_| "invalid note count".to_owned())
            }),
        _ => return None,
    };
    Some(match args.next() {
        Some(_) => Err("unknown argument".to_owned()),
        None => mode,
    })
}

/// Runs the native magenta backdrop process without Tauri or WebView2.
pub fn run_backdrop() -> i32 {
    #[cfg(windows)]
    {
        match fudy_platform::testing::run_backdrop(BACKDROP_TITLE, BACKDROP_COLOR) {
            Ok(()) => 0,
            Err(error) => {
                report_stderr(&format!("layer_test.backdrop: {error}"));
                1
            }
        }
    }
    #[cfg(not(windows))]
    {
        report_stderr("layer_test.backdrop: unsupported platform");
        1
    }
}

/// Opens `count` sample notes on the primary monitor until the process is ended.
pub fn start_sample_notes(app: &AppHandle, count: usize) -> Result<(), String> {
    let notes = build_sample_notes(app, count)?;
    layers::open(app, primary_screen(app)?, vec![notes])?;
    Ok(())
}

/// Only the primary monitor, so that the test sees the same windows on every machine.
fn primary_screen(app: &AppHandle) -> Result<Vec<Screen>, String> {
    let mut screens = desk::screens(app)?;
    screens.truncate(1);
    Ok(screens)
}

fn height_of(note: &LayerNote) -> f64 {
    match note.height {
        Height::Fixed(height) => f64::from(height),
        // The sample notes all have a height.
        Height::Auto => 0.0,
    }
}

/// Starts the automated layer test on a background thread and exits with its status code.
pub fn start_test(app: &AppHandle, dir: PathBuf) -> Result<(), String> {
    let app = app.clone();
    thread::spawn(move || {
        let code = run(&app, &dir);
        app.state::<Layers>().begin_exit();
        app.exit(code);
    });
    Ok(())
}

fn build_sample_notes(app: &AppHandle, count: usize) -> Result<Vec<LayerNote>, String> {
    let screens = primary_screen(app)?;
    let screen = screens
        .first()
        .ok_or_else(|| "no monitor found".to_owned())?;
    Ok(sample_grid(count, screen.area()))
}

/// Lays out `count` sample notes in a grid with gaps; every second note is pinned.
fn sample_grid(count: usize, (width, height): (f64, f64)) -> Vec<LayerNote> {
    let (note_w, note_h, gap, margin) = if width >= 1450.0 && height >= 680.0 {
        (236, 180, 48.0, 32.0)
    } else {
        (180, 120, 40.0, 24.0)
    };
    let (paper_w, paper_h) = (f64::from(note_w), f64::from(note_h));
    let cols = ((width - margin) / (paper_w + gap)).floor().clamp(1.0, 5.0) as usize;
    (0..count)
        .map(|i| {
            let col = (i % cols) as f64;
            let row = (i / cols) as f64;
            LayerNote {
                id: format!("sample-{i}"),
                x: margin + col * (paper_w + gap),
                y: margin + row * (paper_h + gap),
                width: paper_w,
                height: Height::Fixed(note_h),
                color: PAPER_COLORS[i % PAPER_COLORS.len()],
                pinned: i.is_multiple_of(2),
                title: String::new(),
                body: String::new(),
            }
        })
        .collect()
}

fn run(app: &AppHandle, dir: &Path) -> i32 {
    run_with_report(app, dir, "layer-test.json", execute)
}

/// Writes an unfinished report, runs `body`, saves the final JSON report, and returns the exit
/// code (0 only when `body` succeeded and every recorded point passed).
pub(crate) fn run_with_report(
    app: &AppHandle,
    dir: &Path,
    filename: &str,
    body: impl FnOnce(&AppHandle, &mut Vec<Value>) -> Result<(), String>,
) -> i32 {
    let report_path = dir.join(filename);
    let save = |report: &Value| {
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&report_path, format!("{report:#}\n")))
            .inspect_err(|error| {
                report_stderr(&format!("layer_test.report: {error}"));
            })
    };
    let unfinished = json!({ "passed": false, "error": "the test did not finish" });
    if save(&unfinished).is_err() {
        return 1;
    }

    let mut points = Vec::new();
    let outcome = body(app, &mut points);
    let monitors: Vec<Value> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            json!({
                "scale": m.scale_factor(),
                "position": [m.position().x, m.position().y],
                "size": [m.size().width, m.size().height],
            })
        })
        .collect();
    let passed =
        outcome.is_ok() && !points.is_empty() && points.iter().all(|p| p["passed"] == true);
    let report = json!({
        "passed": passed,
        "error": outcome.err(),
        "os": std::env::consts::OS,
        "monitors": monitors,
        "points": points,
    });
    if save(&report).is_err() {
        return 1;
    }
    i32::from(!passed)
}

#[cfg(not(windows))]
fn execute(_app: &AppHandle, _points: &mut Vec<Value>) -> Result<(), String> {
    Err("layer-test is only supported on Windows".to_owned())
}

#[cfg(windows)]
fn execute(app: &AppHandle, points: &mut Vec<Value>) -> Result<(), String> {
    use fudy_platform::testing;

    let (hit_tx, hit_rx) = mpsc::channel::<String>();
    let (key_tx, key_rx) = mpsc::channel::<()>();
    app.state::<Layers>().set_hit_sender(hit_tx.clone());

    let (mut backdrop, backdrop_ready) = spawn_backdrop(hit_tx, key_tx)?;
    let result = backdrop_ready
        .recv_timeout(READY_LIMIT)
        .map_err(|_| "backdrop did not start".to_owned())
        .and_then(|()| {
            thread::sleep(Duration::from_millis(200));
            let backdrop_handle = testing::find_window(BACKDROP_TITLE)
                .ok_or_else(|| "cannot find backdrop window".to_owned())?;
            run_points(
                app,
                &mut backdrop,
                backdrop_handle,
                &hit_rx,
                &key_rx,
                points,
            )
        });

    let _ = backdrop.kill();
    let _ = backdrop.wait();
    result
}

#[cfg(windows)]
struct PointCtx<'a> {
    backdrop: &'a mut Child,
    hits: &'a Receiver<String>,
    points: &'a mut Vec<Value>,
    origin: (f64, f64),
    scale: f64,
}

#[cfg(windows)]
impl PointCtx<'_> {
    fn to_screen(&self, (x, y): (f64, f64)) -> (i32, i32) {
        (
            (self.origin.0 + x * self.scale).floor() as i32,
            (self.origin.1 + y * self.scale).floor() as i32,
        )
    }

    fn record(
        &mut self,
        name: &str,
        criterion: &str,
        at: Option<(i32, i32)>,
        expected: Value,
        actual: Value,
        passed: bool,
    ) {
        record_point(self.points, name, criterion, at, expected, actual, passed);
    }

    fn drain_hits(&self) {
        while self.hits.try_recv().is_ok() {}
    }

    fn click_expect(&mut self, name: &str, criterion: &str, pt: (i32, i32), expected: &str) {
        self.expect_hit(name, criterion, pt, expected, || {
            fudy_platform::testing::click(pt)
        });
    }

    /// Clicks at `pt`, where the pointer already rests: a broken layer may be back before a
    /// pointer that still has to move there.
    fn click_here_expect(&mut self, name: &str, criterion: &str, pt: (i32, i32), expected: &str) {
        self.expect_hit(
            name,
            criterion,
            pt,
            expected,
            fudy_platform::testing::left_click,
        );
    }

    fn expect_hit(
        &mut self,
        name: &str,
        criterion: &str,
        pt: (i32, i32),
        expected: &str,
        click: impl FnOnce() -> Result<(), fudy_platform::PlatformError>,
    ) {
        self.drain_hits();
        match click() {
            Ok(()) => {
                let actual = self.hits.recv_timeout(CLICK_WAIT).ok();
                let passed = actual.as_deref() == Some(expected);
                self.record(
                    name,
                    criterion,
                    Some(pt),
                    json!(expected),
                    json!(actual),
                    passed,
                );
            }
            Err(error) => {
                self.record(
                    name,
                    criterion,
                    Some(pt),
                    json!(expected),
                    json!(error.to_string()),
                    false,
                );
            }
        }
        thread::sleep(Duration::from_millis(150));
    }

    fn jump_click_expect(
        &mut self,
        name: &str,
        criterion: &str,
        pt: (i32, i32),
        delay: Duration,
        expected: &str,
        allow_none: bool,
    ) {
        self.drain_hits();
        let wait = if allow_none {
            SHORT_CLICK_WAIT
        } else {
            CLICK_WAIT
        };
        let expected_label = if allow_none {
            format!("{expected} or none")
        } else {
            expected.to_owned()
        };
        match fudy_platform::testing::jump_click(pt, delay) {
            Ok(()) => {
                let actual = self.hits.recv_timeout(wait).ok();
                let passed = if allow_none {
                    actual.as_deref() == Some(expected) || actual.is_none()
                } else {
                    actual.as_deref() == Some(expected)
                };
                self.record(
                    name,
                    criterion,
                    Some(pt),
                    json!(expected_label),
                    json!(actual),
                    passed,
                );
            }
            Err(error) => {
                self.record(
                    name,
                    criterion,
                    Some(pt),
                    json!(expected_label),
                    json!(error.to_string()),
                    false,
                );
            }
        }
        thread::sleep(Duration::from_millis(150));
    }

    fn tell_backdrop(&mut self, order: &str) -> Result<(), String> {
        tell_backdrop(self.backdrop, order)
    }
}

#[cfg(windows)]
pub(crate) fn record_point(
    points: &mut Vec<Value>,
    name: &str,
    criterion: &str,
    at: Option<(i32, i32)>,
    expected: Value,
    actual: Value,
    passed: bool,
) {
    points.push(json!({
        "name": name,
        "criterion": criterion,
        "at": at.map(|(x, y)| [x, y]),
        "expected": expected,
        "actual": actual,
        "passed": passed,
    }));
}

#[cfg(windows)]
pub(crate) fn tell_backdrop(backdrop: &mut Child, order: &str) -> Result<(), String> {
    let stdin = backdrop
        .stdin
        .as_mut()
        .ok_or_else(|| "backdrop stdin closed".to_owned())?;
    writeln!(stdin, "{order}")
        .and_then(|()| stdin.flush())
        .map_err(|e| format!("backdrop {order}: {e}"))?;
    thread::sleep(Duration::from_millis(300));
    Ok(())
}

#[cfg(windows)]
fn run_points(
    app: &AppHandle,
    backdrop: &mut Child,
    backdrop_handle: fudy_platform::overlay::WindowHandle,
    hits: &Receiver<String>,
    keys: &Receiver<()>,
    points: &mut Vec<Value>,
) -> Result<(), String> {
    use fudy_platform::testing;

    let monitor = app
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "no primary monitor".to_owned())?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let logical_w = f64::from(area.size.width) / scale;
    let logical_h = f64::from(area.size.height) / scale;

    let notes = sample_grid(10, (logical_w, logical_h));
    let pinned_note = notes
        .iter()
        .find(|n| n.pinned)
        .cloned()
        .ok_or_else(|| "no pinned sample note".to_owned())?;
    let normal_note = notes
        .iter()
        .find(|n| !n.pinned)
        .cloned()
        .ok_or_else(|| "no normal sample note".to_owned())?;
    let rightmost_normal = notes
        .iter()
        .filter(|n| !n.pinned)
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .cloned()
        .unwrap_or_else(|| normal_note.clone());

    let mut ctx = PointCtx {
        backdrop,
        hits,
        points,
        origin: (f64::from(area.position.x), f64::from(area.position.y)),
        scale,
    };

    // Point 1 (F-NOTE-01/A3): opening 10 notes never steals foreground focus from the backdrop.
    let labels = layers::open(app, primary_screen(app)?, vec![notes.clone()])?;
    let layers_state = app.state::<Layers>();
    let started = Instant::now();
    let mut ready_at: Option<Instant> = None;
    let mut focus_samples: u32 = 0;
    let mut focus_stolen: u32 = 0;

    loop {
        focus_samples += 1;
        if testing::foreground_window() != Some(backdrop_handle) {
            focus_stolen += 1;
        }
        if ready_at.is_none() && labels.iter().all(|l| layers_state.is_ready(l)) {
            ready_at = Some(Instant::now());
        }
        if let Some(at) = ready_at
            && at.elapsed() >= Duration::from_secs(1)
        {
            break;
        }
        if started.elapsed() > READY_LIMIT {
            return Err("layers did not become ready in time".to_owned());
        }
        thread::sleep(Duration::from_millis(10));
    }

    ctx.record(
        "opening 10 notes keeps keyboard focus on backdrop",
        "F-NOTE-01/A3",
        None,
        json!({ "stolen": 0 }),
        json!({ "samples": focus_samples, "stolen": focus_stolen }),
        focus_samples > 0 && focus_stolen == 0,
    );

    while keys.try_recv().is_ok() {}
    let key_sent = testing::press_key(VK_A);
    let key_arrived = key_sent.is_ok() && keys.recv_timeout(CLICK_WAIT).is_ok();
    ctx.record(
        "synthetic key press reaches backdrop",
        "F-NOTE-01/A3",
        None,
        json!("key"),
        json!(if key_arrived { "key" } else { "none" }),
        key_arrived,
    );

    // Point 2: at most two layer windows per monitor; each is visible, tool window, not app window.
    let monitor_count = app.available_monitors().map_err(|e| e.to_string())?.len();
    let real_layer_windows: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|label| layers::is_layer_label(label))
        .cloned()
        .collect();
    ctx.record(
        "at most two layer windows per monitor",
        "layer-window-count",
        None,
        json!(format!("<= {}", monitor_count * 2)),
        json!(real_layer_windows.len()),
        real_layer_windows.len() <= monitor_count * 2 && real_layer_windows.len() == 2,
    );

    for label in &real_layer_windows {
        let state = layers_state.handle(label).map(testing::window_state);
        let passed = state.is_some_and(|s| s.visible && s.tool_window && !s.app_window);
        let actual = state.map(|s| {
            json!({
                "visible": s.visible,
                "tool_window": s.tool_window,
                "app_window": s.app_window,
                "iconic": s.iconic,
            })
        });
        ctx.record(
            &format!("{label} is visible tool window and not app window"),
            "layer-window-style",
            None,
            json!({ "visible": true, "tool_window": true, "app_window": false }),
            json!(actual),
            passed,
        );
    }

    let pinned_label = "layer-0-pinned";
    let normal_label = "layer-0-normal";
    // Right of the last row, which is never full or leaves room below it.
    let empty_css = (logical_w - 20.0, logical_h - 20.0);
    let empty_pt = ctx.to_screen(empty_css);
    let gap_css = (
        (pinned_note.x + pinned_note.width + normal_note.x) / 2.0,
        pinned_note.y + height_of(&pinned_note) / 2.0,
    );
    let gap_pt = ctx.to_screen(gap_css);
    // In the half that the backdrop keeps, above the papers and their shadows.
    let above_pt = ctx.to_screen((gap_css.0, 6.0));

    // Point 3 (F-NOTE-01/A4): hit testing on pinned and normal notes + drawing check.
    let check_note_hits = |ctx: &mut PointCtx<'_>,
                           note: &LayerNote,
                           label: &str,
                           kind: &str,
                           back_before_outside: bool|
     -> Result<(), String> {
        let inside_points = [
            (
                "centre",
                (note.x + note.width / 2.0, note.y + height_of(note) / 2.0),
            ),
            ("inside top edge", (note.x + note.width / 2.0, note.y + 4.0)),
            (
                "inside bottom edge",
                (note.x + note.width / 2.0, note.y + height_of(note) - 4.0),
            ),
            (
                "inside left edge",
                (note.x + 4.0, note.y + height_of(note) / 2.0),
            ),
            (
                "inside right edge",
                (note.x + note.width - 4.0, note.y + height_of(note) / 2.0),
            ),
        ];
        for (part, css) in inside_points {
            let pt = ctx.to_screen(css);
            ctx.click_expect(&format!("{kind} note: {part}"), "F-NOTE-01/A4", pt, label);
        }
        let outside_points = [
            (
                "shadow below",
                ctx.to_screen((note.x + note.width / 2.0, note.y + height_of(note) + 10.0)),
            ),
            (
                "shadow right",
                ctx.to_screen((note.x + note.width + 10.0, note.y + height_of(note) / 2.0)),
            ),
            ("gap between notes", gap_pt),
            ("empty part", empty_pt),
        ];
        for (part, pt) in outside_points {
            if back_before_outside {
                ctx.tell_backdrop("back")?;
            }
            ctx.click_expect(
                &format!("{kind} note: {part}"),
                "F-NOTE-01/A4",
                pt,
                BACKDROP_LABEL,
            );
        }
        Ok(())
    };

    check_note_hits(&mut ctx, &pinned_note, pinned_label, "pinned", false)?;
    ctx.tell_backdrop("back")?;
    check_note_hits(&mut ctx, &normal_note, normal_label, "normal", true)?;

    // Drawing check: move cursor away so layers are transparent, then sample pixels.
    let _ = testing::set_cursor(empty_pt);
    thread::sleep(Duration::from_millis(200));
    let pinned_center = ctx.to_screen((
        pinned_note.x + pinned_note.width / 2.0,
        pinned_note.y + height_of(&pinned_note) / 2.0,
    ));
    let paper_pixel = testing::screen_pixel(pinned_center);
    ctx.record(
        "paper is drawn",
        "F-NOTE-01/A4",
        Some(pinned_center),
        json!("paper colour"),
        json!(paper_pixel),
        paper_pixel.is_some_and(is_paper_color),
    );
    let empty_pixel = testing::screen_pixel(empty_pt);
    ctx.record(
        "empty part shows backdrop",
        "F-NOTE-01/A4",
        Some(empty_pt),
        json!(BACKDROP_COLOR),
        json!(empty_pixel),
        empty_pixel.is_some_and(|c| is_near(c, BACKDROP_COLOR)),
    );

    // Point 4 (section 5): cursor-jump hook flips WS_EX_TRANSPARENT before any press,
    // and jump clicks succeed at delays 0, 5, 100, 1000 ms for three rounds each.
    if let Some(pinned_handle) = layers_state.handle(pinned_label) {
        let _ = testing::set_cursor(pinned_center);
        thread::sleep(Duration::from_millis(100));
        let on_paper_state = testing::window_state(pinned_handle);
        ctx.record(
            "cursor jump onto paper clears WS_EX_TRANSPARENT before press",
            "cursor-hook",
            Some(pinned_center),
            json!({ "transparent": false }),
            json!({ "transparent": on_paper_state.transparent }),
            !on_paper_state.transparent,
        );

        let _ = testing::set_cursor(empty_pt);
        thread::sleep(Duration::from_millis(100));
        let beside_state = testing::window_state(pinned_handle);
        ctx.record(
            "cursor jump beside paper sets WS_EX_TRANSPARENT before press",
            "cursor-hook",
            Some(empty_pt),
            json!({ "transparent": true }),
            json!({ "transparent": beside_state.transparent }),
            beside_state.transparent,
        );
    }

    for delay_ms in [0u64, 5, 100, 1000] {
        let delay = Duration::from_millis(delay_ms);
        let allow_none = delay_ms < 100;
        for round in 1..=3 {
            ctx.jump_click_expect(
                &format!("jump click onto pinned note ({delay_ms} ms, round {round})"),
                "cursor-hook",
                pinned_center,
                delay,
                pinned_label,
                allow_none,
            );
            ctx.jump_click_expect(
                &format!("jump click beside note ({delay_ms} ms, round {round})"),
                "cursor-hook",
                empty_pt,
                delay,
                BACKDROP_LABEL,
                allow_none,
            );
        }
    }

    // Idle CPU check (NFR-05): with pointer resting beside the papers, process CPU over 10 s
    // divided by 10 s and logical processors must stay under 0.5%.
    let _ = testing::set_cursor(empty_pt);
    thread::sleep(Duration::from_millis(200));
    let cpu_before = testing::process_cpu_time().map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_secs(10));
    let cpu_after = testing::process_cpu_time().map_err(|e| e.to_string())?;
    let logical_cpus = thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1) as f64;
    let cpu_percent =
        (cpu_after.saturating_sub(cpu_before).as_secs_f64() / 10.0 / logical_cpus) * 100.0;
    ctx.record(
        "idle CPU usage over 10 s",
        "NFR-05",
        None,
        json!("< 0.5%"),
        json!(cpu_percent),
        cpu_percent < 0.5,
    );

    // Layer stacking (layer-stack) with backdrop covering the left half.
    ctx.tell_backdrop("half")?;
    ctx.tell_backdrop("front")?;
    let normal_right_center = ctx.to_screen((
        rightmost_normal.x + rightmost_normal.width / 2.0,
        rightmost_normal.y + height_of(&rightmost_normal) / 2.0,
    ));
    let backdrop_mid_x = area.position.x + (area.size.width as i32) / 2;
    let in_free_half = normal_right_center.0 > backdrop_mid_x;

    ctx.click_expect(
        "stack: click backdrop in gap on its half",
        "layer-stack",
        gap_pt,
        BACKDROP_LABEL,
    );
    let stack_under_backdrop = layers_state
        .handle(pinned_label)
        .zip(layers_state.handle(normal_label))
        .ok_or_else(|| "missing layer handle".to_owned())
        .and_then(|(pinned_h, normal_h)| {
            testing::stack_places(&[pinned_h, normal_h], BACKDROP_TITLE).map_err(|e| e.to_string())
        });
    match stack_under_backdrop {
        Ok(places) => {
            let passed = places.len() == 3 && places[0] < places[2] && places[2] < places[1];
            ctx.record(
                "stack: pinned above backdrop, normal below backdrop",
                "layer-stack",
                None,
                json!("pinned < backdrop < normal"),
                json!(places),
                passed,
            );
        }
        Err(error) => {
            ctx.record(
                "stack: pinned above backdrop, normal below backdrop",
                "layer-stack",
                None,
                json!("pinned < backdrop < normal"),
                json!(error),
                false,
            );
        }
    }

    if in_free_half {
        ctx.click_expect(
            "stack: click rightmost normal note in free half",
            "layer-stack",
            normal_right_center,
            normal_label,
        );
    } else {
        ctx.record(
            "stack: click rightmost normal note in free half",
            "layer-stack",
            Some(normal_right_center),
            json!(format!("x > {backdrop_mid_x}")),
            json!(normal_right_center.0),
            false,
        );
    }
    let stack_normal_raised = layers_state
        .handle(pinned_label)
        .zip(layers_state.handle(normal_label))
        .ok_or_else(|| "missing layer handle".to_owned())
        .and_then(|(pinned_h, normal_h)| {
            testing::stack_places(&[pinned_h, normal_h], BACKDROP_TITLE).map_err(|e| e.to_string())
        });
    match stack_normal_raised {
        Ok(places) => {
            let passed =
                in_free_half && places.len() == 3 && places[0] < places[1] && places[1] < places[2];
            ctx.record(
                "stack: pinned above normal above backdrop",
                "layer-stack",
                None,
                json!("pinned < normal < backdrop"),
                json!(places),
                passed,
            );
        }
        Err(error) => {
            ctx.record(
                "stack: pinned above normal above backdrop",
                "layer-stack",
                None,
                json!("pinned < normal < backdrop"),
                json!(error),
                false,
            );
        }
    }

    // Point 5: Win+D twice leaves both pinned and normal notes visible and clickable.
    let win_d_ok = testing::press_win_d().is_ok() && wait_backdrop_at(above_pt, false) && {
        thread::sleep(Duration::from_millis(400));
        testing::press_win_d().is_ok() && wait_backdrop_at(above_pt, true)
    };
    thread::sleep(Duration::from_millis(400));
    ctx.record(
        "Win+D twice completes",
        "win-d",
        Some(above_pt),
        json!(true),
        json!(win_d_ok),
        win_d_ok,
    );
    let pinned_after_wind = testing::screen_pixel(pinned_center);
    ctx.record(
        "Win+D twice: pinned note still drawn",
        "win-d",
        Some(pinned_center),
        json!("paper colour"),
        json!(pinned_after_wind),
        pinned_after_wind.is_some_and(is_paper_color),
    );
    let normal_after_wind = testing::screen_pixel(normal_right_center);
    ctx.record(
        "Win+D twice: normal note still drawn",
        "win-d",
        Some(normal_right_center),
        json!("paper colour"),
        json!(normal_after_wind),
        normal_after_wind.is_some_and(is_paper_color),
    );
    ctx.click_expect(
        "Win+D twice: pinned note clickable",
        "win-d",
        pinned_center,
        pinned_label,
    );
    ctx.click_expect(
        "Win+D twice: normal note clickable",
        "win-d",
        normal_right_center,
        normal_label,
    );
    ctx.tell_backdrop("full")?;

    // Point 6a: crash the pinned layer page -> clears at once, clicks pass through, rebuilds in 10 s.
    let expected_pinned_notes = layers_state.notes_of(pinned_label);
    let old_pinned_gen = layers_state.generation(pinned_label).unwrap_or(0);
    let old_pinned_handle = layers_state.handle(pinned_label);
    let _ = testing::set_cursor(pinned_center);
    thread::sleep(Duration::from_millis(200));
    if let Some(window) = app.get_webview_window(pinned_label) {
        let _ = window.with_webview(|wv| {
            let _ = testing::crash_page(&wv.controller());
        });
    }
    wait_until(Duration::from_secs(3), || {
        !layers_state.is_ready(pinned_label)
    });
    match old_pinned_handle {
        Some(handle) => {
            let state = testing::window_state(handle);
            ctx.record(
                "broken pinned layer is see-through or gone at once",
                "layer-rebuild",
                None,
                json!({ "transparent_or_gone": true }),
                json!({ "transparent": state.transparent, "visible": state.visible }),
                state.transparent || !state.visible,
            );
        }
        None => {
            ctx.record(
                "broken pinned layer is see-through or gone at once",
                "layer-rebuild",
                None,
                json!({ "transparent_or_gone": true }),
                json!("missing handle"),
                false,
            );
        }
    }
    ctx.click_here_expect(
        "broken pinned layer lets click through to backdrop",
        "layer-rebuild",
        pinned_center,
        BACKDROP_LABEL,
    );
    let pinned_rebuilt = wait_until(REBUILD_LIMIT, || {
        layers_state.generation(pinned_label).unwrap_or(0) > old_pinned_gen
            && layers_state.is_ready(pinned_label)
    });
    let same_pinned_notes = layers_state.notes_of(pinned_label) == expected_pinned_notes;
    ctx.record(
        "crashed pinned layer rebuilds within 10 s with same notes",
        "layer-rebuild",
        None,
        json!({ "ready": true, "same_notes": true }),
        json!({ "ready": pinned_rebuilt, "same_notes": same_pinned_notes }),
        pinned_rebuilt && same_pinned_notes,
    );
    let _ = testing::set_cursor(empty_pt);
    thread::sleep(Duration::from_millis(200));
    for note in &expected_pinned_notes {
        let centre = ctx.to_screen((note.x + note.width / 2.0, note.y + height_of(note) / 2.0));
        let pixel = testing::screen_pixel(centre);
        ctx.record(
            &format!("rebuilt pinned note {} is drawn", note.id),
            "layer-rebuild",
            Some(centre),
            json!("paper colour"),
            json!(pixel),
            pixel.is_some_and(is_paper_color),
        );
    }
    ctx.click_expect(
        "rebuilt pinned layer receives clicks",
        "layer-rebuild",
        pinned_center,
        pinned_label,
    );

    // Point 6b: destroy the normal layer window -> clicks pass through while broken, rebuilds in 10 s.
    let normal_center = ctx.to_screen((
        normal_note.x + normal_note.width / 2.0,
        normal_note.y + height_of(&normal_note) / 2.0,
    ));
    let expected_normal_notes = layers_state.notes_of(normal_label);
    let old_normal_gen = layers_state.generation(normal_label).unwrap_or(0);
    let _ = testing::set_cursor(normal_center);
    thread::sleep(Duration::from_millis(200));
    if let Some(window) = app.get_webview_window(normal_label) {
        let _ = window.destroy();
    }
    wait_until(Duration::from_secs(3), || {
        !layers_state.is_ready(normal_label)
    });
    ctx.click_here_expect(
        "destroyed normal layer lets click through to backdrop",
        "layer-rebuild",
        normal_center,
        BACKDROP_LABEL,
    );
    let normal_rebuilt = wait_until(REBUILD_LIMIT, || {
        layers_state.generation(normal_label).unwrap_or(0) > old_normal_gen
            && layers_state.is_ready(normal_label)
    });
    let same_normal_notes = layers_state.notes_of(normal_label) == expected_normal_notes;
    ctx.record(
        "destroyed normal layer rebuilds within 10 s with same notes",
        "layer-rebuild",
        None,
        json!({ "ready": true, "same_notes": true }),
        json!({ "ready": normal_rebuilt, "same_notes": same_normal_notes }),
        normal_rebuilt && same_normal_notes,
    );
    ctx.tell_backdrop("back")?;
    let _ = testing::set_cursor(empty_pt);
    thread::sleep(Duration::from_millis(200));
    for note in &expected_normal_notes {
        let centre = ctx.to_screen((note.x + note.width / 2.0, note.y + height_of(note) / 2.0));
        let pixel = testing::screen_pixel(centre);
        ctx.record(
            &format!("rebuilt normal note {} is drawn", note.id),
            "layer-rebuild",
            Some(centre),
            json!("paper colour"),
            json!(pixel),
            pixel.is_some_and(is_paper_color),
        );
    }
    ctx.click_expect(
        "rebuilt normal layer receives clicks",
        "layer-rebuild",
        normal_center,
        normal_label,
    );

    Ok(())
}

#[cfg(windows)]
pub(crate) fn spawn_backdrop(
    hits: Sender<String>,
    keys: Sender<()>,
) -> Result<(Child, Receiver<()>), String> {
    let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg(BACKDROP_FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start backdrop: {e}"))?;
    let out = child
        .stdout
        .take()
        .ok_or_else(|| "backdrop has no stdout".to_owned())?;
    let (ready_tx, ready_rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            match line.trim() {
                "ready" => {
                    let _ = ready_tx.send(());
                }
                "hit" => {
                    let _ = hits.send(BACKDROP_LABEL.to_owned());
                }
                "key" => {
                    let _ = keys.send(());
                }
                _ => {}
            }
        }
    });
    Ok((child, ready_rx))
}

#[cfg(windows)]
fn wait_until(limit: Duration, condition: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < limit {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(30));
    }
    condition()
}

#[cfg(windows)]
fn wait_backdrop_at(point: (i32, i32), present: bool) -> bool {
    wait_until(Duration::from_secs(3), || {
        fudy_platform::testing::screen_pixel(point)
            .is_some_and(|c| is_near(c, BACKDROP_COLOR) == present)
    })
}

#[cfg(windows)]
fn is_paper_color((r, g, b): (u8, u8, u8)) -> bool {
    r.min(g).min(b) > 150
}

#[cfg(windows)]
pub(crate) fn is_near(a: (u8, u8, u8), b: (u8, u8, u8)) -> bool {
    is_near_within(a, b, 7)
}

#[cfg(windows)]
pub(crate) fn is_near_within(a: (u8, u8, u8), b: (u8, u8, u8), tolerance: u8) -> bool {
    a.0.abs_diff(b.0)
        .max(a.1.abs_diff(b.1))
        .max(a.2.abs_diff(b.2))
        <= tolerance
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Result<Mode, String>> {
        parse_args(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn parses_layer_test_flags() {
        assert!(matches!(
            parse(&["--layer-test", "out"]),
            Some(Ok(Mode::Run(_)))
        ));
        assert!(matches!(parse(&["--layer-test"]), Some(Err(_))));
        assert!(matches!(
            parse(&["--layer-backdrop"]),
            Some(Ok(Mode::Backdrop))
        ));
        assert!(matches!(
            parse(&["--sample-notes", "10"]),
            Some(Ok(Mode::SampleNotes(10)))
        ));
        assert!(parse(&[]).is_none());
    }

    #[test]
    fn sample_grid_alternates_pinned_and_leaves_gaps() {
        let notes = sample_grid(10, (1920.0, 1040.0));
        assert_eq!(notes.len(), 10);
        assert!(notes[0].pinned);
        assert!(!notes[1].pinned);
        assert!(notes[1].x > notes[0].x + notes[0].width);
    }
}
