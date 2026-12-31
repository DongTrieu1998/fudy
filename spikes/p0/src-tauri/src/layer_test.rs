//! The part of `--click-test` that only two layers need: another app covering the
//! normal layer, the group coming back, switching a note over, Win+D. Real input
//! for every click; notes are only moved into place through the page.

use std::io::Write;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::args::Approach;
use crate::click_test::{self, BACKDROP, BACKDROP_COLOUR, BACKDROP_TITLE};
use crate::click_through;
use crate::scene::{self, Plan, Scene};

/// Points of a paper, in CSS pixels from its corner: in the padding beside the
/// text, where nothing but paper is ever drawn; on the text side, to click; the
/// middle of the pin button; just inside and just outside the top left corner.
const SPOT: (f64, f64) = (230.0, 100.0);
const BODY: (f64, f64) = (40.0, 100.0);
const PIN: (f64, f64) = (195.0, 177.0);
const INSIDE: (f64, f64) = (3.0, 3.0);
const OUTSIDE: (f64, f64) = (-3.0, -3.0);
/// How far above the foot of the page, and from its left, the point beside the
/// papers is: in the half that the backdrop keeps, empty in both layers.
const BESIDE: (f64, f64) = (40.0, 40.0);
const PAPER: (f64, f64) = (240.0, 200.0);
/// A sample further apart than this could miss a blink.
const LONGEST_GAP: Duration = Duration::from_millis(50);

/// Where the papers are put, in CSS pixels of the overlay: U1, and P over its top
/// right corner. U2 goes into the right half of the screen, at U1's height.
const FIRST: (f64, f64) = (60.0, 220.0);
const PINNED: (f64, f64) = (240.0, 70.0);

const NO_PIXELS: &str = "no compositor: see-through parts show black";
const NOT_PAINTED: &str = "the other page never said it had painted";
/// Why a check after a press of Win+D cannot be judged.
#[cfg(any(windows, test))]
const NOT_BESIDE: &str = "the other app was not beside the papers before Win+D";
#[cfg(any(windows, test))]
const NOTHING: &str = "Win+D did nothing";
#[cfg(any(windows, test))]
const DESKTOP_STAYED: &str = "the desktop did not go away";
#[cfg(any(windows, test))]
const NOT_FRONT: &str = "the other app did not come to the front";

/// Time for the windows and the other process to act.
fn settle(millis: u64) {
    std::thread::sleep(Duration::from_millis(millis));
}

/// The window that holds a note.
fn holder(app: &AppHandle, plans: &[Plan], note: u32) -> Result<String, String> {
    let scene = app.state::<Scene>();
    plans
        .iter()
        .find(|plan| scene.holds(&plan.label, note))
        .map(|plan| plan.label.clone())
        .ok_or_else(|| format!("no window holds note {note}"))
}

fn window(app: &AppHandle, label: &str) -> Result<WebviewWindow, String> {
    app.get_webview_window(label)
        .ok_or_else(|| format!("window {label} is gone"))
}

/// Puts a note into the wanted layer through the page's own button.
pub fn set_layer(app: &AppHandle, plans: &[Plan], note: u32, pinned: bool) -> Result<(), String> {
    let label = holder(app, plans, note)?;
    if scene::is_normal_layer(&label) != pinned {
        return Ok(());
    }
    window(app, &label)?
        .eval(format!(
            "document.querySelector('[data-note=\"{note}\"] .pin').click()"
        ))
        .map_err(|e| e.to_string())?;
    let asked = Instant::now();
    while holder(app, plans, note)? == label {
        if asked.elapsed() > Duration::from_secs(5) {
            return Err(format!("note {note} did not leave {label}"));
        }
        settle(50);
    }
    // For the other page to draw it and this one to drop it.
    settle(1000);
    Ok(())
}

/// Raises a window of this app, as `switch_layer` does.
pub fn raise(app: &AppHandle, label: &str) -> Result<(), String> {
    let target = window(app, label)?;
    app.run_on_main_thread(move || {
        if let Err(error) = click_through::raise(&target) {
            crate::log(&format!("cannot raise {}: {error}", target.label()));
        }
    })
    .map_err(|e| e.to_string())?;
    settle(500);
    Ok(())
}

/// Sends an order to the backdrop and gives it time to act.
fn tell(backdrop: &mut Child, order: &str) -> Result<(), String> {
    let stdin = backdrop.stdin.as_mut().ok_or("the backdrop has no input")?;
    writeln!(stdin, "{order}")
        .and_then(|()| stdin.flush())
        .map_err(|e| format!("cannot tell the backdrop {order}: {e}"))?;
    settle(1500);
    Ok(())
}

