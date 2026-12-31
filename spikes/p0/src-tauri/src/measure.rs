//! `--measure`: starts the app once per case in a fresh process and records what
//! it takes. The measured process is this same executable, told apart by an
//! environment variable.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};

use sysinfo::System;
use tauri::{AppHandle, Manager};

use crate::procs::{self, Member};
use crate::report::{self, Machine, Metric, Report, Run};
use crate::scene;

const CHILD_ENV: &str = "FUDY_MEASURE_CHILD";
const READY_PREFIX: &str = "fudy-measure-ready ";
const CLOSED_LINE: &str = "fudy-measure-closed";
/// Why a run fails when a note was closed under it: what is left takes less
/// memory than what was asked for.
const CLOSED_REASON: &str = "note bị đóng giữa chừng";
const HIDDEN_LINE: &str = "fudy-measure-hidden";
/// Why a run fails when a layer was wholly covered: it then paints nothing.
pub(crate) const HIDDEN_REASON: &str =
    "một lớp note bị che hoàn toàn giữa lúc đo nên không vẽ, số sẽ đẹp hơn thật";
/// Far above the slowest opening seen (30 windows without a GPU: 20 s).
const TIMEOUT: Duration = Duration::from_secs(90);
const EXIT_GRACE: Duration = Duration::from_secs(5);

struct Plan {
    counts: &'static [u32],
    rounds: u32,
    settle: Duration,
    idle: Duration,
}

const FULL: Plan = Plan {
    counts: &[1, 10, 30],
    rounds: 3,
    settle: Duration::from_secs(5),
    idle: Duration::from_secs(10),
};
const QUICK: Plan = Plan {
    counts: &[1, 10],
    rounds: 1,
    settle: Duration::from_secs(2),
    idle: Duration::from_secs(3),
};

/// How many starts of the app are measured, the warm-ups left out.
pub fn planned_runs(quick: bool) -> usize {
    let plan = if quick { &QUICK } else { &FULL };
    // A case for each of the two approaches and each number of notes.
    2 * plan.counts.len() * plan.rounds as usize
}

/// The side of a measured process: says when the notes are painted.
pub struct Probe {
    enabled: bool,
    requested: Mutex<Option<Instant>>,
}

impl Probe {
    pub fn from_env() -> Self {
        let enabled = std::env::var_os(CHILD_ENV).is_some();
        if enabled {
            // The measuring process holds our stdin. If it goes away, however it
            // does, the notes must not stay on the screen.
            std::thread::spawn(|| {
                let _ = std::io::stdin().read_to_end(&mut Vec::new());
                std::process::exit(1);
            });
        }
        Self {
            enabled,
            requested: Mutex::new(None),
        }
    }

    /// The note windows are about to be planned and created.
    pub fn requested(&self) {
        if let Ok(mut requested) = self.requested.lock() {
            *requested = Some(Instant::now());
        }
    }

    /// Every window has painted.
    pub fn painted(&self, app: &AppHandle) {
        if !self.enabled {
            return;
        }
        let since = self
            .requested
            .lock()
            .ok()
            .and_then(|r| r.map(|at| at.elapsed().as_secs_f64() * 1000.0));
        let scales: Vec<f64> = app
            .app_handle()
            .available_monitors()
            .map(|all| all.iter().map(|m| m.scale_factor()).collect())
            .unwrap_or_default();
        let ready = Ready {
            request_to_painted_ms: since,
            scales,
        };
        if let Ok(json) = serde_json::to_string(&ready) {
            // A failed write shows up in the parent as a timeout.
            say(&format!("{READY_PREFIX}{json}"));
        }
    }

    /// A layer page went hidden.
    pub fn hidden(&self) {
        if self.enabled {
            say(HIDDEN_LINE);
        }
    }

    /// A window is gone. Only the user closes one while being measured.
    pub fn destroyed(&self, label: &str) {
        if self.enabled && scene::is_note_window(label) {
            say(CLOSED_LINE);
        }
    }
}

/// Passes on a line of the measured app, unless it ends the run.
fn heed(line: String) -> Result<String, String> {
    match line.as_str() {
        CLOSED_LINE => Err(CLOSED_REASON.to_string()),
        HIDDEN_LINE => Err(HIDDEN_REASON.to_string()),
        _ => Ok(line),
    }
}

