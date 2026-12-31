//! The answers to the hand checks: checked, kept in `checklist.json` and written
//! out as `checklist.md`. What was typed to try the keyboard never gets here.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sysinfo::System;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::checklist_items::{GROUPS, Group, SAMPLE};
use crate::report;
use crate::results::{self, write_atomic};

const JSON_FILE: &str = "checklist.json";
const MARKDOWN_FILE: &str = "checklist.md";
/// In characters.
const NOTE_LIMIT: usize = 300;
/// Changes made this close together are written once.
const GATHER: Duration = Duration::from_millis(500);
/// Before another try at a write that failed.
const RETRY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Pass,
    Fail,
    #[default]
    Untried,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Answer {
    pub choice: Choice,
    #[serde(default)]
    pub note: String,
}

/// Whether the last full try in each typing box matched the sample; `None` if
/// there was none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Typing {
    pub textarea: Option<bool>,
    pub editable: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Answers {
    /// By the code of the item.
    pub items: BTreeMap<String, Answer>,
    #[serde(default)]
    pub typing: Typing,
}

fn codes() -> impl Iterator<Item = &'static str> {
    GROUPS.iter().flat_map(|g| g.items).map(|item| item.code)
}

fn is_known(code: &str) -> bool {
    codes().any(|known| known == code)
}

/// What the page sends is not trusted.
pub fn check(answers: &Answers) -> Result<(), String> {
    for (code, answer) in &answers.items {
        if !is_known(code) {
            return Err("Mã mục không có trong checklist.".to_string());
        }
        if answer.note.chars().count() > NOTE_LIMIT {
            return Err(format!("Ghi chú của {code} dài quá {NOTE_LIMIT} ký tự."));
        }
    }
    Ok(())
}

/// Reads a saved file, keeping what still makes sense: unknown codes are left
/// out. `None` means the file is broken.
pub fn parse(bytes: &[u8]) -> Option<Answers> {
    let saved: Value = serde_json::from_slice(bytes).ok()?;
    let mut answers = Answers {
        items: BTreeMap::new(),
        typing: Typing::deserialize(&saved["typing"]).unwrap_or_default(),
    };
    for entry in saved["items"].as_array()? {
        let Some(code) = entry["code"].as_str().filter(|code| is_known(code)) else {
            continue;
        };
        let note = entry["note"].as_str().unwrap_or_default();
        let answer = Answer {
            choice: Choice::deserialize(&entry["choice"]).unwrap_or_default(),
            note: note.chars().take(NOTE_LIMIT).collect(),
        };
        answers.items.insert(code.to_string(), answer);
    }
    Some(answers)
}

/// The saved answers, and a notice for the user if something was wrong. An error
/// means the old file is still in place and must not be written over.
pub fn load(dir: &Path) -> Result<(Answers, Option<String>), String> {
    let path = dir.join(JSON_FILE);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Answers::default(), None));
        }
        Err(e) => {
            let why = results::describe(e.kind());
            return Err(format!("Không đọc được checklist đã lưu ({why})."));
        }
    };
    if let Some(answers) = parse(&bytes) {
        return Ok((answers, None));
    }
    let seconds = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let aside = format!("checklist-hong-{seconds}.json");
    std::fs::rename(&path, dir.join(&aside)).map_err(|e| {
        format!(
            "checklist.json bị hỏng và không đổi tên được ({}).",
            results::describe(e.kind())
        )
    })?;
    let notice =
        format!("File checklist cũ bị hỏng, đã giữ lại với tên {aside}. Bắt đầu danh sách mới.");
    Ok((Answers::default(), Some(notice)))
}

/// What to tell the user while the saved answers cannot be read.
fn unsaved(reason: &str) -> String {
    format!("{reason} Câu trả lời sẽ không được lưu. Hãy đóng app đang giữ file rồi mở lại Fudy.")
}

/// The saved answers, read at last after the page was told they could not be.
#[derive(Serialize)]
pub struct Recovered {
    answers: Answers,
    notice: Option<String>,
}

/// `None` when nothing is in the way. Otherwise reads again: the page never saw
/// the old answers, so it gets them to add its own to, and sends the whole again.
/// Nothing is written until then.
fn recover(blocked: &mut Option<String>, dir: &Path) -> Result<Option<Recovered>, String> {
    if blocked.is_none() {
        return Ok(None);
    }
    let (answers, notice) = load(dir).map_err(|reason| unsaved(&reason))?;
    *blocked = None;
    Ok(Some(Recovered { answers, notice }))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub scale: f64,
    pub width: u32,
    pub height: u32,
}

