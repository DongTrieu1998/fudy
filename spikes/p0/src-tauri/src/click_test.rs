//! `--click-test <dir>`: clicks at known points around the notes with synthetic
//! input and writes down which window really got each click, to
//! `<dir>/click-test.json`. The window underneath belongs to a second process of
//! this app, as another program's window would.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::webview::PageLoadEvent;
use tauri::window::Color;
use tauri::{AppHandle, Manager, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::args::Approach;
use crate::layout::{MARGIN_LEFT, MARGIN_TOP, WINDOW};
use crate::scene::{self, Scene};

const RUN_FLAG: &str = "--click-test";
const BACKDROP_FLAG: &str = "--click-backdrop";
const BACKDROP: &str = "backdrop";
const BACKDROP_COLOUR: (u8, u8, u8) = (255, 0, 255);
const LOAD_TIMEOUT: Duration = Duration::from_secs(60);
const LISTEN: &str =
    "addEventListener('pointerdown', () => window.__TAURI__.core.invoke('click_seen'), true)";

static HITS: OnceLock<Sender<String>> = OnceLock::new();

pub enum Mode {
    Run(PathBuf),
    Backdrop,
}

/// Is the app asked to test clicks, or to be the window underneath?
pub fn requested(mut args: impl Iterator<Item = String>) -> Option<Result<Mode, String>> {
    let mode = match args.next()?.as_str() {
        RUN_FLAG => args
            .next()
            .filter(|dir| !dir.is_empty())
            .map(|dir| Mode::Run(dir.into()))
            .ok_or_else(|| format!("{RUN_FLAG} needs an output directory")),
        BACKDROP_FLAG => Ok(Mode::Backdrop),
        _ => return None,
    };
    Some(match args.next() {
        Some(extra) => Err(format!("unknown argument: {extra}")),
        None => mode,
    })
}

/// A window was clicked.
#[tauri::command]
pub fn click_seen(window: WebviewWindow) {
    if window.label() == BACKDROP {
        say("hit");
    } else if let Some(hits) = HITS.get() {
        let _ = hits.send(window.label().to_string());
    }
}

/// A line to the process that started this one.
fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

pub fn start(app: &AppHandle, mode: Mode) -> Result<(), String> {
    match mode {
        Mode::Backdrop => backdrop(app),
        Mode::Run(dir) => {
            // Without any window left, between the two approaches, the app would quit.
            WebviewWindowBuilder::new(app, "keeper", WebviewUrl::App("backdrop.html".into()))
                .visible(false)
                .build()
                .map_err(|e| e.to_string())?;
            let app = app.clone();
            std::thread::spawn(move || {
                let code = run(&app, &dir);
                app.exit(code);
            });
            Ok(())
        }
    }
}

/// Covers the primary monitor and reports every click it gets.
fn backdrop(app: &AppHandle) -> Result<(), String> {
    let monitor = app
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("no monitor found")?;
    let area = monitor.work_area();
    // A little short (two, so it survives a scale of 2): openbox takes an undecorated window exactly as large as
    // the screen for a full screen one, and a click lifts it above the notes.
    let size = PhysicalSize::new(area.size.width, area.size.height - 2);
    let (red, green, blue) = BACKDROP_COLOUR;
    let window = WebviewWindowBuilder::new(app, BACKDROP, WebviewUrl::App("backdrop.html".into()))
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .background_color(Color(red, green, blue, 255))
        .initialization_script(LISTEN)
        .on_page_load(|_, page| {
            if page.event() == PageLoadEvent::Finished {
                say("ready");
            }
        })
        .build()
        .map_err(|e| e.to_string())?;
    window
        .set_position(area.position)
        .and_then(|()| window.set_size(size))
        // Leaves it above the other ordinary windows, but where no click can
        // raise it over the notes, which stay always on top.
        .and_then(|()| window.set_always_on_top(false))
        .map_err(|e| e.to_string())?;
    // Ends with the process that started it, even if that one is killed.
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        app.exit(0);
    });
    Ok(())
}

fn spawn_backdrop(hits: Sender<String>) -> Result<(Child, Receiver<()>), String> {
    let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg(BACKDROP_FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start the backdrop: {e}"))?;
    let out = child.stdout.take().ok_or("the backdrop has no output")?;
    let (ready, is_ready) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = match line.as_str() {
                "ready" => ready.send(()).map_err(drop),
                "hit" => hits.send(BACKDROP.to_string()).map_err(drop),
                _ => Ok(()),
            };
        }
    });
    Ok((child, is_ready))
}