/// A line for the measuring process.
fn say(line: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Ready {
    request_to_painted_ms: Option<f64>,
    scales: Vec<f64>,
}

/// The output directory and whether to run the shortened plan.
fn parse(args: &[OsString]) -> Option<(PathBuf, bool)> {
    let (dir, quick) = match args {
        [measure, dir] if measure == "--measure" => (dir, false),
        [measure, dir, quick] if measure == "--measure" && quick == "--quick" => (dir, true),
        [quick, measure, dir] if measure == "--measure" && quick == "--quick" => (dir, true),
        _ => return None,
    };
    // A forgotten directory must not turn the next option into one.
    let is_option = dir.to_string_lossy().starts_with('-');
    (!dir.is_empty() && !is_option).then(|| (PathBuf::from(dir), quick))
}

/// Runs `[--quick] --measure <dir>` and returns the exit code.
pub fn run(args: &[OsString]) -> i32 {
    let Some((dir, quick)) = parse(args) else {
        crate::log("usage: --measure <output directory> [--quick]");
        return 2;
    };
    let plan = if quick { &QUICK } else { &FULL };
    match measure(&dir, plan, quick) {
        Ok(true) => 0,
        Ok(false) => {
            crate::log("measure: a case has no measurement, see report.md");
            1
        }
        Err(message) => {
            crate::log(&format!("measure: {message}"));
            1
        }
    }
}

/// The approaches compared: B with one layer and with two. A is ruled out.
const APPROACHES: [&str; 2] = ["overlay", "layers"];

/// The order of the cases in a round. `cases` holds a pair, one and two layers,
/// for each number of notes. Each round starts with another number, and swaps
/// the two within every pair, so that neither always follows the other.
fn order(cases: &[(&'static str, u32)], round: u32) -> Vec<(&'static str, u32)> {
    let mut pairs: Vec<_> = cases.chunks(2).map(<[_]>::to_vec).collect();
    for (index, pair) in pairs.iter_mut().enumerate() {
        if (index + round as usize) % 2 == 1 {
            pair.reverse();
        }
    }
    if !pairs.is_empty() {
        let start = round as usize % pairs.len();
        pairs.rotate_left(start);
    }
    pairs.concat()
}

/// Returns whether every case was measured.
fn measure(dir: &Path, plan: &Plan, quick: bool) -> Result<bool, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the output directory: {e}"))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut system = procs::new_system()?;
    system.refresh_memory();

    let cases: Vec<(&'static str, u32)> = plan
        .counts
        .iter()
        .flat_map(|&notes| APPROACHES.map(|approach| (approach, notes)))
        .collect();
    // A webview profile used by nothing else: it starts its own WebView2
    // processes, and their command lines name it.
    let marker = format!("fudy-measure-profile-{}", std::process::id());
    let profile = std::env::temp_dir().join(&marker);

    let mut report = Report {
        schema_version: report::SCHEMA_VERSION,
        quick,
        rounds: plan.rounds,
        settle_seconds: plan.settle.as_secs(),
        idle_seconds: plan.idle.as_secs(),
        timeout_seconds: TIMEOUT.as_secs(),
        cpu_tick_ms: report::cpu_tick_ms(std::env::consts::OS),
        started_at_utc: report::utc_time(SystemTime::now()),
        planned_runs: cases.len() * plan.rounds as usize,
        complete: false,
        machine: machine(&system),
        runs: Vec::new(),
        summary: report::summarize(&cases, &[]),
    };
    // At once, so that a report left by an earlier measurement is not taken for
    // the result of this one if it is stopped early.
    keep_previous(dir)?;
    write(dir, &report)?;

    let runner = Runner {
        exe,
        marker,
        profile,
        plan,
    };
    // Creates the profile and warms the file cache for both approaches, so the
    // first case is not charged for it. Their figures are thrown away.
    let warm_up = Plan {
        idle: Duration::ZERO,
        ..*plan
    };
    for approach in APPROACHES {
        crate::log(&format!("measure: warm-up, {approach}"));
        Runner {
            plan: &warm_up,
            ..runner.clone()
        }
        .run(&mut system, Run::new(approach, 1, 0));
    }

    for round in 0..plan.rounds {
        for (approach, notes) in order(&cases, round) {
            crate::log(&format!(
                "measure: round {}, {approach}, {notes} note(s)",
                round + 1
            ));
            let (run, scales) = runner.run(&mut system, Run::new(approach, notes, round + 1));
            if let Some(failure) = &run.failure {
                crate::log(&format!("measure: failed: {failure}"));
            }
            if !scales.is_empty() {
                report.machine.monitor_scales = scales;
            }
            report.runs.push(run);
            report.summary = report::summarize(&cases, &report.runs);
            report.complete = report.runs.len() == report.planned_runs;
            // After every run, so that stopping halfway keeps what was measured.
            // A report that is open elsewhere must not end the measurement.
            if let Err(message) = write(dir, &report) {
                crate::log(&format!("measure: {message}"));
            }
        }
    }
    // Only a leftover in the temporary directory if it cannot be removed.
    let _ = std::fs::remove_dir_all(&runner.profile);
    write(dir, &report)?;
    Ok(report::all_measured(&report.summary, report.machine.os))
}

/// Sets a finished report aside, since a full measurement takes minutes. One
/// that was cut short is not worth pushing out the last finished one.
fn keep_previous(dir: &Path) -> Result<(), String> {
    let finished = std::fs::read_to_string(dir.join("report.json"))
        .ok()
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .is_some_and(|report| report["complete"] == true);
    if !finished {
        return Ok(());
    }
    for kind in ["json", "md"] {
        let from = dir.join(format!("report.{kind}"));
        if from.exists() {
            std::fs::rename(from, dir.join(format!("report-truoc.{kind}")))
                .map_err(|e| format!("cannot set the previous report aside: {e}"))?;
        }
    }
    Ok(())
}

fn write(dir: &Path, report: &Report) -> Result<(), String> {
    let json = serde_json::to_string_pretty(report).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("report.json"), json)
        .and_then(|()| std::fs::write(dir.join("report.md"), report::markdown(report)))
        .map_err(|e| format!("cannot write the report: {e}"))
}

/// Nothing that identifies the machine or its user.
fn machine(system: &System) -> Machine {
    Machine {
        os: std::env::consts::OS,
        os_version: System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_string()),
        arch: std::env::consts::ARCH,
        logical_cpus: std::thread::available_parallelism().map_or_else(
            |e| Metric::missing(e.to_string()),
            |n| Metric::Value(n.get() as f64),
        ),
        ram_mb: match system.total_memory() {
            0 => Metric::missing("không đọc được"),
            bytes => Metric::Value((bytes / (1024 * 1024)) as f64),
        },
        webview_version: tauri::webview_version().unwrap_or_else(|_| "không đọc được".to_string()),
        monitor_scales: Vec::new(),
        webkit_dmabuf_disabled: std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some(),
    }
}

#[derive(Clone)]
struct Runner<'a> {
    exe: PathBuf,
    marker: String,
    profile: PathBuf,
    plan: &'a Plan,
}

