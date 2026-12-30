//! `--foreground-test <dir>`: measures, 30 times, how long it takes from asking
//! another app to come on top until the listener knows its name (E-04).
//!
//! Two copies of this program, under two file names, play the other apps. The
//! measuring process has no window and no webview, only the listener.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{WebviewUrl, WebviewWindowBuilder};

use crate::capture_stats::{self, Summary};
use crate::foreground::{self, Front};

const TRIALS: u32 = 30;
/// E-04: the 95th percentile must be under this.
const TARGET_MS: f64 = 200.0;
/// A trial that takes longer is a miss.
const MISS_AFTER: Duration = Duration::from_secs(2);
/// A report of another app this soon after the right one also spoils the trial.
const HOLD: Duration = Duration::from_millis(300);
/// How long to wait for anything that is not being measured.
const PATIENCE: Duration = Duration::from_secs(20);
const IDLE: Duration = Duration::from_secs(10);
const WATCHDOG: Duration = Duration::from_secs(240);
/// How long an app of the test may take to close before it is killed.
const CLOSING: Duration = Duration::from_secs(3);
/// Tries, 100 ms apart, to remove the temporary folder.
const REMOVE_TRIES: u32 = 100;
const APPS: [&str; 2] = ["a", "b"];

#[derive(Serialize)]
struct Trial {
    trial: u32,
    /// Which of the two apps of the test was asked to come on top.
    target: &'static str,
    /// "ok", or why it is a miss: "timeout", "wrong-app", or "not-ready" when
    /// the other one could not be put on top first.
    outcome: &'static str,
    ms: Option<f64>,
    /// What was wrongly reported. Never a name: it could be one of the user's.
    reported: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum IdleCpu {
    #[serde(rename_all = "camelCase")]
    Measured {
        seconds: u64,
        cpu_ms: f64,
        percent_of_one_core: f64,
    },
    Unmeasured {
        reason: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    os: &'static str,
    /// False when the run ended before all its trials and the idle time.
    complete: bool,
    summary: Summary,
    idle_cpu: &'a IdleCpu,
    trials: &'a [Trial],
}

struct Progress {
    trials: Vec<Trial>,
    idle_cpu: IdleCpu,
    /// The apps of the test, for the watchdog to close.
    apps: Vec<Process>,
}

type Shared = Arc<Mutex<Progress>>;
type Reports = Receiver<(Front, Instant)>;

/// Runs the test or one of its apps if the arguments ask for it.
pub fn run_if_requested(args: impl IntoIterator<Item = String>) -> Option<i32> {
    let mut args = args.into_iter();
    let test = match args.next()?.as_str() {
        "--foreground-test" => true,
        "--foreground-decoy" => false,
        _ => return None,
    };
    Some(match (args.next(), args.next()) {
        // An option here is a mistake, not the name of a folder.
        (Some(dir), None) if !dir.is_empty() && !dir.starts_with('-') => {
            if test {
                run(&PathBuf::from(dir))
            } else {
                decoy(PathBuf::from(dir))
            }
        }
        _ => {
            crate::log("--foreground-test needs one output directory");
            2
        }
    })
}

/// The app that is switched to: a window that comes on top when told on stdin,
/// and closes with it.
fn decoy(data: PathBuf) -> i32 {
    let app = tauri::Builder::default()
        .setup(move |app| {
            let url = WebviewUrl::App("foreground-decoy.html".into());
            let window = WebviewWindowBuilder::new(app.handle(), "foreground-decoy", url)
                .title("Fudy P0: app khác")
                // Small and in a corner, so as not to hide what is behind, such
                // as the control window and its stop button.
                .inner_size(320.0, 200.0)
                .position(0.0, 0.0)
                .data_directory(data)
                .build()?;
            let app = app.handle().clone();
            std::thread::spawn(move || {
                let _ = writeln!(std::io::stdout(), "ready");
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    if line == "focus"
                        && let Err(error) = window.set_focus()
                    {
                        crate::log(&format!("foreground decoy: {error}"));
                    }
                }
                app.exit(0);
            });
            Ok(())
        })
        .build(crate::context());
    match app {
        Ok(app) => app.run_return(|_, _| {}),
        Err(error) => {
            crate::log(&format!("foreground decoy: cannot start: {error}"));
            1
        }
    }
}

struct Running {
    child: Child,
    /// `None` once closed.
    input: Option<ChildStdin>,
}

type Process = Arc<Mutex<Running>>;

/// Lets the app leave by itself, so that its webview lets go of the files.
fn close(process: &Process) {
    let mut running = match process.lock() {
        Ok(running) => running,
        Err(poisoned) => poisoned.into_inner(),
    };
    running.input = None;
    let deadline = Instant::now() + CLOSING;
    while matches!(running.child.try_wait(), Ok(None)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    // Errors only mean that it already exited.
    let _ = running.child.kill();
    let _ = running.child.wait();
}

struct Decoy {
    /// The file name its process has, and so the name to be reported.
    name: String,
    process: Process,
}

impl Decoy {
    fn spawn(folder: &Path, app: &str, progress: &Shared) -> Result<Self, String> {
        let name = format!("fudy-decoy-{app}{}", std::env::consts::EXE_SUFFIX);
        let program = folder.join(&name);
        // Without the paths that the errors of the file system would name.
        std::env::current_exe()
            .and_then(|own| std::fs::copy(own, &program))
            .map_err(|e| format!("cannot copy the program: {}", e.kind()))?;
        let mut child = Command::new(program)
            .arg("--foreground-decoy")
            .arg(folder.join(format!("data-{app}")))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start an app of the test: {}", e.kind()))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("an app of the test has no pipes".to_string());
        };
        let process = Arc::new(Mutex::new(Running {
            child,
            input: Some(input),
        }));
        lock(progress)?.apps.push(Arc::clone(&process));
        let decoy = Self { name, process };
        let (send, ready) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        match ready.recv_timeout(PATIENCE) {
            Ok(line) if line == "ready" => Ok(decoy),
            _ => Err("an app of the test did not start".to_string()),
        }
    }

    fn focus(&mut self) -> Result<(), String> {
        let mut running = self.process.lock().map_err(|e| e.to_string())?;
        let input = running
            .input
            .as_mut()
            .ok_or("an app of the test is closed")?;
        writeln!(input, "focus").map_err(|e| format!("an app of the test is gone: {e}"))
    }
}

impl Drop for Decoy {
    fn drop(&mut self) {
        close(&self.process);
    }
}

/// Where the copies of the program live for one run.
struct Folder(PathBuf);

impl Folder {
    fn path() -> PathBuf {
        std::env::temp_dir().join(format!("fudy-p0-foreground-{}", std::process::id()))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

/// Retried, as the webview of a closed app may hold its files a moment longer.
fn remove(folder: &Path) {
    for _ in 0..REMOVE_TRIES {
        if std::fs::remove_dir_all(folder).is_ok() || !folder.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    crate::log("foreground test: a temporary folder is left behind");
}

fn run(out: &Path) -> i32 {
    // Before measuring in vain.
    if let Err(message) = write_file(out, None) {
        crate::log(&format!("foreground test: {message}"));
        return 1;
    }
    let progress: Shared = Arc::new(Mutex::new(Progress {
        trials: Vec::new(),
        idle_cpu: IdleCpu::Unmeasured {
            reason: "the run ended before the idle time".to_string(),
        },
        apps: Vec::new(),
    }));
    let (watched, folder) = (Arc::clone(&progress), out.to_path_buf());
    std::thread::spawn(move || {
        std::thread::sleep(WATCHDOG);
        if let Err(message) = write_report(&folder, &watched, false) {
            crate::log(&format!("foreground test: {message}"));
        }
        // The apps first: a running program cannot be removed on every system.
        let apps = lock(&watched).map(|mut progress| std::mem::take(&mut progress.apps));
        apps.unwrap_or_default().iter().for_each(close);
        remove(&Folder::path());
        crate::fail(1, "foreground test: not finished in time");
    });
    let measured = drive(&progress);
    let written = write_report(out, &progress, measured.is_ok());
    let mut code = 0;
    for message in [measured.err(), written.err()].into_iter().flatten() {
        crate::log(&format!("foreground test: {message}"));
        code = 1;
    }
    code
}

fn lock(progress: &Shared) -> Result<MutexGuard<'_, Progress>, String> {
    progress.lock().map_err(|e| e.to_string())
}

fn drive(progress: &Shared) -> Result<(), String> {
    let (send, reports) = mpsc::channel();
    foreground::watch(Box::new(move |front| {
        // Only fails once the test is over.
        let _ = send.send((front, Instant::now()));
    }))?;
    let folder = Folder(Folder::path());
    std::fs::create_dir_all(&folder.0)
        .map_err(|e| format!("cannot make a temporary folder: {}", e.kind()))?;
    // Declared after the folder, so that they are gone before it is removed.
    let mut apps = [
        Decoy::spawn(&folder.0, APPS[0], progress)?,
        Decoy::spawn(&folder.0, APPS[1], progress)?,
    ];
    let mut front = Front::Nothing;
    // Both must be able to come on top, or there is nothing to measure.
    for app in &mut apps {
        if !put_on_top(app, &reports, &mut front)? {
            return Err("cannot bring the apps of the test on top".to_string());
        }
    }
    let [a, b] = &mut apps;
    for number in 1..=TRIALS {
        // The second app is on top now, so the first trial goes to the first.
        let (target, source, label) = if number % 2 == 1 {
            (&mut *a, &mut *b, APPS[0])
        } else {
            (&mut *b, &mut *a, APPS[1])
        };
        let trial = if put_on_top(source, &reports, &mut front)? {
            measure(number, label, target, &reports, &mut front)?
        } else {
            Trial {
                trial: number,
                target: label,
                outcome: "not-ready",
                ms: None,
                reported: None,
            }
        };
        lock(progress)?.trials.push(trial);
    }
    let idle_cpu = idle_cpu();
    lock(progress)?.idle_cpu = idle_cpu;
    Ok(())
}

/// Takes what the listener reports until `done` says so, or time is up.
fn follow(
    reports: &Reports,
    front: &mut Front,
    deadline: Instant,
    mut done: impl FnMut(&Front, Instant) -> bool,
) -> Result<(), String> {
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match reports.recv_timeout(left) {
            Ok((next, at)) => {
                *front = next;
                if done(front, at) {
                    return Ok(());
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => return Ok(()),
            Err(error) => return Err(format!("the listener stopped: {error}")),
        }
    }
}

/// Unmeasured: brings `app` on top and waits until the desktop has settled.
fn put_on_top(app: &mut Decoy, reports: &Reports, front: &mut Front) -> Result<bool, String> {
    let wanted = Front::App(app.name.clone());
    for _ in 0..5 {
        follow(reports, front, Instant::now() + HOLD, |_, _| false)?;
        if *front == wanted {
            return Ok(true);
        }
        app.focus()?;
        follow(reports, front, Instant::now() + MISS_AFTER, |now, _| {
            *now == wanted
        })?;
    }
    Ok(false)
}

fn measure(
    number: u32,
    label: &'static str,
    target: &mut Decoy,
    reports: &Reports,
    front: &mut Front,
) -> Result<Trial, String> {
    let wanted = Front::App(target.name.clone());
    let mut wrong = None;
    let mut hit = None;
    let start = Instant::now();
    target.focus()?;
    let mut judge = |now: &Front, at: Instant| {
        match now {
            found if *found == wanted => {
                hit = hit.or(Some(at.saturating_duration_since(start)));
                return true;
            }
            Front::App(_) | Front::Own => wrong = Some("app khác"),
            Front::Unknown => wrong = Some("không rõ"),
            // Some window managers pass through "no window" while switching.
            Front::Nothing => {}
        }
        false
    };
    follow(reports, front, start + MISS_AFTER, &mut judge)?;
    follow(reports, front, Instant::now() + HOLD, |now, at| {
        judge(now, at);
        false
    })?;
    let (outcome, ms) = judge_trial(hit, wrong.is_some(), *front == wanted);
    Ok(Trial {
        trial: number,
        target: label,
        outcome,
        ms,
        reported: wrong,
    })
}

/// The outcome of a trial, and its latency if it is a hit. `hit` is when the
/// right name came, `stayed` whether it was still the one at the end.
fn judge_trial(hit: Option<Duration>, wrong: bool, stayed: bool) -> (&'static str, Option<f64>) {
    // The right name, too late, is as good as none.
    let hit = hit.filter(|took| *took <= MISS_AFTER);
    match hit {
        Some(took) if !wrong && stayed => ("ok", Some(took.as_secs_f64() * 1000.0)),
        None if !wrong => ("timeout", None),
        _ => ("wrong-app", None),
    }
}

fn idle_cpu() -> IdleCpu {
    let measured = foreground::cpu_time().and_then(|before| {
        let start = Instant::now();
        std::thread::sleep(IDLE);
        let used = foreground::cpu_time()?.saturating_sub(before);
        Ok((used, start.elapsed()))
    });
    match measured {
        Ok((used, lasted)) => IdleCpu::Measured {
            seconds: IDLE.as_secs(),
            cpu_ms: used.as_secs_f64() * 1000.0,
            percent_of_one_core: used.as_secs_f64() / lasted.as_secs_f64() * 100.0,
        },
        Err(reason) => IdleCpu::Unmeasured { reason },
    }
}

/// The statistics of E-03, judged by the target of E-04.
fn summarize(latencies: &[Option<f64>], complete: bool) -> Summary {
    let mut summary = capture_stats::summarize(latencies);
    summary.target_ms = TARGET_MS;
    summary.under_target = latencies
        .iter()
        .flatten()
        .filter(|ms| **ms < TARGET_MS)
        .count();
    summary.verdict = if !complete {
        "chưa đủ"
    } else if summary.p95_ms.is_some_and(|p95| p95 < TARGET_MS) {
        "đạt"
    } else {
        "không đạt"
    };
    summary
}

/// Writes foreground.json. A slow run is a result, not an error; a run without a
/// single hit measured nothing and is one.
fn write_report(out: &Path, progress: &Shared, complete: bool) -> Result<(), String> {
    let progress = lock(progress)?;
    let latencies: Vec<Option<f64>> = progress.trials.iter().map(|t| t.ms).collect();
    let report = Report {
        os: std::env::consts::OS,
        complete,
        summary: summarize(&latencies, complete),
        idle_cpu: &progress.idle_cpu,
        trials: &progress.trials,
    };
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    if latencies.iter().all(Option::is_none) && has_complete_report(out) {
        crate::log("foreground test: nothing was measured, the last report is kept");
    } else {
        write_file(out, Some(&json))?;
    }
    let summary = serde_json::to_string(&report.summary).map_err(|e| e.to_string())?;
    let idle = serde_json::to_string(report.idle_cpu).map_err(|e| e.to_string())?;
    // Not println: it panics when stdout is closed.
    let _ = writeln!(std::io::stdout(), "foreground: {summary} idle: {idle}");
    if complete && report.summary.misses == report.summary.trials {
        return Err("no switch was noticed".to_string());
    }
    Ok(())
}

fn has_complete_report(out: &Path) -> bool {
    std::fs::read_to_string(out.join("foreground.json"))
        .ok()
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .is_some_and(|report| report["complete"] == true)
}

/// Goes through a second file, so that a run that is cut short leaves the result
/// of the last one alone. Without a result it only tries whether it could.
fn write_file(out: &Path, json: Option<&str>) -> Result<(), String> {
    let draft = out.join("foreground.json.tmp");
    std::fs::create_dir_all(out)
        .and_then(|()| std::fs::write(&draft, json.unwrap_or_default()))
        .and_then(|()| match json {
            Some(_) => std::fs::rename(&draft, out.join("foreground.json")),
            None => std::fs::remove_file(&draft),
        })
        // The error of the file system would name the path, which stays out of logs.
        .map_err(|e| format!("cannot write foreground.json: {}", e.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_when_the_95th_percentile_is_under_the_target() {
        let mut latencies = vec![Some(10.0); 29];
        latencies.push(None);
        assert_eq!(summarize(&latencies, true).verdict, "đạt");
        assert_eq!(summarize(&[Some(TARGET_MS)], true).verdict, "không đạt");
        // Two misses of 30 put the 95th percentile on a miss.
        latencies[0] = None;
        assert_eq!(summarize(&latencies, true).verdict, "không đạt");
        assert_eq!(summarize(&latencies, false).verdict, "chưa đủ");
    }

    #[test]
    fn the_right_name_too_late_is_a_timeout() {
        let late = Some(MISS_AFTER + Duration::from_millis(1));
        assert_eq!(judge_trial(late, false, true), ("timeout", None));
        assert_eq!(judge_trial(None, false, false), ("timeout", None));
        assert_eq!(judge_trial(late, true, true), ("wrong-app", None));
        let soon = Some(Duration::from_millis(5));
        assert_eq!(judge_trial(soon, false, true), ("ok", Some(5.0)));
        assert_eq!(judge_trial(soon, false, false), ("wrong-app", None));
    }

    #[test]
    fn a_bad_output_directory_is_a_usage_error() {
        for bad in [&[""][..], &["-x"], &["--smoke"], &[], &["a", "b"]] {
            let args = std::iter::once("--foreground-test").chain(bad.iter().copied());
            assert_eq!(
                run_if_requested(args.map(str::to_string)),
                Some(2),
                "{bad:?}"
            );
        }
        assert_eq!(run_if_requested(["--smoke".to_string()]), None);
    }
}
