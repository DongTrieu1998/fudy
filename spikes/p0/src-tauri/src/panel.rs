//! "Đo tự động" on the control window: runs the four tests one after another,
//! each as a process of this same program.
//!
//! The panel holds the stdin of the running test and never writes to it. Its end
//! means "stop", so a test also stops when the panel is killed. The tests hold
//! the stdin of their own helpers in the same way, so the whole tree goes.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow,
};

use crate::scene::{self, Scene};
use crate::{capture, measure, power, report, results};

/// Set for a test started by the panel, to the flag it was started with. Its
/// helpers inherit it, but have other flags and watch their stdin themselves.
const STEP_ENV: &str = "FUDY_PANEL_STEP";
/// How long a test may take to leave after its stdin ends, before it is killed.
const EXIT_GRACE: Duration = Duration::from_secs(5);
/// Lets a window come or go before the next thing happens.
const SETTLE: Duration = Duration::from_millis(500);
const POLL: Duration = Duration::from_millis(100);
/// How long leaving waits for the record of a measurement to be written.
const RECORD_GRACE: Duration = Duration::from_secs(2);
const RECORD_FILE: &str = "do-tu-dong.json";
/// The control window during a measurement, its usual size.
const SMALL: (f64, f64) = (600.0, 640.0);

/// Ends this process with the panel that started it, if one did.
pub fn leave_with_panel(args: &[OsString]) {
    if std::env::var_os(STEP_ENV).is_some_and(|flag| args.first() == Some(&flag)) {
        std::thread::spawn(|| {
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            std::process::exit(1);
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Measure,
    Foreground,
    Capture,
    Click,
}

const STEPS: [Step; 4] = [Step::Measure, Step::Foreground, Step::Capture, Step::Click];

impl Step {
    fn flag(self) -> &'static str {
        match self {
            Self::Measure => "--measure",
            Self::Foreground => "--foreground-test",
            Self::Capture => "--capture-test",
            Self::Click => "--click-test",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Measure => "Đo một lớp và hai lớp",
            Self::Foreground => "Nhận biết app đang ở trên cùng",
            Self::Capture => "Độ trễ ô ghi nhanh",
            Self::Click => "Thử bấm xuyên",
        }
    }

    /// The file the test writes. All four go to one folder; no two names clash.
    fn report(self) -> &'static str {
        match self {
            Self::Measure => "report.json",
            Self::Foreground => "foreground.json",
            Self::Capture => "capture.json",
            Self::Click => "click-test.json",
        }
    }

    /// A last resort: the tests give up by themselves well before this, but one
    /// that hangs must not hold back the others.
    fn limit(self) -> Duration {
        let minutes = if self == Self::Measure { 30 } else { 7 };
        Duration::from_secs(minutes * 60)
    }

    /// The result file that must not pass for the next run's. `--measure` keeps
    /// its own earlier report.
    fn earlier(self) -> Option<&'static str> {
        (self != Self::Measure).then(|| self.report())
    }

    fn args(self, dir: &Path, quick: bool) -> Vec<OsString> {
        let mut args = vec![self.flag().into(), dir.into()];
        if quick && self == Self::Measure {
            args.push("--quick".into());
        }
        args
    }
}

/// How a test ended.
#[derive(Clone, Copy, Debug)]
enum End {
    NotStarted,
    TimedOut,
    /// `None` when a signal ended it.
    Code(Option<i32>),
}

/// Whether the step measured what it was meant to, and what to tell the user.
/// Whether the figures pass is for the report to say, not for this.
/// `report` is the file the test wrote in this run, if it did.
fn interpret(step: Step, end: End, report: Option<&Value>) -> (bool, &'static str) {
    const DONE: (bool, &str) = (true, "đo xong");
    match end {
        End::Code(Some(0)) => DONE,
        // These two also exit with 1 when all was measured and something failed.
        End::Code(Some(1)) if report.is_some_and(|r| measured_all(step, r)) => DONE,
        End::Code(Some(1)) if step == Step::Measure => (
            false,
            "không đo được một phần hoặc toàn bộ, xem báo cáo nếu có",
        ),
        End::Code(Some(1)) => (false, "không đo được"),
        End::Code(Some(_)) => (false, "không đo được: bước này gặp lỗi và tự thoát"),
        End::Code(None) => (false, "không đo được: bước này bị tắt giữa chừng"),
        End::TimedOut => (false, "không đo được: chạy quá lâu nên đã tắt"),
        End::NotStarted => (false, "không đo được: không chạy được bước này"),
    }
}

