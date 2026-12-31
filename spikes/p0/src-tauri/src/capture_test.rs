//! `--capture-test <dir>`: measures, 50 times, how long it takes from pressing
//! the shortcut over another app until the box gets text (E-03).
//!
//! One clock, `Instant` in this process. A trial starts just before the decoy is
//! told to press the shortcut, and ends when the box's `input` event reaches
//! Rust. The pipe to the decoy and the IPC from the webview are thus included.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::capture::{self, Capture, Observer, Signal};
use crate::capture_decoy::{self, WORD};
use crate::capture_stats::{self, Summary};

const TRIALS: u32 = 50;
/// A trial that takes longer is a miss.
const MISS_AFTER: Duration = Duration::from_secs(2);
/// How long to wait for anything that is not being measured.
const PATIENCE: Duration = Duration::from_secs(20);
/// Rounds of each functional check.
const ROUNDS: u32 = 3;
const WATCHDOG: Duration = Duration::from_secs(300);
/// The box must still be getting letters this long after its first one.
const HOLD: Duration = Duration::from_millis(100);
/// The box counts as drained once it has been silent this long after a ping.
const QUIET: Duration = Duration::from_millis(200);
/// How long the box may take to work off what an earlier trial left in it.
const DRAIN_FOR: Duration = Duration::from_secs(10);
/// How long the checks wait before they call a key lost.
const SETTLE: Duration = Duration::from_secs(5);
/// Lets the desktop settle between trials.
const PAUSE: Duration = Duration::from_millis(300);

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Trial {
    trial: u32,
    /// "ok", or why it is a miss: "timeout", "focus-lost", or, when the trial
    /// could not start, "not-drained" or "box-visible".
    outcome: &'static str,
    /// Shortcut to text in the box. `None` for a miss.
    ms: Option<f64>,
    /// Shortcut to the news that the other app has sent it, so that a slow
    /// sender can be told from a slow box. Includes the way back.
    chord_sent_ms: Option<f64>,
    /// Shortcut to the handler of the shortcut.
    hotkey_ms: Option<f64>,
    /// Shortcut to the `focus` event of the page.
    focus_ms: Option<f64>,
    /// Letters typed after the shortcut that the other app still received.
    letters_elsewhere: u32,
    esc_hid_box: bool,
    /// The other app could type again without asking for the focus.
    focus_returned: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    os: &'static str,
    shortcut: &'static str,
    /// False when the run ended before all its trials.
    complete: bool,
    /// The gap between two letters actually typed, and so the resolution.
    letter_interval_ms: LetterInterval,
    summary: Summary,
    trials: &'a [Trial],
    checks: &'a [Check],
}

/// A check that the box works, apart from how fast it is.
#[derive(Serialize)]
struct Check {
    /// "typed-after-reopening" or "one-esc-closes".
    kind: &'static str,
    round: u32,
    passed: bool,
}

#[derive(Clone, Copy, Serialize)]
struct LetterInterval {
    mean: Option<f64>,
    max: Option<f64>,
}

/// What has been measured so far, shared with the watchdog so that a run that
/// is cut short still leaves its report.
#[derive(Default)]
struct Progress {
    trials: Vec<Trial>,
    checks: Vec<Check>,
    gaps: u64,
    gap_total_us: u64,
    gap_max_us: u64,
}

impl Progress {
    /// Takes the "stopped <gaps> <total µs> <longest µs>" line of the decoy.
    fn add_gaps(&mut self, line: &str) {
        let mut numbers = line.split(' ').skip(1).map(str::parse::<u64>);
        if let (Some(Ok(gaps)), Some(Ok(total)), Some(Ok(max))) =
            (numbers.next(), numbers.next(), numbers.next())
        {
            self.gaps += gaps;
            self.gap_total_us += total;
            self.gap_max_us = self.gap_max_us.max(max);
        }
    }

    fn letter_interval(&self) -> LetterInterval {
        let measured = self.gaps > 0;
        LetterInterval {
            mean: measured.then_some(self.gap_total_us as f64 / self.gaps as f64 / 1000.0),
            max: measured.then_some(self.gap_max_us as f64 / 1000.0),
        }
    }
}