impl Runner<'_> {
    /// One start of the app. A failure is recorded in the run, not returned, and
    /// every process of the app is gone when this returns.
    fn run(&self, system: &mut System, mut run: Run) -> (Run, Vec<f64>) {
        let mut scales = Vec::new();
        let started = Instant::now();
        let spawned = Command::new(&self.exe)
            .args(["--scene", run.approach, "--notes", &run.notes.to_string()])
            .env(CHILD_ENV, "1")
            // Read by WebView2 only.
            .env("WEBVIEW2_USER_DATA_FOLDER", &self.profile)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut app = match spawned {
            Ok(child) => App::new(child, &self.marker),
            Err(error) => {
                run.failure = Some(format!("không tạo được tiến trình: {}", error.kind()));
                return (run, scales);
            }
        };
        match self.observe(system, &mut app, started, &mut run) {
            Ok(found) => scales = found,
            Err(failure) => run.failure = Some(failure),
        }
        if let Err(left) = app.stop(system) {
            let note = format!("còn {left} tiến trình không tắt được");
            run.failure = Some(match run.failure.take() {
                Some(failure) => format!("{failure}; {note}"),
                None => note,
            });
        }
        (run, scales)
    }

    fn observe(
        &self,
        system: &mut System,
        app: &mut App,
        started: Instant,
        run: &mut Run,
    ) -> Result<Vec<f64>, String> {
        let line = app.wait_ready(started)?;
        run.open_ms = Metric::Value(started.elapsed().as_secs_f64() * 1000.0);
        let ready: Ready =
            serde_json::from_str(&line).map_err(|_| "app báo sai định dạng".to_string())?;
        run.request_to_painted_ms = ready.request_to_painted_ms.map_or_else(
            || Metric::missing("app không báo mốc yêu cầu"),
            Metric::Value,
        );
        app.sleep(self.plan.settle)?;
        if self.plan.idle.is_zero() {
            return Ok(ready.scales);
        }

        let os = std::env::consts::OS;
        let before = app.sample(system);
        let since = Instant::now();
        app.sleep(self.plan.idle)?;
        let after = app.sample(system);
        let wall_ms = since.elapsed().as_secs_f64() * 1000.0;
        // A note closed just before the last sample is still on its way here.
        app.sleep(Duration::from_millis(200))?;
        // After the last CPU sample: the query takes time and CPU of its own.
        if os == "windows" {
            let sizes = procs::private_working_sets();
            // The query takes long enough for a note to be closed under it.
            app.sleep(Duration::from_millis(200))?;
            run.private_working_set_mb = Some(match sizes {
                Ok(sizes) => report::private_working_set(&after, os, &sizes),
                Err(reason) => Metric::missing(reason),
            });
        }

        (run.memory_mb, run.rss_sum_mb) = report::memory(&after, os);
        (run.cpu_percent_of_one_core, run.exited_during_idle) =
            report::cpu_percent(&before, &after, wall_ms, os);
        for member in &after {
            *run.processes.entry(member.name.clone()).or_default() += 1;
        }
        Ok(ready.scales)
    }
}