fn measured_all(step: Step, report: &Value) -> bool {
    match step {
        Step::Capture => {
            let summary = &report["summary"];
            report["complete"] == true && summary["misses"].as_u64() < summary["trials"].as_u64()
        }
        Step::Click => {
            report["error"].is_null()
                && report["points"].as_array().is_some_and(|points| {
                    !points.is_empty() && points.iter().all(|p| p.get("notTried").is_none())
                })
        }
        Step::Measure | Step::Foreground => false,
    }
}

/// A click test that was cut short leaves a stub without points. It must not take
/// the place of the last complete result.
fn cut_short(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| {
        serde_json::from_slice::<Value>(&bytes).map_or(true, |v| v.get("points").is_none())
    })
}

/// Renames the result of an earlier run to `<name>-truoc.json`, over the one
/// before it.
fn set_aside(dir: &Path, file: &str) -> std::io::Result<()> {
    let from = dir.join(file);
    if !from.try_exists()? {
        return Ok(());
    }
    if file == Step::Click.report() && cut_short(&from) {
        return Ok(());
    }
    let to = dir.join(file.replace(".json", "-truoc.json"));
    results::rename(&from, &to)
}

/// What the run did, kept beside the results. No path and no machine name.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    started_at_utc: String,
    /// `None` while running, and for good if the app is killed.
    finished_at_utc: Option<String>,
    mode: &'static str,
    stopped: bool,
    notes: Vec<&'static str>,
    steps: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    name: &'static str,
    file: &'static str,
    /// "notRun", "running", "measured", "notMeasured" or "stopped".
    state: &'static str,
    message: &'static str,
}

impl Record {
    fn new(quick: bool) -> Self {
        Self {
            started_at_utc: report::utc_time(SystemTime::now()),
            finished_at_utc: None,
            mode: if quick { "quick" } else { "full" },
            stopped: false,
            notes: Vec::new(),
            steps: STEPS
                .iter()
                .map(|step| Entry {
                    name: step.name(),
                    file: step.report(),
                    state: "notRun",
                    message: "chưa chạy",
                })
                .collect(),
        }
    }

    fn set(&mut self, index: usize, state: &'static str, message: &'static str) {
        if let Some(entry) = self.steps.get_mut(index) {
            entry.state = state;
            entry.message = message;
        }
    }

    fn all_measured(&self) -> bool {
        self.steps.iter().all(|entry| entry.state == "measured")
    }

    /// A failure is told to the user; the measurement goes on.
    fn write(&self, dir: &Path, updates: &Channel<Update>) {
        let written = serde_json::to_string_pretty(self)
            .map_err(std::io::Error::other)
            .and_then(|json| results::write_atomic(&dir.join(RECORD_FILE), &json));
        if let Err(error) = written {
            crate::log(&format!(
                "panel: cannot write {RECORD_FILE}: {}",
                error.kind()
            ));
            let _ = updates.send(Update::Warning {
                text: format!(
                    "Không ghi được {RECORD_FILE} ({}).",
                    results::describe(error.kind())
                ),
            });
        }
    }
}

/// Says a line of `--measure` in words for the user. `done` counts its runs.
fn translate(line: &str, done: &mut usize, total: usize) -> Option<String> {
    let rest = line.strip_prefix("measure: ")?;
    let approach = |name: &str| {
        if name == "layers" {
            "hai lớp"
        } else {
            "một lớp"
        }
    };
    if let Some(name) = rest.strip_prefix("warm-up, ") {
        return Some(format!("Chạy làm nóng, cách {}", approach(name)));
    }
    if rest.starts_with("failed: ") {
        return Some("Lần đo vừa rồi bị lỗi, đã ghi vào báo cáo".to_string());
    }
    let mut parts = rest.strip_prefix("round ")?.split(", ").skip(1);
    let name = parts.next()?;
    let notes = parts.next()?.strip_suffix(" note(s)")?;
    *done += 1;
    Some(format!(
        "Lần đo {done}/{total}: cách {}, {notes} note",
        approach(name)
    ))
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Update {
    Step {
        index: usize,
        total: usize,
        name: &'static str,
    },
    Detail {
        text: String,
    },
    Done {
        index: usize,
        name: &'static str,
        measured: bool,
        message: &'static str,
    },
    /// Something the user should know that does not stop the measurement.
    Warning {
        text: String,
    },
    /// The end of the measurement, stopped or not.
    #[serde(rename_all = "camelCase")]
    Finished {
        stopped: bool,
        all_measured: bool,
    },
}

#[derive(Default)]
struct Shared {
    running: AtomicBool,
    stop: AtomicBool,
    /// The app is leaving: no window may be touched any more.
    closing: AtomicBool,
    child: Mutex<Option<Child>>,
}

#[derive(Clone, Default)]
pub struct Panel(Arc<Shared>);

/// Lets go of the test's stdin, and kills it if that does not end it.
fn end(mut child: Child) {
    drop(child.stdin.take());
    let until = Instant::now() + EXIT_GRACE;
    while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
        std::thread::sleep(POLL);
    }
    // Errors only mean that it already exited.
    let _ = child.kill();
    let _ = child.wait();
}