/// The answers with the circumstances of saving them. Nothing in it names the
/// machine or its user.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved<'a> {
    schema_version: u32,
    saved_at_utc: String,
    os: &'a str,
    screens: &'a [Screen],
    items: Vec<SavedItem<'a>>,
    typing: Typing,
}

#[derive(Serialize)]
struct SavedItem<'a> {
    code: &'static str,
    title: &'static str,
    choice: Choice,
    note: &'a str,
}

/// A note must stay inside its cell of the table, and show as it was typed.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '|' | '`' | '*' | '_' | '[' | ']' | '~' => {
                out.push('\\');
                out.push(c);
            }
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            // Line breaks would end the row.
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn choice_name(choice: Choice) -> &'static str {
    match choice {
        Choice::Pass => "Đúng",
        Choice::Fail => "**Sai**",
        Choice::Untried => "Chưa thử",
    }
}

fn typing_name(matched: Option<bool>) -> &'static str {
    match matched {
        Some(true) => "khớp câu mẫu",
        Some(false) => "không khớp câu mẫu",
        None => "chưa gõ đủ câu",
    }
}

fn markdown(answers: &Answers, os: &str, screens: &[Screen], saved_at: &str) -> String {
    let screens: Vec<String> = screens
        .iter()
        .map(|s| format!("{}×{} ở {:.0}%", s.width, s.height, s.scale * 100.0))
        .collect();
    let mut out = format!(
        "# Checklist thử tay P0\n\n- Lưu lúc: {saved_at}\n- Hệ điều hành: {}\n- Màn hình: {}\n\
         - Ô gõ thử 1, lần gõ cuối: {}\n- Ô gõ thử 2, lần gõ cuối: {}\n",
        escape(os),
        screens.join(", "),
        typing_name(answers.typing.textarea),
        typing_name(answers.typing.editable),
    );
    let empty = Answer::default();
    for Group { title, items } in GROUPS {
        // Writing to a String cannot fail.
        let _ = write!(
            out,
            "\n## {title}\n\n| Mã | Mục | Kết quả | Ghi chú |\n| --- | --- | --- | --- |\n"
        );
        for item in *items {
            let answer = answers.items.get(item.code).unwrap_or(&empty);
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                item.code,
                item.title,
                choice_name(answer.choice),
                escape(&answer.note)
            );
        }
    }
    out
}

fn save(dir: &Path, answers: &Answers, screens: &[Screen]) -> Result<(), String> {
    let os = System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_string());
    let saved_at = report::utc_time(SystemTime::now());
    let empty = Answer::default();
    let saved = Saved {
        schema_version: 1,
        saved_at_utc: saved_at.clone(),
        os: &os,
        screens,
        items: GROUPS
            .iter()
            .flat_map(|g| g.items)
            .map(|item| {
                let answer = answers.items.get(item.code).unwrap_or(&empty);
                SavedItem {
                    code: item.code,
                    title: item.title,
                    choice: answer.choice,
                    note: &answer.note,
                }
            })
            .collect(),
        typing: answers.typing,
    };
    let json = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir)
        .and_then(|()| write_atomic(&dir.join(JSON_FILE), &json))
        .and_then(|()| {
            let text = markdown(answers, &os, screens, &saved_at);
            write_atomic(&dir.join(MARKDOWN_FILE), &text)
        })
        .map_err(|e| {
            let why = results::describe(e.kind());
            format!("Không lưu được checklist ({why}).")
        })
}

struct Pending {
    dir: std::path::PathBuf,
    answers: Answers,
    screens: Vec<Screen>,
}

#[derive(Default)]
struct Inner {
    pending: Mutex<Option<Pending>>,
    /// A thread is waiting to write what is pending.
    scheduled: AtomicBool,
    /// Held while writing, so that two writes cannot land out of order.
    writing: Mutex<()>,
    /// Set when a broken file is still in the way.
    blocked: Mutex<Option<String>>,
    /// Tells the page how each write went: `None` for well.
    page: Mutex<Option<Channel<Option<String>>>>,
}