#[cfg(windows)]
fn can_read_pixels() -> bool {
    true
}

#[cfg(target_os = "linux")]
fn can_read_pixels() -> bool {
    click_through::has_compositor()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn can_read_pixels() -> bool {
    false
}

fn pixel(point: (i32, i32)) -> Option<(u8, u8, u8)> {
    #[cfg(any(windows, target_os = "linux"))]
    return click_through::screen_pixel(point);
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = point;
        None
    }
}

/// Not just "unlike the backdrop": a window that lost its transparency is black.
fn is_paper((r, g, b): (u8, u8, u8)) -> bool {
    r.min(g).min(b) > 150
}

fn is_near(a: (u8, u8, u8), b: (u8, u8, u8)) -> bool {
    a.0.abs_diff(b.0)
        .max(a.1.abs_diff(b.1))
        .max(a.2.abs_diff(b.2))
        < 8
}

/// Where the point beside the papers goes on a page of this size, in CSS
/// pixels, or why the set-up does not fit on it.
fn beside((width, height): (f64, f64)) -> Result<(f64, f64), String> {
    // P within the left half; BESIDE clear of U1 and its shadow.
    let least = (
        2.0 * (PINNED.0 + PAPER.0 + 10.0),
        FIRST.1 + PAPER.1 + 2.0 * BESIDE.1,
    );
    if width < least.0 || height < least.1 {
        return Err(format!(
            "the screen is too small for the layer checks: {width:.0}×{height:.0}, need {}×{}",
            least.0, least.1
        ));
    }
    Ok((BESIDE.0, height - BESIDE.1))
}

/// What a pixel was seen to hold while something else went on.
#[derive(Default)]
struct Watched {
    samples: u32,
    bad: u32,
    longest_gap: Duration,
}

impl Watched {
    /// Whether the note stayed, or why that cannot be told. A bad sample is a
    /// failure however few there were. `painted` says that the watching lasted
    /// until the other page had drawn the note.
    fn stayed(&self, painted: bool) -> Result<bool, &'static str> {
        if self.bad > 0 || self.samples == 0 {
            Ok(false)
        } else if !painted {
            Err(NOT_PAINTED)
        } else if self.longest_gap > LONGEST_GAP {
            Err("sampled too slowly")
        } else {
            Ok(true)
        }
    }
}

/// Waits for the other page to say it has painted `note`, which it may do late
/// if the webview holds its timers back, then a little more for the first page to
/// drop its copy. False if it never said so.
fn await_painted(scene: &Scene, note: u32) -> bool {
    let asked = Instant::now();
    while !scene.has_painted(note) {
        if asked.elapsed() > Duration::from_secs(5) {
            return false;
        }
        settle(20);
    }
    settle(500);
    true
}

/// Reads a pixel as fast as it can while `doing`.
fn watch(
    point: (i32, i32),
    doing: impl FnOnce() -> Result<(), String>,
) -> (Watched, Option<String>) {
    let stop = AtomicBool::new(false);
    std::thread::scope(|threads| {
        let watching = threads.spawn(|| {
            let mut seen = Watched::default();
            let mut last = Instant::now();
            while !stop.load(Ordering::SeqCst) {
                let colour = pixel(point);
                let now = Instant::now();
                seen.longest_gap = seen.longest_gap.max(now - last);
                last = now;
                seen.samples += 1;
                if !colour.is_some_and(is_paper) {
                    seen.bad += 1;
                }
            }
            seen
        });
        settle(50);
        let done = doing();
        stop.store(true, Ordering::SeqCst);
        // A reader that died has seen nothing, which fails the check.
        (watching.join().unwrap_or_default(), done.err())
    })
}

/// Whether a paper looks as it did, or `None` if it was no paper to begin with.
#[cfg(any(windows, test))]
fn same_paper(before: Option<(u8, u8, u8)>, now: Option<(u8, u8, u8)>) -> Option<bool> {
    let before = before.filter(|colour| is_paper(*colour))?;
    Some(now.is_some_and(|now| is_near(before, now)))
}

/// One thing to do, or to wait to see, between the presses of Win+D.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The other app is seen beside the papers.
    Beside,
    Press,
    /// It leaves that point, which is what shows that Win+D happened.
    Gone,
    /// It is seen there again.
    Back,
    /// It is told to come to the front.
    Front,
}