impl Panel {
    pub fn is_running(&self) -> bool {
        self.0.running.load(Ordering::SeqCst)
    }

    fn stopped(&self) -> bool {
        self.0.stop.load(Ordering::SeqCst)
    }

    fn child(&self) -> MutexGuard<'_, Option<Child>> {
        self.0.child.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Called when the app leaves; returns once the running test is gone.
    pub fn shutdown(&self) {
        self.0.closing.store(true, Ordering::SeqCst);
        self.0.stop.store(true, Ordering::SeqCst);
        // Also waits for a test that the worker is ending right now.
        self.end_child();
        // Not for ever: the worker may be waiting on a window that is gone.
        let until = Instant::now() + RECORD_GRACE;
        while self.is_running() && Instant::now() < until {
            std::thread::sleep(POLL);
        }
    }

    /// Ends the running test, if there still is one.
    fn end_child(&self) {
        let mut slot = self.child();
        if let Some(child) = slot.take() {
            end(child);
        }
    }

    /// Runs one test to its end. `None` when the user stopped it.
    fn run_step(
        &self,
        step: Step,
        dir: &Path,
        quick: bool,
        updates: &Channel<Update>,
    ) -> Option<End> {
        let lines = match self.spawn(step, dir, quick) {
            Ok(lines) => lines?,
            Err(error) => {
                crate::log(&format!("panel: cannot start {}: {error}", step.flag()));
                return Some(End::NotStarted);
            }
        };
        let started = Instant::now();
        let (mut done, total) = (0, measure::planned_runs(quick));
        let mut report_lines = |lines: &Receiver<String>| {
            for line in lines.try_iter() {
                if step == Step::Measure
                    && let Some(text) = translate(&line, &mut done, total)
                {
                    // Fails once the window is gone, when nobody is left to tell.
                    let _ = updates.send(Update::Detail { text });
                }
            }
        };
        loop {
            report_lines(&lines);
            // `None` once `shutdown` has taken the child away.
            let status = self.child().as_mut()?.try_wait().unwrap_or(None);
            if self.stopped() {
                self.end_child();
                return None;
            }
            if let Some(status) = status {
                self.child().take();
                report_lines(&lines);
                return Some(End::Code(status.code()));
            }
            if started.elapsed() > step.limit() {
                self.end_child();
                return Some(End::TimedOut);
            }
            std::thread::sleep(POLL);
        }
    }