type Shared = Arc<Mutex<Progress>>;

/// Runs the test or the decoy if the arguments ask for it.
pub fn run_if_requested(args: impl IntoIterator<Item = String>) -> Option<i32> {
    let mut args = args.into_iter();
    match args.next()?.as_str() {
        "--capture-decoy" => Some(capture_decoy::run()),
        "--capture-test" => match (args.next(), args.next()) {
            // An option here is a mistake, not the name of a folder.
            (Some(out), None) if !out.starts_with("--") => Some(run(PathBuf::from(out))),
            _ => {
                crate::log("--capture-test needs one output directory");
                Some(2)
            }
        },
        _ => None,
    }
}

fn run(out: PathBuf) -> i32 {
    // Before measuring for half a minute in vain.
    if let Err(message) = write_file(&out, None) {
        crate::log(&format!("capture test: {message}"));
        return 1;
    }
    let progress = Shared::default();
    let (watched, folder) = (Arc::clone(&progress), out.clone());
    std::thread::spawn(move || {
        std::thread::sleep(WATCHDOG);
        if let Err(message) = write_report(&folder, &watched, false) {
            crate::log(&format!("capture test: {message}"));
        }
        crate::fail(1, "capture test: not finished in time");
    });
    let (send, receive) = mpsc::channel();
    let observer = send.clone();
    let app = tauri::Builder::default()
        .manage(Capture::observed(send))
        .invoke_handler(tauri::generate_handler![
            capture::capture_loaded,
            capture::capture_focused,
            capture::capture_input,
            capture::capture_pong,
            capture::capture_checked,
            capture::capture_hide
        ])
        .setup(move |app| {
            let app = app.handle().clone();
            capture::install(&app);
            std::thread::spawn(move || {
                let measured = drive(&app, observer, &receive, &progress);
                let written = write_report(&out, &progress, measured.is_ok());
                let mut code = 0;
                for message in [measured.err(), written.err()].into_iter().flatten() {
                    crate::log(&format!("capture test: {message}"));
                    code = 1;
                }
                app.exit(code);
            });
            Ok(())
        })
        .build(crate::context());
    match app {
        Ok(app) => app.run_return(|_, _| {}),
        Err(error) => {
            crate::log(&format!("capture test: cannot start: {error}"));
            1
        }
    }
}

struct Decoy {
    child: Child,
    input: ChildStdin,
}

impl Decoy {
    fn spawn(observer: Observer) -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut child = Command::new(program)
            .arg("--capture-decoy")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start the decoy: {e}"))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("the decoy has no pipes".to_string());
        };
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if observer
                    .send((Signal::Decoy(line), Instant::now()))
                    .is_err()
                {
                    break;
                }
            }
        });
        Ok(Self { child, input })
    }

    fn tell(&mut self, command: &str) -> Result<(), String> {
        writeln!(self.input, "{command}").map_err(|e| format!("the decoy is gone: {e}"))
    }
}