/// The groups of checks around the presses, each with why it cannot be judged.
#[cfg(any(windows, test))]
#[derive(Debug, PartialEq)]
// Only the Windows desktop reads the reasons; elsewhere the tests compare them.
#[cfg_attr(not(windows), allow(dead_code))]
enum Part {
    /// What the first press does, only to be recorded.
    Pressed,
    Twice(Result<(), &'static str>),
    ThenAnother(Result<(), &'static str>),
}

#[cfg(any(windows, test))]
trait Desktop {
    /// False if it was not seen, or could not be done.
    fn take(&mut self, step: Step) -> bool;
    fn judge(&mut self, part: Part);
}

/// Win+D twice, then once more followed by the other app. Win+D is a toggle, so
/// nothing is pressed again after a press that was not seen to do its work: it
/// could bring up the desktop instead of taking it away.
#[cfg(any(windows, test))]
fn press_in_turn(desktop: &mut impl Desktop) {
    fn need(d: &mut impl Desktop, step: Step, why: &'static str) -> Result<(), &'static str> {
        d.take(step).then_some(()).ok_or(why)
    }
    // The point must show the other app first, or its absence proves nothing.
    fn send_away(d: &mut impl Desktop) -> Result<(), &'static str> {
        need(d, Step::Beside, NOT_BESIDE)?;
        need(d, Step::Press, NOTHING)?;
        need(d, Step::Gone, NOTHING)
    }
    let away = send_away(desktop);
    desktop.judge(Part::Pressed);
    let twice = away.and_then(|()| {
        need(desktop, Step::Press, DESKTOP_STAYED)?;
        need(desktop, Step::Back, DESKTOP_STAYED)
    });
    desktop.judge(Part::Twice(twice));
    let then = twice.and_then(|()| {
        let away = send_away(desktop);
        let front = need(desktop, Step::Front, NOT_FRONT)
            .and_then(|()| need(desktop, Step::Back, NOT_FRONT));
        away.and(front)
    });
    if then.is_err() {
        // Whatever happened, try not to leave the machine on an empty desktop.
        desktop.take(Step::Front);
    }
    desktop.judge(Part::ThenAnother(then));
}

/// The presses on the real desktop.
#[cfg(windows)]
struct WinD<'a, 'b> {
    test: &'a mut Test<'b>,
    /// What P, U1 and U2 showed with the group raised.
    raised: [Option<(u8, u8, u8)>; 3],
}

#[cfg(windows)]
impl Desktop for WinD<'_, '_> {
    fn take(&mut self, step: Step) -> bool {
        let done = match step {
            Step::Beside => Ok(self.test.is_beside(true)),
            Step::Press => click_through::press_win_d().map(|()| true),
            Step::Gone => {
                let gone = self.test.wait_beside(false);
                // For the animation to finish, and still gone then: no flicker.
                settle(1500);
                Ok(gone && self.test.is_beside(false))
            }
            Step::Back => {
                let back = self.test.wait_beside(true);
                settle(1000);
                Ok(back && self.test.is_beside(true))
            }
            Step::Front => tell(self.test.backdrop, "front").map(|()| true),
        };
        done.unwrap_or_else(|error| {
            crate::log(&format!("Win+D: {error}"));
            false
        })
    }

    fn judge(&mut self, part: Part) {
        let test = &mut *self.test;
        match part {
            Part::Pressed => test.observe("Win+D: what it does"),
            Part::Twice(seen) => {
                for ((name, paper), before) in ["P", "U1", "U2"]
                    .into_iter()
                    .zip([PINNED, FIRST, test.second])
                    .zip(self.raised)
                {
                    let name = format!("Win+D twice: {name} is not lost");
                    match seen {
                        // Windows may put the other app back above the group. That
                        // covers U1, as it may any unpinned note.
                        Ok(()) if paper == FIRST => test.as_before_or_covered(&name, before),
                        Ok(()) => test.as_before(&name, paper, before),
                        Err(why) => test.record(&name, json!({ "notTried": why })),
                    }
                }
                test.observe("Win+D twice: the windows");
                let click = "Win+D twice: U2 gets its click";
                let group = "Win+D twice: U1 comes back with the group";
                match seen {
                    Ok(()) => {
                        test.click_second(click);
                        test.as_before(group, FIRST, self.raised[1]);
                        test.observe("Win+D twice: the windows after the click");
                    }
                    Err(why) => {
                        test.record(click, json!({ "notTried": why }));
                        test.record(group, json!({ "notTried": why }));
                    }
                }
            }
            Part::ThenAnother(seen) => {
                test.observe("Win+D, then another app: the windows");
                let drawn = "Win+D, then another app: U2 is drawn";
                let click = "Win+D, then another app: U2 gets its click";
                let group = "Win+D, then another app: U1 comes back with the group";
                match seen {
                    Ok(()) => {
                        test.as_before(drawn, test.second, self.raised[2]);
                        test.click_second(click);
                        test.as_before(group, FIRST, self.raised[1]);
                    }
                    Err(why) => {
                        test.record(drawn, json!({ "notTried": why }));
                        test.record(click, json!({ "notTried": why }));
                        test.record(group, json!({ "notTried": why }));
                    }
                }
            }
        }
    }
}

struct Test<'a> {
    app: &'a AppHandle,
    plans: Vec<Plan>,
    hits: &'a Receiver<String>,
    points: &'a mut Vec<Value>,
    backdrop: &'a mut Child,
    /// The layers of the primary monitor.
    pinned: String,
    normal: String,
    /// The corner of their page on screen, and the pixels of a CSS pixel.
    origin: (f64, f64),
    scale: f64,
    /// Where the right half's paper is, in CSS pixels of the page.
    second: (f64, f64),
    /// What that paper showed at its first click that reached it.
    second_colour: Option<(u8, u8, u8)>,
    /// The point beside the papers, in CSS pixels of the page.
    beside: (f64, f64),
    /// How the last switch under check was painted, while it is under check.
    painted: Option<Value>,
    /// The notes: P, U1, U2.
    notes: [u32; 3],
    pixels: bool,
}

impl Test<'_> {
    /// A screen pixel: `offset` from `paper`, both in CSS pixels of the page.
    fn at(&self, paper: (f64, f64), offset: (f64, f64)) -> (i32, i32) {
        let along = |origin: f64, css: f64| (origin + css * self.scale).floor() as i32;
        (
            along(self.origin.0, paper.0 + offset.0),
            along(self.origin.1, paper.1 + offset.1),
        )
    }