/// A measured app and every process of it seen so far. Dropping it stops them.
struct App {
    child: Child,
    marker: String,
    seen: Vec<Member>,
    output: Receiver<String>,
    errors: Receiver<String>,
    stopped: bool,
}

/// Sends the lines of a pipe. The thread is never joined: a helper process may
/// hold the pipe open for longer than the app lives.
fn lines(pipe: Option<impl Read + Send + 'static>) -> Receiver<String> {
    let (send, receive) = mpsc::channel();
    if let Some(pipe) = pipe {
        std::thread::spawn(move || {
            // Read to the end even if nobody listens, so the app never blocks.
            for line in BufReader::new(pipe).split(b'\n').map_while(Result::ok) {
                let _ = send.send(String::from_utf8_lossy(&line).trim_end().to_string());
            }
        });
    }
    receive
}

impl App {
    fn new(mut child: Child, marker: &str) -> Self {
        Self {
            output: lines(child.stdout.take()),
            errors: lines(child.stderr.take()),
            child,
            marker: marker.to_string(),
            seen: Vec::new(),
            stopped: false,
        }
    }

    /// Takes the app's next line, waiting at most `wait`, and fails if a note
    /// was closed, a layer covered or the app has exited.
    fn poll(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let line = match self.output.recv_timeout(wait) {
            Ok(line) => Some(heed(line)?),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                std::thread::sleep(wait);
                None
            }
        };
        // A line that is waiting comes before the exit that may have followed it.
        if line.is_some() {
            return Ok(line);
        }
        match self.child.try_wait() {
            Ok(None) => Ok(None),
            // The app only leaves cleanly once its last note window is closed.
            Ok(Some(status)) if status.success() => Err(CLOSED_REASON.to_string()),
            Ok(Some(status)) => Err(format!(
                "app tự thoát ({status}){}",
                self.last_error()
                    .map(|e| format!(": {e}"))
                    .unwrap_or_default()
            )),
            Err(error) => Err(format!("không hỏi được app: {}", error.kind())),
        }
    }

    /// The app's own last complaint. Other lines of stderr are toolkit noise.
    fn last_error(&self) -> Option<String> {
        // The reader may be a moment behind the exit.
        std::thread::sleep(Duration::from_millis(100));
        self.errors
            .try_iter()
            .filter(|l| l.starts_with("window ") || l.starts_with("cannot "))
            .last()
            .map(|line| without_paths(&line))
    }

    fn wait_ready(&mut self, started: Instant) -> Result<String, String> {
        loop {
            let line = self.poll(Duration::from_millis(20))?;
            if let Some(json) = line.as_deref().and_then(|l| l.strip_prefix(READY_PREFIX)) {
                return Ok(json.to_string());
            }
            if started.elapsed() > TIMEOUT {
                return Err(format!("quá {} giây chưa vẽ xong", TIMEOUT.as_secs()));
            }
        }
    }

    /// Waits, but not past the app's death or the loss of a note.
    fn sleep(&mut self, time: Duration) -> Result<(), String> {
        let until = Instant::now() + time;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            self.poll(left.min(Duration::from_millis(100)))?;
        }
        Ok(())
    }

    fn sample(&mut self, system: &mut System) -> Vec<Member> {
        let members = procs::sample(system, self.child.id(), &self.marker);
        for member in &members {
            if !self
                .seen
                .iter()
                .any(|s| s.pid == member.pid && s.start == member.start)
            {
                self.seen.push(member.clone());
            }
        }
        members
    }

    /// Kills the app, then whatever of it does not leave by itself. The error
    /// is the number of processes still running.
    fn stop(&mut self, system: &mut System) -> Result<(), usize> {
        self.stopped = true;
        // Before the kill, while the helpers still have their parent.
        if matches!(self.child.try_wait(), Ok(None)) {
            self.sample(system);
        }
        // Fails if it has already exited, which is what is wanted.
        let _ = self.child.kill();
        let reaped = self.child.wait().is_ok();
        // Helpers orphaned by a crash are only found by the marker.
        self.sample(system);
        if reaped {
            // Windows still lists an exited process while we hold its handle.
            let app = self.child.id();
            self.seen.retain(|member| member.pid != app);
        }
        let until = Instant::now() + EXIT_GRACE;
        while procs::count_running(system, &self.seen) > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
        }
        if procs::kill_survivors(system, &self.seen) == 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
        match procs::count_running(system, &self.seen) {
            0 => Ok(()),
            left => Err(left),
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if !self.stopped
            && let Ok(mut system) = procs::new_system()
        {
            let _ = self.stop(&mut system);
        }
    }
}