/// The exit code: 0 only if every point was tried and reached the right window.
fn run(app: &AppHandle, dir: &Path) -> i32 {
    let report_path = dir.join("click-test.json");
    let save = |report: &Value| {
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&report_path, format!("{report:#}\n")))
            .inspect_err(|error| crate::log(&format!("cannot write the report: {error}")))
    };
    // First of all: no clicking for a report that cannot be written, and no
    // report of an earlier run left to be read as this one's.
    let unfinished = json!({ "passed": false, "error": "the test did not finish" });
    if save(&unfinished).is_err() {
        return 1;
    }
    let mut points = Vec::new();
    let outcome = test(app, &mut points);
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
    let passed = outcome.is_ok() && points.iter().all(|p| p["passed"] == true);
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
    crate::log(&format!("{report:#}"));
    i32::from(!passed)
}

fn test(app: &AppHandle, points: &mut Vec<Value>) -> Result<(), String> {
    if !cfg!(any(windows, target_os = "linux")) {
        return Err("clicks are not let through on this system".to_string());
    }
    if cfg!(target_os = "linux") {
        Command::new("xdotool")
            .arg("version")
            .stdout(Stdio::null())
            .status()
            .map_err(|e| format!("cannot run xdotool: {e}"))?;
    }
    let (send, hits) = mpsc::channel();
    let _ = HITS.set(send.clone());
    let (mut child, ready) = spawn_backdrop(send)?;
    let result = ready
        .recv_timeout(LOAD_TIMEOUT)
        .map_err(|_| "the backdrop did not load".to_string())
        .and_then(|()| {
            [Approach::Windows, Approach::Overlay]
                .into_iter()
                .try_for_each(|approach| test_approach(app, approach, &hits, points))
        });
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn test_approach(
    app: &AppHandle,
    approach: Approach,
    hits: &Receiver<String>,
    points: &mut Vec<Value>,
) -> Result<(), String> {
    let state = app.state::<Scene>();
    let smoke = app.state::<crate::Smoke>();
    let request = state.request();
    // Two notes on every monitor, so the primary one has a gap between them.
    let count = 2 * app.available_monitors().map_err(|e| e.to_string())?.len() as u32;
    let plans = state.plan(app, approach, count.min(30), request)?;
    smoke.expect(plans.iter().map(|p| p.label.clone()));
    scene::open(app, &plans, true, request).map_err(|e| e.to_string())?;
    // A window is ready once its outlines are in place.
    let asked = Instant::now();
    while !smoke.pending.lock().map_err(|e| e.to_string())?.is_empty() {
        if asked.elapsed() > LOAD_TIMEOUT {
            return Err(format!("{approach:?}: the notes did not load"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    // The two papers on the primary monitor: window, and rectangle of the paper
    // on screen. Worked out from the layout, not from the outlines under test.
    let mut papers = Vec::new();
    for plan in &plans {
        let window = app
            .get_webview_window(&plan.label)
            .ok_or("a note window is gone")?;
        window.eval(LISTEN).map_err(|e| e.to_string())?;
        let origin = window.inner_position().map_err(|e| e.to_string())?;
        let scale = window.scale_factor().map_err(|e| e.to_string())?;
        for (note, x, y) in state.notes_of(&plan.label).unwrap_or_default() {
            if note % (count / 2) == 0 {
                let corner = (
                    f64::from(origin.x) + x * scale,
                    f64::from(origin.y) + y * scale,
                );
                papers.push((note, plan.label.clone(), corner, scale));
            }
        }
    }
    papers.sort_by_key(|p| p.0);
    let [first, second] = papers.as_slice() else {
        return Err(format!("{approach:?}: expected two papers to aim at"));
    };
    std::thread::sleep(Duration::from_secs(2));

    let size = (WINDOW.0 - MARGIN_LEFT - 22.0, WINDOW.1 - MARGIN_TOP - 28.0);
    // A point given in CSS pixels from the corner of a paper.
    let at = |paper: &(u32, String, (f64, f64), f64), x: f64, y: f64| {
        let (_, _, corner, scale) = paper;
        (
            (corner.0 + x * scale).floor() as i32,
            (corner.1 + y * scale).floor() as i32,
        )
    };
    // Halfway between the two papers, if they ended up side by side.
    let gap = (second.2.0 - first.2.0) / first.3 - size.0;
    let mut aims = vec![
        ("paper centre", Some(at(first, 120.0, 100.0)), Some(first)),
        (
            "paper near its bottom edge",
            Some(at(first, 120.0, 194.0)),
            Some(first),
        ),
        ("shadow below", Some(at(first, 120.0, 210.0)), None),
        ("shadow to the right", Some(at(first, 249.0, 130.0)), None),
        ("curled corner", Some(at(first, 237.0, 197.0)), None),
        (
            "other paper centre",
            Some(at(second, 120.0, 100.0)),
            Some(second),
        ),
        (
            "paper again, after clicks underneath",
            Some(at(first, 60.0, 60.0)),
            Some(first),
        ),
    ];
    if approach == Approach::Overlay {
        let between = (gap > 4.0).then(|| at(first, size.0 + gap / 2.0, 100.0));
        aims.push(("gap between notes", between, None));
        aims.push((
            "empty part of the overlay",
            Some(at(first, 120.0, 300.0)),
            None,
        ));
    }

    for (name, point, paper) in aims {
        let expected = paper.map_or(BACKDROP, |p| p.1.as_str());
        let mut entry = json!({
            "approach": format!("{approach:?}"),
            "point": name,
            "at": point.map(|p| [p.0, p.1]),
            "scale": first.3,
            "expected": expected,
        });
        match point.ok_or("the papers overlap, so there is no gap".to_string()) {
            Ok(point) => {
                while hits.try_recv().is_ok() {}
                match click(point) {
                    Ok(()) => {
                        let actual = hits.recv_timeout(Duration::from_secs(3)).ok();
                        entry["passed"] = json!(actual.as_deref() == Some(expected));
                        entry["actual"] = json!(actual);
                    }
                    Err(error) => entry["notTried"] = json!(error),
                }
            }
            Err(reason) => entry["notTried"] = json!(reason),
        }
        points.push(entry);
        // Long enough that two clicks are not taken for a double click.
        std::thread::sleep(Duration::from_millis(700));
    }
    // With the pointer elsewhere the window is see-through to the mouse. It must
    // still be drawn, and what it leaves empty must still show what is underneath.
    let empty = match approach {
        // The margin above the shadow.
        Approach::Windows => at(first, -8.0, -2.0),
        Approach::Overlay => at(first, 120.0, 300.0),
    };
    check_drawing(
        approach,
        at(first, 120.0, 100.0),
        empty,
        at(first, 120.0, 300.0),
        points,
    );

    scene::close(app, |other| other == request).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_secs(1));
    Ok(())
}

#[cfg(windows)]
fn click(point: (i32, i32)) -> Result<(), String> {
    crate::click_through::click(point)
}

/// X11 only, through XTest.
#[cfg(not(windows))]
fn click((x, y): (i32, i32)) -> Result<(), String> {
    let status = Command::new("xdotool")
        .args(["mousemove", &x.to_string(), &y.to_string(), "click", "1"])
        .status()
        .map_err(|e| format!("cannot run xdotool: {e}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("xdotool failed: {status}"))
}

#[cfg(windows)]
fn check_drawing(
    approach: Approach,
    paper: (i32, i32),
    empty: (i32, i32),
    away: (i32, i32),
    points: &mut Vec<Value>,
) {
    let moved = click(away);
    std::thread::sleep(Duration::from_millis(500));
    // Not just "unlike the backdrop": a window that lost its transparency is black.
    let is_paper = |(r, g, b): (u8, u8, u8)| r.min(g).min(b) > 150;
    let is_backdrop = |(r, g, b): (u8, u8, u8)| {
        let (red, green, blue) = BACKDROP_COLOUR;
        r.abs_diff(red).max(g.abs_diff(green)).max(b.abs_diff(blue)) < 8
    };
    for (name, point, expected) in [
        ("the paper is drawn", paper, true),
        ("the empty part is transparent", empty, false),
    ] {
        let seen = crate::click_through::screen_pixel(point);
        let right = seen.is_some_and(|c| {
            if expected {
                is_paper(c)
            } else {
                is_backdrop(c)
            }
        });
        points.push(json!({
            "approach": format!("{approach:?}"),
            "point": name,
            "at": [point.0, point.1],
            "passed": moved.is_ok() && right,
            "actual": seen,
        }));
    }
}

#[cfg(not(windows))]
fn check_drawing(_: Approach, _: (i32, i32), _: (i32, i32), _: (i32, i32), _: &mut Vec<Value>) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Option<Result<Mode, String>> {
        requested(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn the_click_test_takes_exactly_an_output_directory() {
        assert!(matches!(
            parse(&["--click-test", "out"]),
            Some(Ok(Mode::Run(_)))
        ));
        assert!(matches!(parse(&["--click-test"]), Some(Err(_))));
        assert!(matches!(parse(&["--click-test", ""]), Some(Err(_))));
        assert!(matches!(parse(&["--click-test", "out", "x"]), Some(Err(_))));
        assert!(parse(&["--smoke"]).is_none());
        assert!(parse(&[]).is_none());
    }
}
