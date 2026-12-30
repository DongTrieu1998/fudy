//! The other app of the latency test: it holds the keyboard and types, as a
//! user would, from a process of its own. It takes commands on stdin and reports
//! on stdout.

use std::io::{BufRead, Write};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const LABEL: &str = "decoy";
/// Pause between two letters. The gap really achieved is reported, as it is the
/// resolution of the measurement.
const LETTER_EVERY: Duration = Duration::from_millis(5);
/// Longer than the parent waits, so that it is the parent that gives up.
const TYPE_FOR: Duration = Duration::from_secs(3);
/// The letter that proves who holds the keyboard; trials type another one.
const PROBE: char = 'p';
const LETTER: char = 'a';
/// Typed by the check that no key gets lost.
pub const WORD: &str = "xyz";

/// The commands read from stdin, waiting for the page to load.
struct Commands(Mutex<Option<Receiver<String>>>);

fn say(line: &str) {
    // A failed write means the parent is gone; the end of stdin then stops us.
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

#[tauri::command]
fn decoy_ready(app: AppHandle, window: WebviewWindow, commands: State<'_, Commands>) {
    let receiver = commands.0.lock().ok().and_then(|mut c| c.take());
    let Some(receiver) = receiver.filter(|_| window.label() == LABEL) else {
        return;
    };
    // Not on the main thread: typing waits between keys.
    std::thread::spawn(move || {
        say("ready");
        if let Err(error) = serve(&window, &receiver) {
            say(&format!("error {error}"));
        }
        app.exit(0);
    });
}

#[tauri::command]
fn decoy_input(data: String) {
    // Either case: Caps Lock may be on.
    let probe = data.chars().next();
    say(if probe.is_some_and(|c| c.eq_ignore_ascii_case(&PROBE)) {
        "probe"
    } else {
        "letter"
    });
}

fn serve(window: &WebviewWindow, commands: &Receiver<String>) -> Result<(), String> {
    let settings = Settings {
        linux_delay: 0,
        ..Settings::default()
    };
    let mut keys = Enigo::new(&settings).map_err(|e| e.to_string())?;
    let mut key = |key, direction| keys.key(key, direction).map_err(|e| e.to_string());
    // Ends when the parent closes the pipe.
    while let Ok(command) = commands.recv() {
        match command.as_str() {
            "focus" => window.set_focus().map_err(|e| e.to_string())?,
            "probe" => key(Key::Unicode(PROBE), Direction::Click)?,
            "esc" => key(Key::Escape, Direction::Click)?,
            "open" => shortcut(&mut key)?,
            "word" => {
                for letter in WORD.chars() {
                    key(Key::Unicode(letter), Direction::Click)?;
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            "chord" => {
                shortcut(&mut key)?;
                say("sent");
                // Type without waiting to hear about the focus: the first letter
                // that reaches the box tells when the user could type, and the
                // ones before it stay here.
                let deadline = Instant::now() + TYPE_FOR;
                let mut last: Option<Instant> = None;
                let (mut gaps, mut total, mut longest) = (0, Duration::ZERO, Duration::ZERO);
                while Instant::now() < deadline {
                    let now = Instant::now();
                    if let Some(last) = last.replace(now) {
                        let gap = now.duration_since(last);
                        (gaps, total, longest) = (gaps + 1, total + gap, longest.max(gap));
                    }
                    key(Key::Unicode(LETTER), Direction::Click)?;
                    // Not `recv_timeout`: on Windows it waits in steps of about
                    // 15.6 ms, while `sleep` uses a high resolution timer.
                    std::thread::sleep(LETTER_EVERY);
                    if !matches!(commands.try_recv(), Err(TryRecvError::Empty)) {
                        break;
                    }
                }
                say(&format!(
                    "stopped {gaps} {} {}",
                    total.as_micros(),
                    longest.as_micros()
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Presses and releases the shortcut.
fn shortcut(key: &mut impl FnMut(Key, Direction) -> Result<(), String>) -> Result<(), String> {
    key(Key::Control, Direction::Press)?;
    key(Key::Alt, Direction::Press)?;
    key(Key::Unicode('n'), Direction::Click)?;
    // Before any letter: with a modifier down it would be a shortcut.
    key(Key::Alt, Direction::Release)?;
    key(Key::Control, Direction::Release)
}

pub fn run() -> i32 {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let app = tauri::Builder::default()
        .manage(Commands(Mutex::new(Some(receive))))
        .invoke_handler(tauri::generate_handler![decoy_ready, decoy_input])
        .setup(|app| {
            let url = WebviewUrl::App("capture-decoy.html".into());
            WebviewWindowBuilder::new(app.handle(), LABEL, url)
                .title("Fudy P0: app khác")
                .inner_size(900.0, 600.0)
                .center()
                // Its own webview profile, so that the two share no process.
                .data_directory(app.path().temp_dir()?.join("fudy-p0-decoy"))
                .build()?;
            Ok(())
        })
        .build(crate::context());
    match app {
        Ok(app) => app.run_return(|_, _| {}),
        Err(error) => {
            crate::log(&format!("decoy: cannot start: {error}"));
            1
        }
    }
}