    /// Starts the test and returns the lines of its stderr. `None` when a stop
    /// came first.
    fn spawn(
        &self,
        step: Step,
        dir: &Path,
        quick: bool,
    ) -> std::io::Result<Option<Receiver<String>>> {
        let mut slot = self.child();
        // Under the lock, so that `shutdown` cannot miss a child born late.
        if self.stopped() {
            return Ok(None);
        }
        let mut child = Command::new(std::env::current_exe()?)
            .args(step.args(dir, quick))
            .env(STEP_ENV, step.flag())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let pipe = child.stderr.take();
        *slot = Some(child);
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            // To the end even if nobody listens, so the test never blocks. Not
            // joined: a helper may hold the pipe longer than the test lives.
            for line in pipe
                .into_iter()
                .flat_map(|pipe| BufReader::new(pipe).split(b'\n').map_while(Result::ok))
            {
                let _ = send.send(String::from_utf8_lossy(&line).trim_end().to_string());
            }
        });
        Ok(Some(lines))
    }

    fn measure_all(&self, app: &AppHandle, dir: &Path, quick: bool, updates: &Channel<Update>) {
        // Until this returns, however it does.
        let _awake = power::stay_awake();
        let mut record = Record::new(quick);
        let click = dir.join(Step::Click.report());
        if cut_short(&click) {
            record.notes.push(
                "click-test.json cũ chưa đo xong nên không đổi tên đè lên click-test-truoc.json",
            );
        }
        // All of them now, so that a run that is cut short leaves no old result
        // under a current name.
        let in_the_way: Vec<Step> = STEPS
            .into_iter()
            .filter(|step| {
                step.earlier().is_some_and(|file| {
                    set_aside(dir, file)
                        .inspect_err(|error| {
                            crate::log(&format!("panel: cannot rename {file}: {}", error.kind()));
                        })
                        .is_err()
                })
            })
            .collect();
        record.write(dir, updates);
        // The notes would be in the way of every test.
        close_all_notes(app);
        // The capture test needs the shortcut for itself.
        capture::release(app);
        // The measured notes are always on top: without this, "Dừng" could not
        // be brought above them.
        let before = move_to_corner(app);
        set_on_top(app, true);
        let mut minimized = false;
        for (index, step) in STEPS.into_iter().enumerate() {
            if self.stopped() {
                break;
            }
            let name = step.name();
            let _ = updates.send(Update::Step {
                index: index + 1,
                total: STEPS.len(),
                name,
            });
            // Once only: a user who brought the window back to press "Dừng"
            // keeps it.
            if step != Step::Measure && !minimized {
                minimized = true;
                set_on_top(app, false);
                set_minimized(app, true);
                std::thread::sleep(SETTLE);
            }
            record.set(index, "running", "đang chạy");
            record.write(dir, updates);
            let (measured, message) = if in_the_way.contains(&step) {
                (
                    false,
                    "không đo: không đổi tên được file kết quả cũ, hãy đóng app đang mở file đó",
                )
            } else {
                let path = dir.join(step.report());
                let before = modified(&path);
                let Some(end) = self.run_step(step, dir, quick, updates) else {
                    record.set(index, "stopped", "đã dừng giữa chừng");
                    break;
                };
                let report = (modified(&path) != before)
                    .then(|| std::fs::read(&path).ok())
                    .flatten()
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                interpret(step, end, report.as_ref())
            };
            let state = if measured { "measured" } else { "notMeasured" };
            record.set(index, state, message);
            record.write(dir, updates);
            let _ = updates.send(Update::Done {
                index: index + 1,
                name,
                measured,
                message,
            });
        }
        let stopped = self.stopped();
        record.stopped = stopped;
        record.finished_at_utc = Some(report::utc_time(SystemTime::now()));
        record.write(dir, updates);
        if !self.0.closing.load(Ordering::SeqCst) {
            set_on_top(app, false);
            if minimized {
                set_minimized(app, false);
                std::thread::sleep(SETTLE);
            }
            if let Some(before) = &before {
                put_back(app, before);
            }
            capture::reclaim(app);
        }
        self.0.running.store(false, Ordering::SeqCst);
        let _ = updates.send(Update::Finished {
            stopped,
            all_measured: record.all_measured(),
        });
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

/// Returns once the note windows are gone: the last one to go takes the control
/// window off the top, which must not happen after it was put there.
fn close_all_notes(app: &AppHandle) {
    let request = app.state::<Scene>().request();
    if let Err(error) = scene::close(app, |other| other < request) {
        crate::log(&format!("panel: cannot close the notes: {error}"));
    }
    let until = Instant::now() + EXIT_GRACE;
    while app
        .webview_windows()
        .keys()
        .any(|label| scene::is_note_window(label))
        && Instant::now() < until
    {
        std::thread::sleep(POLL);
    }
    std::thread::sleep(SETTLE);
}

fn control(app: &AppHandle, doing: impl FnOnce(WebviewWindow) -> tauri::Result<()>) {
    let Some(window) = app.get_webview_window(crate::CONTROL_LABEL) else {
        return;
    };
    if let Err(error) = doing(window) {
        crate::log(&format!("panel: cannot move the control window: {error}"));
    }
}

/// Where the control window was before the measurement.
struct Geometry {
    maximized: bool,
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
}

/// Small, in the bottom right corner: the notes are laid out from the top left,
/// and one that is wholly covered may not paint. Returns what `put_back` needs.
fn move_to_corner(app: &AppHandle) -> Option<Geometry> {
    let mut before = None;
    control(app, |window| {
        let maximized = window.is_maximized()?;
        if maximized {
            window.unmaximize()?;
            // A maximized window takes no new size.
            std::thread::sleep(SETTLE);
        }
        let (position, size) = (window.outer_position()?, window.inner_size()?);
        before = Some(Geometry {
            maximized,
            position,
            size,
        });
        let Some(monitor) = window.current_monitor()? else {
            return Ok(());
        };
        let outer = window.outer_size()?;
        let frame = (
            outer.width.saturating_sub(size.width),
            outer.height.saturating_sub(size.height),
        );
        let area = monitor.work_area();
        let (width, height) = SMALL;
        let wanted: PhysicalSize<u32> =
            LogicalSize::new(width, height).to_physical(monitor.scale_factor());
        let small = PhysicalSize::new(
            wanted.width.min(area.size.width.saturating_sub(frame.0)),
            wanted.height.min(area.size.height.saturating_sub(frame.1)),
        );
        window.set_size(small)?;
        let free = |space: u32, taken: u32| space.saturating_sub(taken) as i32;
        window.set_position(PhysicalPosition::new(
            area.position.x + free(area.size.width, small.width + frame.0),
            area.position.y + free(area.size.height, small.height + frame.1),
        ))
    });
    before
}

fn put_back(app: &AppHandle, before: &Geometry) {
    control(app, |window| {
        // The user may have maximized it meanwhile.
        window.unmaximize()?;
        std::thread::sleep(SETTLE);
        window.set_size(before.size)?;
        window.set_position(before.position)?;
        if before.maximized {
            window.maximize()?;
        }
        Ok(())
    });
}

fn set_on_top(app: &AppHandle, on_top: bool) {
    control(app, |window| window.set_always_on_top(on_top));
}

fn set_minimized(app: &AppHandle, minimized: bool) {
    control(app, |window| {
        if minimized {
            window.minimize()
        } else {
            window.unminimize().and_then(|()| window.set_focus())
        }
    });
}

// Async, and the work on a thread of its own: it touches windows.
/// Starts the measurement; `mode` is "full" or "quick". Returns at once.
#[tauri::command]
pub async fn start_measure(
    window: WebviewWindow,
    panel: State<'_, Panel>,
    mode: String,
    on_update: Channel<Update>,
) -> Result<(), String> {
    results::only_control(&window)?;
    let quick = match mode.as_str() {
        "quick" => true,
        "full" => false,
        _ => return Err("Không có kiểu đo này.".to_string()),
    };
    let panel = panel.inner().clone();
    if panel.0.running.swap(true, Ordering::SeqCst) {
        return Err("Đang đo rồi.".to_string());
    }
    panel.0.stop.store(false, Ordering::SeqCst);
    let app = window.app_handle().clone();
    let dir = results::create_folder(&app).inspect_err(|_| {
        panel.0.running.store(false, Ordering::SeqCst);
    })?;
    std::thread::spawn(move || panel.measure_all(&app, &dir, quick, &on_update));
    Ok(())
}

#[tauri::command]
pub fn stop_measure(window: WebviewWindow, panel: State<'_, Panel>) -> Result<(), String> {
    results::only_control(&window)?;
    panel.0.stop.store(true, Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_steps_run_in_order_with_their_own_files() {
        let flags: Vec<_> = STEPS.iter().map(|s| s.flag()).collect();
        assert_eq!(
            flags,
            [
                "--measure",
                "--foreground-test",
                "--capture-test",
                "--click-test"
            ]
        );
        let files: std::collections::BTreeSet<_> = STEPS.iter().map(|s| s.report()).collect();
        assert_eq!(files.len(), STEPS.len());
    }

    #[test]
    fn only_the_first_step_has_a_quick_form() {
        for step in STEPS {
            let args = step.args(Path::new("out"), true);
            assert_eq!(args.len() == 3, step == Step::Measure, "{step:?}");
            assert_eq!(step.args(Path::new("out"), false).len(), 2);
        }
    }

    #[test]
    fn earlier_results_are_set_aside_over_older_ones() {
        let files: Vec<_> = STEPS.iter().filter_map(|s| s.earlier()).collect();
        assert_eq!(
            files,
            ["foreground.json", "capture.json", "click-test.json"]
        );
        let dir = std::env::temp_dir().join(format!("fudy-aside-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let read = |name| std::fs::read_to_string(dir.join(name)).ok();
        assert!(set_aside(&dir, "capture.json").is_ok());
        for run in ["1", "2"] {
            assert!(std::fs::write(dir.join("capture.json"), run).is_ok());
            assert!(set_aside(&dir, "capture.json").is_ok());
            assert_eq!(read("capture.json"), None);
            assert_eq!(read("capture-truoc.json").as_deref(), Some(run));
        }
        // A folder in the way makes the rename fail.
        assert!(std::fs::write(dir.join("foreground.json"), "3").is_ok());
        assert!(std::fs::create_dir_all(dir.join("foreground-truoc.json/x")).is_ok());
        assert!(set_aside(&dir, "foreground.json").is_err());
        assert!(std::fs::remove_dir_all(&dir).is_ok());
    }

    #[test]
    fn the_record_is_done_only_when_every_step_measured() {
        let mut record = Record::new(true);
        for index in 0..STEPS.len() {
            assert!(!record.all_measured());
            record.set(index, "measured", "đo xong");
        }
        assert!(record.all_measured());
        record.set(2, "notMeasured", "không đo được");
        assert!(!record.all_measured());
        let json = serde_json::to_string(&record).unwrap_or_default();
        assert!(json.contains(r#""mode":"quick""#), "{json}");
        assert!(json.contains(r#""finishedAtUtc":null"#), "{json}");
    }

    #[test]
    fn exit_codes_say_measured_or_not() {
        for step in STEPS {
            assert!(interpret(step, End::Code(Some(0)), None).0);
            for end in [
                End::Code(Some(1)),
                End::Code(Some(2)),
                End::Code(None),
                End::TimedOut,
                End::NotStarted,
            ] {
                assert!(!interpret(step, end, None).0, "{step:?} {end:?}");
            }
        }
    }

    #[test]
    fn a_failed_check_is_still_measured() {
        let one = End::Code(Some(1));
        let click = |error: Value, point: Value| {
            let report = json!({ "error": error, "points": [point] });
            interpret(Step::Click, one, Some(&report)).0
        };
        assert!(click(Value::Null, json!({ "passed": false })));
        assert!(!click(Value::Null, json!({ "notTried": "no gap" })));
        assert!(click(Value::Null, json!({ "observed": {} })));
        assert!(!click(json!("the test did not finish"), json!({})));
        let capture = |complete: bool, misses: u32| {
            let report =
                json!({ "complete": complete, "summary": { "trials": 50, "misses": misses } });
            interpret(Step::Capture, one, Some(&report)).0
        };
        assert!(capture(true, 0));
        assert!(!capture(true, 50));
        assert!(!capture(false, 0));
    }

    #[test]
    fn progress_of_the_measurement_is_said_in_vietnamese() {
        let mut done = 0;
        let mut say = |line| translate(line, &mut done, 6);
        assert_eq!(
            say("measure: warm-up, overlay").as_deref(),
            Some("Chạy làm nóng, cách một lớp")
        );
        assert_eq!(
            say("measure: round 1, layers, 10 note(s)").as_deref(),
            Some("Lần đo 1/6: cách hai lớp, 10 note")
        );
        assert_eq!(
            say("measure: round 1, overlay, 1 note(s)").as_deref(),
            Some("Lần đo 2/6: cách một lớp, 1 note")
        );
        assert!(say("measure: failed: something").is_some());
        assert_eq!(say("(app:1): Gtk-WARNING **"), None);
        assert_eq!(say("measure: cannot write the report"), None);
    }

    #[test]
    fn a_cut_short_click_test_does_not_replace_the_last_complete_one() {
        let dir = std::env::temp_dir().join(format!("fudy-cut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let (now, earlier) = (
            dir.join("click-test.json"),
            dir.join("click-test-truoc.json"),
        );
        let read = |path| std::fs::read_to_string(path).unwrap_or_default();

        let whole = r#"{"passed": true, "points": []}"#;
        assert!(std::fs::write(&now, whole).is_ok());
        assert!(set_aside(&dir, "click-test.json").is_ok());
        assert_eq!(read(&earlier), whole);

        let stub = r#"{"passed": false, "error": "the test did not finish"}"#;
        assert!(std::fs::write(&now, stub).is_ok());
        assert!(set_aside(&dir, "click-test.json").is_ok());
        assert_eq!(read(&earlier), whole);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