    fn record(&mut self, name: &str, mut entry: Value) {
        entry["approach"] = json!(format!("{:?}", Approach::Layers));
        entry["point"] = json!(name);
        if let Some(painted) = &self.painted {
            entry["painted by"] = painted.clone();
        }
        self.points.push(entry);
    }

    fn check(&mut self, name: &str, passed: bool, actual: Value) {
        self.record(name, json!({ "passed": passed, "actual": actual }));
    }

    /// A check that reads the screen, or says why it could not.
    fn check_pixels(&mut self, name: &str, look: impl FnOnce(&Self) -> (bool, Value)) {
        if self.pixels {
            let (passed, actual) = look(self);
            self.check(name, passed, actual);
        } else {
            self.record(name, json!({ "skipped": NO_PIXELS }));
        }
    }

    fn drawn(&mut self, name: &str, point: (i32, i32)) {
        self.check_pixels(name, |_| {
            let seen = pixel(point);
            (seen.is_some_and(is_paper), json!(seen))
        });
    }

    fn covered(&mut self, name: &str, point: (i32, i32)) {
        self.check_pixels(name, |_| {
            let seen = pixel(point);
            (
                seen.is_some_and(|c| is_near(c, BACKDROP_COLOUR)),
                json!(seen),
            )
        });
    }

    /// Clicks, and says which window got it.
    fn click(&mut self, name: &str, point: (i32, i32), expected: &str) {
        while self.hits.try_recv().is_ok() {}
        let mut entry = json!({ "at": [point.0, point.1], "expected": expected });
        match click_test::click(point) {
            Ok(()) => {
                let actual = self.hits.recv_timeout(Duration::from_secs(3)).ok();
                entry["passed"] = json!(actual.as_deref() == Some(expected));
                entry["actual"] = json!(actual);
            }
            Err(error) => entry["notTried"] = json!(error),
        }
        self.record(name, entry);
        // Long enough that two clicks are not taken for a double click.
        settle(700);
    }

    /// Clicks U2, in the normal layer, only while its paper is seen there: it is
    /// in the right half, where the backdrop may not be and another app may.
    fn click_second(&mut self, name: &str) {
        let seen = self
            .pixels
            .then(|| pixel(self.at(self.second, SPOT)))
            .flatten();
        // Once a click has shown which colour U2 has, no other white window will do.
        let is_there = |colour| match self.second_colour {
            Some(known) => is_near(known, colour),
            None => is_paper(colour),
        };
        if self.pixels && !seen.is_some_and(is_there) {
            let actual = json!({ "not clicked: U2 is not drawn there": seen });
            self.check(name, false, actual);
            return;
        }
        let normal = self.normal.clone();
        self.click(name, self.at(self.second, BODY), &normal);
        if self.points.last().is_some_and(|p| p["passed"] == true) {
            self.second_colour = self.second_colour.or(seen);
        }
    }

    /// Moves a note through the page's own functions.
    fn place(&self, note: u32, (x, y): (f64, f64)) -> Result<(), String> {
        let label = holder(self.app, &self.plans, note)?;
        window(self.app, &label)?
            .eval(format!(
                "moveTo(document.querySelector('[data-note=\"{note}\"]'), {x}, {y}); updateShapes();"
            ))
            .map_err(|e| e.to_string())
    }