/// The latest answers on their way to disk.
#[derive(Default)]
pub struct Store(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // A value left by a panic is still a whole value.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inner {
    /// Writes what is pending. Answers that cannot be written go back to
    /// waiting, unless newer ones have come; false then.
    fn flush(&self) -> bool {
        let writing = lock(&self.writing);
        let Some(pending) = lock(&self.pending).take() else {
            return true;
        };
        let result = save(&pending.dir, &pending.answers, &pending.screens);
        if let Err(message) = &result {
            crate::log(&format!("checklist: {message}"));
            lock(&self.pending).get_or_insert(pending);
        }
        // Before telling the page: the last flush waits for this lock on the
        // thread that runs the windows.
        drop(writing);
        let written = result.is_ok();
        if let Some(page) = lock(&self.page).as_ref() {
            // Fails once the window is gone, when nobody is left to tell.
            let _ = page.send(result.err());
        }
        written
    }

    /// Writes soon, and keeps trying until it is done.
    fn schedule(self: &Arc<Self>) {
        if self.scheduled.swap(true, Ordering::SeqCst) {
            return;
        }
        let inner = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(GATHER);
            loop {
                // Before writing: a change that comes now gets its own thread.
                inner.scheduled.store(false, Ordering::SeqCst);
                if inner.flush() || inner.scheduled.swap(true, Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(RETRY);
            }
        });
    }
}

impl Store {
    /// Writes what is still waiting. Called before the app leaves.
    pub fn flush(&self) {
        self.0.flush();
    }

    fn put(&self, pending: Pending) {
        *lock(&self.0.pending) = Some(pending);
        self.0.schedule();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    groups: &'static [Group],
    sample: &'static str,
    note_limit: usize,
    answers: Answers,
    notice: Option<String>,
    /// Nothing can be saved, for the reason in `notice`.
    blocked: bool,
}

/// The items and the answers saved earlier. Writes nothing unless the saved file
/// is broken.
#[tauri::command]
pub fn load_checklist(
    window: WebviewWindow,
    store: State<'_, Store>,
    on_saved: Channel<Option<String>>,
) -> Result<Page, String> {
    results::only_control(&window)?;
    *lock(&store.0.page) = Some(on_saved);
    // A reload of the page must see what it last sent.
    store.flush();
    let loaded = results::folder(window.app_handle()).and_then(|dir| load(&dir));
    let (answers, notice) = match loaded {
        Ok(loaded) => {
            *lock(&store.0.blocked) = None;
            loaded
        }
        Err(message) => {
            let message = unsaved(&message);
            *lock(&store.0.blocked) = Some(message.clone());
            (Answers::default(), Some(message))
        }
    };
    Ok(Page {
        groups: GROUPS,
        sample: SAMPLE,
        note_limit: NOTE_LIMIT,
        answers,
        notice,
        blocked: lock(&store.0.blocked).is_some(),
    })
}

fn screens(app: &AppHandle) -> Vec<Screen> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| Screen {
            scale: m.scale_factor(),
            width: m.size().width,
            height: m.size().height,
        })
        .collect()
}