impl Drop for Decoy {
    fn drop(&mut self) {
        // Errors only mean that it already exited.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The next signal before `deadline`. A failing decoy ends the test.
fn next(
    signals: &Receiver<(Signal, Instant)>,
    deadline: Instant,
) -> Result<Option<(Signal, Instant)>, String> {
    let left = deadline.saturating_duration_since(Instant::now());
    match signals.recv_timeout(left) {
        Ok((Signal::Decoy(line), _)) if line.starts_with("error ") => Err(format!("decoy: {line}")),
        Ok(signal) => Ok(Some(signal)),
        Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn wait_for(
    signals: &Receiver<(Signal, Instant)>,
    within: Duration,
    wanted: impl Fn(&Signal) -> bool,
) -> Result<bool, String> {
    let deadline = Instant::now() + within;
    while let Some((signal, _)) = next(signals, deadline)? {
        if wanted(&signal) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_line(expected: &str) -> impl Fn(&Signal) -> bool {
    move |signal| matches!(signal, Signal::Decoy(line) if line == expected)
}

/// Types a letter in the decoy and waits for the decoy to receive it.
fn decoy_has_keyboard(
    decoy: &mut Decoy,
    signals: &Receiver<(Signal, Instant)>,
) -> Result<bool, String> {
    while signals.try_recv().is_ok() {}
    // A letter typed while the focus is still on its way is lost, so try again.
    for _ in 0..5 {
        decoy.tell("probe")?;
        if wait_for(signals, Duration::from_millis(200), is_line("probe"))? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Makes sure the other app holds the keyboard. Returns false if it had to ask
/// for it.
fn give_decoy_the_keyboard(
    decoy: &mut Decoy,
    signals: &Receiver<(Signal, Instant)>,
) -> Result<bool, String> {
    if decoy_has_keyboard(decoy, signals)? {
        return Ok(true);
    }
    for _ in 0..5 {
        decoy.tell("focus")?;
        std::thread::sleep(PAUSE);
        if decoy_has_keyboard(decoy, signals)? {
            return Ok(false);
        }
    }
    Err("the other app cannot get the keyboard".to_string())
}

/// Pings the page of the box until nothing from an earlier trial comes out of
/// it any more: keys sent to a stalled page arrive late and would pass for the
/// next trial's. False if it does not settle.
fn drain_box(
    window: &WebviewWindow,
    signals: &Receiver<(Signal, Instant)>,
    pings: &mut u32,
) -> Result<bool, String> {
    let deadline = Instant::now() + DRAIN_FOR;
    while Instant::now() < deadline {
        *pings += 1;
        let number = *pings;
        eval(
            window,
            &format!("window.__TAURI__.core.invoke('capture_pong', {{ number: {number} }})"),
        )?;
        let answered = wait_for(
            signals,
            deadline - Instant::now(),
            |s| matches!(s, Signal::Pong(n) if *n == number),
        )?;
        if answered && !wait_for(signals, QUIET, |s| matches!(s, Signal::Input))? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn drive(
    app: &AppHandle,
    observer: Observer,
    signals: &Receiver<(Signal, Instant)>,
    progress: &Shared,
) -> Result<(), String> {
    if let Some(failure) = app.state::<Capture>().failure() {
        return Err(failure);
    }
    let window = app
        .get_webview_window(capture::LABEL)
        .ok_or("the capture box is missing")?;
    if !wait_for(signals, PATIENCE, |s| matches!(s, Signal::BoxLoaded))? {
        return Err("the capture box did not load".to_string());
    }
    let mut decoy = Decoy::spawn(observer)?;
    if !wait_for(signals, PATIENCE, is_line("ready"))? {
        return Err("the other app did not load".to_string());
    }
    give_decoy_the_keyboard(&mut decoy, signals)?;

    let mut pings = 0;
    for number in 1..=TRIALS {
        let drained = drain_box(&window, signals, &mut pings)?;
        let hidden = hide_box(&window)?;
        // After the box is quiet and hidden: its late keys may have moved the focus.
        let returned = give_decoy_the_keyboard(&mut decoy, signals)?;
        if let Some(previous) = lock(progress)?.trials.last_mut() {
            previous.focus_returned = returned;
        }
        if !drained || !hidden {
            lock(progress)?.trials.push(Trial {
                trial: number,
                outcome: if drained {
                    "box-visible"
                } else {
                    "not-drained"
                },
                ..Trial::default()
            });
            continue;
        }
        std::thread::sleep(PAUSE);
        while signals.try_recv().is_ok() {}
        let trial = measure(number, &window, &mut decoy, signals, progress)?;
        lock(progress)?.trials.push(trial);
    }
    let returned = give_decoy_the_keyboard(&mut decoy, signals)?;
    if let Some(last) = lock(progress)?.trials.last_mut() {
        last.focus_returned = returned;
    }
    check(&window, &mut decoy, signals, &mut pings, progress)
}

/// Opens the box again and again, after it was closed by Esc, and checks that
/// no key gets lost: every letter arrives, and one Esc closes it.
fn check(
    window: &WebviewWindow,
    decoy: &mut Decoy,
    signals: &Receiver<(Signal, Instant)>,
    pings: &mut u32,
    progress: &Shared,
) -> Result<(), String> {
    // All the typing first: it leaves the box closed by Esc for the other check.
    for kind in ["typed-after-reopening", "one-esc-closes"] {
        for round in 1..=ROUNDS {
            drain_box(window, signals, pings)?;
            hide_box(window)?;
            give_decoy_the_keyboard(decoy, signals)?;
            eval(window, "document.querySelector('input').value = ''")?;
            std::thread::sleep(PAUSE);
            while signals.try_recv().is_ok() {}
            decoy.tell("open")?;
            let focused = wait_for(signals, SETTLE, |s| matches!(s, Signal::Focused))?;
            let passed = focused
                && if kind == "one-esc-closes" {
                    decoy.tell("esc")?;
                    hidden_within(window, SETTLE)?
                } else {
                    // Only once the box has long had the keyboard.
                    std::thread::sleep(PAUSE);
                    decoy.tell("word")?;
                    // Asked until it is so: a slow machine is not a lost key.
                    let typed = Instant::now();
                    let matches = loop {
                        if box_holds(window, signals, pings, WORD)? {
                            break true;
                        }
                        if typed.elapsed() > SETTLE {
                            break false;
                        }
                        std::thread::sleep(HOLD);
                    };
                    decoy.tell("esc")?;
                    hidden_within(window, SETTLE)?;
                    matches
                };
            lock(progress)?.checks.push(Check {
                kind,
                round,
                passed,
            });
        }
    }
    Ok(())
}

fn box_holds(
    window: &WebviewWindow,
    signals: &Receiver<(Signal, Instant)>,
    pings: &mut u32,
    expected: &str,
) -> Result<bool, String> {
    *pings += 1;
    let number = *pings;
    // Either case: Caps Lock may be on.
    eval(
        window,
        &format!(
            "window.__TAURI__.core.invoke('capture_checked', {{ number: {number}, \
             matches: document.querySelector('input').value.toLowerCase() === '{expected}' }})"
        ),
    )?;
    let deadline = Instant::now() + PATIENCE;
    while let Some((signal, _)) = next(signals, deadline)? {
        if let Signal::Checked(answered, matches) = signal
            && answered == number
        {
            return Ok(matches);
        }
    }
    Ok(false)
}

fn eval(window: &WebviewWindow, script: &str) -> Result<(), String> {
    window.eval(script).map_err(|e| e.to_string())
}

fn lock(progress: &Shared) -> Result<std::sync::MutexGuard<'_, Progress>, String> {
    progress.lock().map_err(|e| e.to_string())
}

fn measure(
    number: u32,
    window: &WebviewWindow,
    decoy: &mut Decoy,
    signals: &Receiver<(Signal, Instant)>,
    progress: &Shared,
) -> Result<Trial, String> {
    let start = Instant::now();
    decoy.tell("chord")?;
    // `None` for anything stamped before the start, which is not of this trial.
    let since_start = |at: Instant| Some(at.checked_duration_since(start)?.as_secs_f64() * 1000.0);
    let (mut chord_sent_ms, mut hotkey_ms, mut focus_ms) = (None, None, None);
    // When the first letter reached the box.
    let mut first: Option<Instant> = None;
    // In the second half of the hold, when the letters of before the box had
    // the focus have been reported.
    let (mut box_late, mut decoy_late) = (false, false);
    let mut letters_elsewhere = 0;
    let mut deadline = start + MISS_AFTER;
    while let Some((signal, at)) = next(signals, deadline)? {
        let late = first.is_some_and(|first| at > first + HOLD / 2 && at <= first + HOLD);
        match signal {
            Signal::Hotkey => hotkey_ms = hotkey_ms.or(since_start(at)),
            Signal::Focused => focus_ms = focus_ms.or(since_start(at)),
            // Without the shortcut of this trial, it is text of an earlier one.
            Signal::Input if hotkey_ms.is_some() => {
                if first.is_none() && at <= deadline && since_start(at).is_some() {
                    first = Some(at);
                    deadline = at + HOLD;
                }
                box_late |= late;
            }
            Signal::Decoy(line) if line == "sent" => chord_sent_ms = since_start(at),
            Signal::Decoy(line) if line == "letter" => {
                letters_elsewhere += 1;
                decoy_late |= late;
            }
            _ => {}
        }
    }
    decoy.tell("stop")?;
    let deadline = Instant::now() + PATIENCE;
    loop {
        match next(signals, deadline)? {
            Some((Signal::Decoy(line), _)) if line.starts_with("stopped ") => {
                lock(progress)?.add_gaps(&line);
                break;
            }
            Some((Signal::Decoy(line), _)) if line == "letter" => letters_elsewhere += 1,
            Some(_) => {}
            None => return Err("the other app stopped answering".to_string()),
        }
    }

    decoy.tell("esc")?;
    let esc_hid_box = hidden_within(window, Duration::from_secs(1))?;
    // Not the focus of the window: on Windows it is on a child of the webview.
    let kept = box_late && !decoy_late;
    let ms = first.and_then(since_start);
    Ok(Trial {
        trial: number,
        outcome: match (ms, kept) {
            (None, _) => "timeout",
            (Some(_), false) => "focus-lost",
            (Some(_), true) => "ok",
        },
        ms: ms.filter(|_| kept),
        chord_sent_ms,
        hotkey_ms,
        focus_ms,
        letters_elsewhere,
        esc_hid_box,
        focus_returned: false,
    })
}

fn hide_box(window: &WebviewWindow) -> Result<bool, String> {
    if window.is_visible().map_err(|e| e.to_string())? {
        window.hide().map_err(|e| e.to_string())?;
    }
    hidden_within(window, Duration::from_secs(1))
}

fn hidden_within(window: &WebviewWindow, within: Duration) -> Result<bool, String> {
    let deadline = Instant::now() + within;
    while window.is_visible().map_err(|e| e.to_string())? {
        if Instant::now() > deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(true)
}

/// Writes capture.json. A slow run is a result, not an error; a run without a
/// single hit measured nothing and is one.
fn write_report(out: &Path, progress: &Shared, complete: bool) -> Result<(), String> {
    let progress = lock(progress)?;
    let latencies: Vec<Option<f64>> = progress.trials.iter().map(|t| t.ms).collect();
    let mut summary = capture_stats::summarize(&latencies);
    // A box that loses keys fails, however fast it is.
    let failed_checks = progress.checks.iter().filter(|c| !c.passed).count();
    if !complete {
        summary.verdict = "chưa đủ";
    } else if failed_checks > 0 {
        summary.verdict = "không đạt";
    }
    let report = Report {
        os: std::env::consts::OS,
        shortcut: capture::SHORTCUT,
        complete,
        letter_interval_ms: progress.letter_interval(),
        summary,
        trials: &progress.trials,
        checks: &progress.checks,
    };
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    write_file(out, Some(&json))?;
    let summary = serde_json::to_string(&report.summary).map_err(|e| e.to_string())?;
    // Not println: it panics when stdout is closed.
    let _ = writeln!(std::io::stdout(), "capture: {summary}");
    if complete && report.summary.misses == report.summary.trials {
        return Err("no trial reached the box".to_string());
    }
    if failed_checks > 0 {
        return Err(format!("{failed_checks} check(s) of the box failed"));
    }
    Ok(())
}

/// Goes through a second file, so that a run that is cut short leaves the result
/// of the last one alone. Without a result it only tries whether it could.
fn write_file(out: &Path, json: Option<&str>) -> Result<(), String> {
    let draft = out.join("capture.json.tmp");
    std::fs::create_dir_all(out)
        .and_then(|()| std::fs::write(&draft, json.unwrap_or_default()))
        .and_then(|()| match json {
            Some(_) => std::fs::rename(&draft, out.join("capture.json")),
            None => std::fs::remove_file(&draft),
        })
        // The error of the file system would name the path, which stays out of logs.
        .map_err(|e| format!("cannot write capture.json: {}", e.kind()))
}