    fn set_up(&mut self) -> Result<(), String> {
        let [p, u1, u2] = self.notes;
        set_layer(self.app, &self.plans, p, true)?;
        set_layer(self.app, &self.plans, u1, false)?;
        set_layer(self.app, &self.plans, u2, false)?;
        self.place(p, PINNED)?;
        self.place(u1, FIRST)?;
        self.place(u2, self.second)?;
        // To be found again in the window manager's stack; the backdrop has its own.
        if cfg!(target_os = "linux") {
            for label in [&self.pinned, &self.normal] {
                window(self.app, label)?
                    .set_title(label)
                    .map_err(|e| e.to_string())?;
            }
        }
        tell(self.backdrop, "half")?;
        // The click makes this the program in front, which may then raise.
        let pinned = self.pinned.clone();
        self.click("set-up: the pinned paper", self.at(PINNED, BODY), &pinned);
        raise(self.app, &self.normal)
    }

    fn covered_by_another_app(&mut self) {
        let pinned = self.pinned.clone();
        self.click(
            "covered: a click beside the papers",
            self.at((0.0, 0.0), self.beside),
            BACKDROP,
        );
        self.covered("covered: the other app is over U1", self.at(FIRST, SPOT));
        self.click(
            "covered: a click where U1 was",
            self.at(FIRST, BODY),
            BACKDROP,
        );
        self.drawn("covered: P is still drawn", self.at(PINNED, SPOT));
        self.click("covered: P gets its click", self.at(PINNED, BODY), &pinned);
    }

    fn group_raised(&mut self) {
        let (pinned, normal) = (self.pinned.clone(), self.normal.clone());
        self.click_second("group raised: a click on U2");
        self.drawn("group raised: U1 is drawn again", self.at(FIRST, SPOT));
        self.click(
            "group raised: U1 gets its click",
            self.at(FIRST, BODY),
            &normal,
        );
        // P covers the top right corner of U1.
        self.click(
            "group raised: P stays above U1",
            self.at(FIRST, (210.0, 25.0)),
            &pinned,
        );
        let (passed, actual) = self.stacking();
        self.check(
            "group raised: pinned over normal over the other app",
            passed,
            actual,
        );
    }

    /// Whether the windows are stacked as they should be, and their places.
    #[cfg(windows)]
    fn stacking(&self) -> (bool, Value) {
        let places = window(self.app, &self.pinned).and_then(|pinned| {
            let normal = window(self.app, &self.normal)?;
            click_through::stack_places(&[&pinned, &normal], BACKDROP_TITLE)
        });
        match places {
            Ok(places) => (
                places.windows(2).all(|pair| pair[0] < pair[1]),
                json!({ "places from the top": places }),
            ),
            Err(error) => (false, json!(error)),
        }
    }