/// Replaces anything that looks like a path, which may hold the user's name.
fn without_paths(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            if word.contains(['/', '\\']) {
                "<đường dẫn>"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_rotate_the_counts_and_swap_the_approaches() {
        let [a1, b1, a10, b10] = [
            ("overlay", 1),
            ("layers", 1),
            ("overlay", 10),
            ("layers", 10),
        ];
        let cases = [a1, b1, a10, b10];
        assert_eq!(order(&cases, 0), [a1, b1, b10, a10]);
        assert_eq!(order(&cases, 1), [a10, b10, b1, a1]);
        assert_eq!(order(&cases, 2), order(&cases, 0));
    }

    #[test]
    fn only_a_real_directory_is_accepted() {
        let parsed = |args: &[&str]| parse(&args.iter().map(OsString::from).collect::<Vec<_>>());
        let out = || PathBuf::from("out");
        assert_eq!(parsed(&["--measure", "out"]), Some((out(), false)));
        assert_eq!(
            parsed(&["--measure", "out", "--quick"]),
            Some((out(), true))
        );
        assert_eq!(
            parsed(&["--quick", "--measure", "out"]),
            Some((out(), true))
        );
        for bad in [
            &["--measure"][..],
            &["--measure", ""],
            &["--measure", "--quick"],
            &["--measure", "--help"],
            &["--quick", "--measure"],
            &["--measure", "out", "--smoke"],
            &["--smoke", "--measure", "out"],
        ] {
            assert_eq!(parsed(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn only_a_finished_report_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("fudy-keep-test-{}", std::process::id()));
        let put = |json: &str| std::fs::write(dir.join("report.json"), json);
        let kept = || std::fs::read_to_string(dir.join("report-truoc.json")).ok();
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert!(put(r#"{"complete": false}"#).is_ok());
        assert_eq!(keep_previous(&dir), Ok(()));
        assert_eq!(kept(), None);
        assert!(put(r#"{"complete": true}"#).is_ok());
        assert_eq!(keep_previous(&dir), Ok(()));
        assert_eq!(kept().as_deref(), Some(r#"{"complete": true}"#));
        assert!(!dir.join("report.json").exists());
        assert!(std::fs::remove_dir_all(&dir).is_ok());
    }

    #[test]
    fn a_closed_or_covered_note_ends_the_run() {
        let heeded = |line: &str| heed(line.to_string());
        assert_eq!(heeded(HIDDEN_LINE), Err(HIDDEN_REASON.to_string()));
        assert_eq!(heeded(CLOSED_LINE), Err(CLOSED_REASON.to_string()));
        assert_eq!(heeded("other"), Ok("other".to_string()));
    }

    #[test]
    fn paths_do_not_reach_the_report() {
        assert_eq!(
            without_paths(r"cannot open C:\Users\an\x and /home/an/y now"),
            "cannot open <đường dẫn> and <đường dẫn> now"
        );
    }
}