/// Takes all the answers at once; the write follows shortly. Returns the old
/// answers instead if they can only now be read, see `recover`.
// Not async: saves then arrive in the order they were sent.
#[tauri::command]
pub fn save_checklist(
    window: WebviewWindow,
    store: State<'_, Store>,
    answers: Answers,
) -> Result<Option<Recovered>, String> {
    results::only_control(&window)?;
    check(&answers)?;
    let app = window.app_handle();
    let dir = results::folder(app)?;
    if let Some(recovered) = recover(&mut lock(&store.0.blocked), &dir)? {
        return Ok(Some(recovered));
    }
    store.put(Pending {
        dir,
        answers,
        screens: screens(app),
    });
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answers(code: &str, choice: Choice, note: &str) -> Answers {
        let answer = Answer {
            choice,
            note: note.to_string(),
        };
        Answers {
            items: BTreeMap::from([(code.to_string(), answer)]),
            typing: Typing::default(),
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fudy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        dir
    }

    #[test]
    fn codes_are_unique_and_few_enough_to_do_by_hand() {
        let all: Vec<&str> = codes().collect();
        let unique: std::collections::BTreeSet<&str> = all.iter().copied().collect();
        assert_eq!(all.len(), unique.len());
        assert!(all.len() <= 35, "{}", all.len());
    }

    #[test]
    fn the_page_is_not_trusted() {
        let note = "ữ".repeat(NOTE_LIMIT);
        assert!(check(&answers("GO-01", Choice::Pass, &note)).is_ok());
        assert!(check(&answers("GO-01", Choice::Pass, &format!("{note}a"))).is_err());
        assert!(check(&answers("GO-99", Choice::Pass, "")).is_err());
        let bad = r#"{"items": {"GO-01": {"choice": "maybe"}}}"#;
        assert!(serde_json::from_str::<Answers>(bad).is_err());
    }

    #[test]
    fn loading_merges_what_is_known() {
        let json = r#"{"items": [
            {"code": "GO-01", "choice": "fail", "note": "mất chữ"},
            {"code": "CU-01", "choice": "pass"},
            {"code": "GO-02", "choice": "maybe"},
            {"note": "no code"}, 5
        ], "typing": {"textarea": true}}"#;
        let Some(loaded) = parse(json.as_bytes()) else {
            unreachable!("valid JSON was refused");
        };
        assert_eq!(loaded.items.keys().collect::<Vec<_>>(), ["GO-01", "GO-02"]);
        assert_eq!(loaded.items["GO-01"].choice, Choice::Fail);
        assert_eq!(loaded.items["GO-01"].note, "mất chữ");
        assert_eq!(loaded.items["GO-02"].choice, Choice::Untried);
        assert_eq!(loaded.typing.textarea, Some(true));
        assert_eq!(loaded.typing.editable, None);
    }

    #[test]
    fn a_broken_file_is_set_aside() {
        for broken in [&b"{\"items\": ["[..], b"[]", b"\xff\xfe", b""] {
            let dir = temp("broken-checklist");
            assert!(std::fs::write(dir.join(JSON_FILE), broken).is_ok());
            let Ok((loaded, Some(notice))) = load(&dir) else {
                unreachable!("no notice for {broken:?}");
            };
            assert_eq!(loaded, Answers::default());
            assert!(!dir.join(JSON_FILE).exists());
            let kept: Vec<_> = std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            assert_eq!(kept.len(), 1);
            assert!(notice.contains(&kept[0]), "{notice}");
            assert!(std::fs::remove_dir_all(&dir).is_ok());
        }
    }

    #[test]
    fn what_is_saved_loads_again() {
        let dir = temp("saved-checklist");
        assert_eq!(load(&dir), Ok((Answers::default(), None)));
        let mut given = answers("APP-04", Choice::Fail, "a | b\nc");
        given.typing.editable = Some(false);
        let screen = Screen {
            scale: 1.5,
            width: 2560,
            height: 1440,
        };
        assert_eq!(save(&dir, &given, &[screen]), Ok(()));
        let Ok((loaded, None)) = load(&dir) else {
            unreachable!("the saved file was refused");
        };
        assert_eq!(loaded.items["APP-04"], given.items["APP-04"]);
        assert_eq!(loaded.typing, given.typing);
        let text = std::fs::read_to_string(dir.join(MARKDOWN_FILE)).unwrap_or_default();
        assert!(text.contains("| **Sai** | a \\| b c |"), "{text}");
        assert!(text.contains("2560×1440 ở 150%"), "{text}");
        assert!(std::fs::remove_dir_all(&dir).is_ok());
    }

    #[test]
    fn answers_that_cannot_be_written_wait() {
        let dir = temp("blocked-checklist");
        // A folder in the way of the file makes the rename fail.
        assert!(std::fs::create_dir(dir.join(JSON_FILE)).is_ok());
        let store = Store::default();
        let pending = |note: &str| Pending {
            dir: dir.clone(),
            answers: answers("GO-01", Choice::Pass, note),
            screens: Vec::new(),
        };
        *lock(&store.0.pending) = Some(pending("kept"));
        assert!(!store.0.flush());
        assert!(lock(&store.0.pending).is_some());
        assert!(std::fs::remove_dir(dir.join(JSON_FILE)).is_ok());
        store.flush();
        assert!(lock(&store.0.pending).is_none());
        let saved = std::fs::read_to_string(dir.join(JSON_FILE)).unwrap_or_default();
        assert!(saved.contains("kept"), "{saved}");
        assert!(std::fs::remove_dir_all(&dir).is_ok());
    }

    #[test]
    fn notes_cannot_break_the_table() {
        assert_eq!(
            escape("a|b\r\n\\|<i> & `x`"),
            r"a\|b  \\\|&lt;i&gt; &amp; \`x\`"
        );
    }

    #[test]
    fn unreadable_answers_are_given_back_once_they_can_be_read() {
        let dir = temp("recover");
        let path = dir.join(JSON_FILE);
        assert!(std::fs::create_dir(&path).is_ok());
        let mut blocked = load(&dir).err();
        assert!(blocked.is_some());
        let again = recover(&mut blocked, &dir);
        assert!(again.is_err_and(|m| m.contains("sẽ không được lưu")));
        assert!(blocked.is_some());

        assert!(std::fs::remove_dir(&path).is_ok());
        let old = r#"{"items": [{"code": "GO-02", "choice": "fail", "note": "cũ"}]}"#;
        assert!(std::fs::write(&path, old).is_ok());
        let Ok(Some(recovered)) = recover(&mut blocked, &dir) else {
            unreachable!("the file can be read now");
        };
        assert_eq!(recovered.answers.items["GO-02"].note, "cũ");
        assert!(blocked.is_none());
        assert!(matches!(recover(&mut blocked, &dir), Ok(None)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