    #[cfg(target_os = "linux")]
    fn stacking(&self) -> (bool, Value) {
        let Some(titles) = click_through::stacked_titles() else {
            return (false, json!("the window manager does not say"));
        };
        let place = |title: &str| titles.iter().position(|t| t == title);
        let places = [BACKDROP_TITLE, &self.normal, &self.pinned].map(place);
        let passed = places.iter().all(Option::is_some) && places.is_sorted();
        (passed, json!({ "places from the bottom": places }))
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn stacking(&self) -> (bool, Value) {
        (false, json!(BACKDROP_TITLE))
    }

    fn click_through_both(&mut self) {
        let normal = self.normal.clone();
        self.click(
            "through: empty in the pinned layer, on U1",
            self.at(FIRST, BODY),
            &normal,
        );
        self.click(
            "through: empty in both layers",
            self.at((0.0, 0.0), self.beside),
            BACKDROP,
        );
        // That click put the other app over the group again.
        self.click_second("through: the group again");
    }

    #[cfg(windows)]
    fn out_of_the_switchers(&mut self) {
        for label in [self.pinned.clone(), self.normal.clone()] {
            let state = window(self.app, &label).and_then(|w| click_through::window_state(&w));
            let passed = state
                .as_ref()
                .is_ok_and(|s| s.tool_window && !s.app_window && s.visible && !s.iconic);
            let actual = state.map_or_else(|e| json!(e), |s| json!(s));
            self.check(
                &format!("not in the taskbar or Alt+Tab: {label}"),
                passed,
                actual,
            );
        }
    }

    /// Presses U1's button, watching that it never leaves the screen.
    fn switch(&mut self, name: &str, target: &str) -> Result<(), String> {
        let button = self.at(FIRST, PIN);
        let note = self.notes[1];
        let scene = self.app.state::<Scene>();
        // Only what this press leads to.
        scene.take_painted(note);
        let mut painted = false;
        let mut press = || {
            click_test::click(button)?;
            painted = await_painted(&scene, note);
            Ok(())
        };
        let watched = if self.pixels {
            Some(watch(self.at(FIRST, SPOT), press))
        } else {
            press()?;
            None
        };
        self.painted = Some(json!(scene.take_painted(note)));
        let all_along = format!("{name}: U1 is on screen all along");
        match watched {
            Some((seen, error)) => {
                let actual = json!({
                    "samples": seen.samples,
                    "bad": seen.bad,
                    "longest gap in ms": seen.longest_gap.as_secs_f64() * 1000.0,
                    "error": error,
                });
                match seen.stayed(painted) {
                    _ if error.is_some() => self.record(
                        &all_along,
                        json!({ "notTried": "the button was not clicked", "actual": actual }),
                    ),
                    Ok(stayed) => self.check(&all_along, stayed, actual),
                    Err(why) => {
                        self.record(&all_along, json!({ "notTried": why, "actual": actual }))
                    }
                }
            }
            None => self.record(&all_along, json!({ "skipped": NO_PIXELS })),
        }
        let label = holder(self.app, &self.plans, note)?;
        self.check(
            &format!("{name}: U1 moved over"),
            label == target,
            json!(label),
        );
        Ok(())
    }

    fn edges(&self) -> [Option<(u8, u8, u8)>; 2] {
        [INSIDE, OUTSIDE].map(|offset| pixel(self.at(FIRST, offset)))
    }

    fn same_edges(&mut self, name: &str, before: [Option<(u8, u8, u8)>; 2]) {
        self.check_pixels(name, |test| {
            let now = test.edges();
            let same = before
                .iter()
                .zip(&now)
                .all(|pair| matches!(pair, (Some(a), Some(b)) if is_near(*a, *b)));
            (same, json!({ "before": before, "now": now }))
        });
    }

    fn switching(&mut self) -> Result<(), String> {
        let (pinned, normal) = (self.pinned.clone(), self.normal.clone());
        let beside = self.at((0.0, 0.0), self.beside);
        let before = self.edges();
        self.switch("switching to pinned", &pinned)?;
        self.same_edges("switching to pinned: the edges are as before", before);
        self.click(
            "switching to pinned: U1 is in the pinned layer",
            self.at(FIRST, BODY),
            &pinned,
        );
        self.click("switching to pinned: a click beside", beside, BACKDROP);
        self.drawn(
            "switching to pinned: U1 stays over the other app",
            self.at(FIRST, SPOT),
        );
        self.switch("switching back", &normal)?;
        self.same_edges("switching back: the edges are as before", before);
        self.click(
            "switching back: U1 is in the normal layer",
            self.at(FIRST, BODY),
            &normal,
        );
        self.click("switching back: a click beside", beside, BACKDROP);
        self.covered("switching back: U1 is covered again", self.at(FIRST, SPOT));
        self.click(
            "switching back: a click where U1 was",
            self.at(FIRST, BODY),
            BACKDROP,
        );
        self.painted = None;
        Ok(())
    }

    /// What the page of a window says of its own visibility.
    fn visibility(&self, label: &str) -> Value {
        let (answer, answered) = std::sync::mpsc::channel();
        let asked = window(self.app, label).and_then(|w| {
            w.eval_with_callback("document.visibilityState", move |state| {
                let _ = answer.send(state);
            })
            .map_err(|e| e.to_string())
        });
        match asked.and_then(|()| {
            answered
                .recv_timeout(Duration::from_secs(3))
                .map_err(|e| e.to_string())
        }) {
            Ok(json) => serde_json::from_str(&json).unwrap_or(Value::String(json)),
            Err(error) => json!({ "not answered": error }),
        }
    }

    /// Unpins U1 while the other app covers the whole normal layer: its page
    /// may be holding frames back then.
    fn switching_under_cover(&mut self) -> Result<(), String> {
        let (pinned, normal) = (self.pinned.clone(), self.normal.clone());
        self.click_second("full cover: the group first");
        self.switch("full cover, pinning first", &pinned)?;
        self.painted = None;
        tell(self.backdrop, "full")?;
        let beside = self.at((0.0, 0.0), self.beside);
        self.click("full cover: a click beside", beside, BACKDROP);
        self.covered("full cover: U2 is covered", self.at(self.second, SPOT));
        let visibility = self.visibility(&normal);
        self.record(
            "full cover: what the normal page says of itself",
            json!({ "observed": { "document.visibilityState": visibility } }),
        );
        let before = self.edges();
        self.switch("full cover, unpinning", &normal)?;
        self.same_edges("full cover, unpinning: the edges are as before", before);
        self.drawn("full cover, unpinning: U1 is drawn", self.at(FIRST, SPOT));
        self.click(
            "full cover, unpinning: U1 is in the normal layer",
            self.at(FIRST, BODY),
            &normal,
        );
        self.painted = None;
        tell(self.backdrop, "half")
    }

    /// Something seen that is neither right nor wrong.
    #[cfg(windows)]
    fn observe(&mut self, name: &str) {
        let state = |label: &str| {
            window(self.app, label)
                .and_then(|w| click_through::window_state(&w))
                .map_or_else(|e| json!(e), |s| json!(s))
        };
        let pixels = [PINNED, FIRST, self.second].map(|paper| pixel(self.at(paper, SPOT)));
        let seen = json!({
            "pinned": state(&self.pinned),
            "normal": state(&self.normal),
            "pixels of P, U1, U2": pixels,
            "pixel beside the papers": pixel(self.at((0.0, 0.0), self.beside)),
        });
        self.record(name, json!({ "observed": seen }));
    }

    /// Whether the point beside the papers shows the other app, or something else.
    #[cfg(windows)]
    fn is_beside(&self, other_app: bool) -> bool {
        pixel(self.at((0.0, 0.0), self.beside))
            .is_some_and(|c| is_near(c, BACKDROP_COLOUR) == other_app)
    }

    /// Waits, not for long, until `is_beside`.
    #[cfg(windows)]
    fn wait_beside(&self, other_app: bool) -> bool {
        let asked = Instant::now();
        loop {
            if self.is_beside(other_app) {
                return true;
            }
            if asked.elapsed() > Duration::from_secs(3) {
                return false;
            }
            settle(50);
        }
    }

    /// The paper looks as it did with the group raised.
    #[cfg(windows)]
    fn as_before(&mut self, name: &str, paper: (f64, f64), before: Option<(u8, u8, u8)>) {
        let now = pixel(self.at(paper, SPOT));
        let actual = json!({ "before": before, "now": now });
        match same_paper(before, now) {
            Some(same) => self.check(name, same, actual),
            None => self.record(
                name,
                json!({ "notTried": "no paper to compare with", "actual": actual }),
            ),
        }
    }

    /// The same for U1, which the other app may also be over.
    #[cfg(windows)]
    fn as_before_or_covered(&mut self, name: &str, before: Option<(u8, u8, u8)>) {
        let now = pixel(self.at(FIRST, SPOT));
        if now.is_some_and(|c| is_near(c, BACKDROP_COLOUR)) {
            // Lost would look the same: the click on the group tells which it is.
            self.record(
                name,
                json!({ "observed": { "covered by the other app": now } }),
            );
        } else {
            self.as_before(name, FIRST, before);
        }
    }

    #[cfg(windows)]
    fn win_d(&mut self) {
        self.click_second("Win+D: the group first");
        let raised = [PINNED, FIRST, self.second].map(|paper| pixel(self.at(paper, SPOT)));
        press_in_turn(&mut WinD { test: self, raised });
    }

    fn run(&mut self) -> Result<(), String> {
        self.set_up()?;
        self.covered_by_another_app();
        self.group_raised();
        self.click_through_both();
        #[cfg(windows)]
        self.out_of_the_switchers();
        self.switching()?;
        self.switching_under_cover()?;
        // Last: it leaves the desktop as Windows will.
        #[cfg(windows)]
        self.win_d();
        Ok(())
    }
}

/// Opens three notes per monitor, checks the two layers of the primary one and
/// closes the notes, whatever happens.
pub fn run(
    app: &AppHandle,
    hits: &Receiver<String>,
    backdrop: &mut Child,
    points: &mut Vec<Value>,
) -> Result<(), String> {
    let request = app.state::<Scene>().request();
    let tried = try_run(app, request, hits, backdrop, points);
    let closed = scene::close(app, |other| other == request).map_err(|e| e.to_string());
    tried.and(closed)
}

fn try_run(
    app: &AppHandle,
    request: u64,
    hits: &Receiver<String>,
    backdrop: &mut Child,
    points: &mut Vec<Value>,
) -> Result<(), String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?.len() as u32;
    // The primary monitor gets notes 0, `monitors` and twice that.
    let notes = [0, monitors, 2 * monitors];
    let plans = click_test::open_notes(app, Approach::Layers, 3 * monitors, request)?;
    settle(2000);
    let pinned = holder(app, &plans, notes[0])?;
    let normal = scene::partner(&pinned).ok_or("note 0 did not start in a layer")?;
    let page = window(app, &pinned)?;
    let origin = page.inner_position().map_err(|e| e.to_string())?;
    let scale = page.scale_factor().map_err(|e| e.to_string())?;
    let size = page.inner_size().map_err(|e| e.to_string())?;
    let size = (
        f64::from(size.width) / scale,
        f64::from(size.height) / scale,
    );
    let beside = beside(size)?;
    let second = (size.0 / 2.0 + 80.0, FIRST.1);
    let pixels = can_read_pixels();
    Test {
        app,
        plans,
        hits,
        points,
        backdrop,
        pinned,
        normal,
        origin: (f64::from(origin.x), f64::from(origin.y)),
        scale,
        second,
        second_colour: None,
        beside,
        painted: None,
        notes,
        pixels,
    }
    .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_samples_settle_nothing_unless_one_was_bad() {
        let watched = |samples, bad, gap| Watched {
            samples,
            bad,
            longest_gap: Duration::from_millis(gap),
        };
        let stayed = |samples, bad, gap| watched(samples, bad, gap).stayed(true);
        assert_eq!(stayed(100, 0, 50), Ok(true));
        assert!(stayed(100, 0, 51).is_err());
        assert_eq!(stayed(100, 1, 51), Ok(false));
        assert_eq!(stayed(100, 1, 5), Ok(false));
        assert_eq!(stayed(0, 0, 0), Ok(false));
        // Not watched until the other page had drawn it: never a pass.
        assert_eq!(watched(100, 0, 5).stayed(false), Err(NOT_PAINTED));
        assert_eq!(watched(100, 1, 5).stayed(false), Ok(false));
    }

    #[test]
    fn only_a_paper_can_look_as_before() {
        let (paper, other) = (Some((250, 230, 160)), Some((10, 20, 30)));
        assert_eq!(same_paper(paper, paper), Some(true));
        assert_eq!(same_paper(paper, other), Some(false));
        assert_eq!(same_paper(paper, None), Some(false));
        assert_eq!(same_paper(other, other), None);
        assert_eq!(same_paper(None, paper), None);
    }

    /// Runs the presses with the `failing`th step failing, counted from 0.
    fn pressed(failing: usize) -> (Vec<Step>, Vec<Part>) {
        struct Fake {
            failing: usize,
            steps: Vec<Step>,
            parts: Vec<Part>,
        }
        impl Desktop for Fake {
            fn take(&mut self, step: Step) -> bool {
                self.steps.push(step);
                self.steps.len() != self.failing.saturating_add(1)
            }
            fn judge(&mut self, part: Part) {
                self.parts.push(part);
            }
        }
        let mut fake = Fake {
            failing,
            steps: Vec::new(),
            parts: Vec::new(),
        };
        press_in_turn(&mut fake);
        (fake.steps, fake.parts)
    }

    #[test]
    fn each_part_is_judged_once_however_far_the_presses_get() {
        use Step::{Back, Beside, Front, Gone, Press};
        let all = [
            Beside, Press, Gone, Press, Back, Beside, Press, Gone, Front, Back,
        ];
        let parts = |twice, then| [Part::Pressed, Part::Twice(twice), Part::ThenAnother(then)];
        assert_eq!(pressed(usize::MAX).0, all);
        assert_eq!(pressed(usize::MAX).1, parts(Ok(()), Ok(())));
        // No second press after a first that did nothing.
        assert_eq!(pressed(2).0, [Beside, Press, Gone, Front]);
        assert_eq!(pressed(2).1, parts(Err(NOTHING), Err(NOTHING)));
        // No press at all without the other app to see go.
        assert_eq!(pressed(0).0, [Beside, Front]);
        assert_eq!(pressed(0).1, parts(Err(NOT_BESIDE), Err(NOT_BESIDE)));
        // The desktop stays: nothing more is pressed, the other app is called.
        assert_eq!(pressed(4).0, [Beside, Press, Gone, Press, Back, Front]);
        assert_eq!(
            pressed(4).1,
            parts(Err(DESKTOP_STAYED), Err(DESKTOP_STAYED))
        );
        assert_eq!(pressed(5).1, parts(Ok(()), Err(NOT_BESIDE)));
        assert_eq!(pressed(7).1, parts(Ok(()), Err(NOTHING)));
        assert_eq!(pressed(9).1, parts(Ok(()), Err(NOT_FRONT)));
        assert_eq!(pressed(9).0.last(), Some(&Front));
    }

    #[test]
    fn the_point_beside_the_papers_follows_the_page() {
        assert_eq!(beside((1280.0, 798.0)), Ok((40.0, 758.0)));
        assert_eq!(beside((980.0, 500.0)), Ok((40.0, 460.0)));
        assert!(beside((979.0, 800.0)).is_err());
        assert!(beside((1280.0, 499.0)).is_err());
    }
}
