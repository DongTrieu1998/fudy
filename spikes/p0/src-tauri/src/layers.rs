//! Moves a note between the pinned and the normal layer of a monitor. The target
//! draws it and says so before the source takes it away, so the note is on the
//! screen all along, and stays where it was if the other page never answers.

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{Manager, State, WebviewWindow};

use crate::click_through;
use crate::measure::Probe;
use crate::scene::{self, Scene};

/// What a layer page is told.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LayerMessage {
    Add { note: u32, x: f64, y: f64 },
    Remove { note: u32 },
}

/// How a page knew that it had painted: two animation frames, or only the
/// timer, when the webview held them back.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaintedBy {
    Frames,
    Timer,
}

fn partner_of(window: &WebviewWindow) -> Result<String, String> {
    scene::partner(window.label()).ok_or_else(|| format!("window {} is no layer", window.label()))
}

/// The calling layer page listens from now on. Asked before its notes, so that
/// none moved in between is missed.
#[tauri::command]
pub fn watch_layer(
    window: WebviewWindow,
    on_message: Channel<LayerMessage>,
    scene: State<'_, Scene>,
) -> Result<(), String> {
    partner_of(&window)?;
    scene.watch_layer(window.label(), on_message);
    Ok(())
}

/// Sends a note of the calling layer, its paper at `x`, `y`, to the other one.
// Not async: windows may only be touched on the main thread.
#[tauri::command]
pub fn switch_layer(
    window: WebviewWindow,
    scene: State<'_, Scene>,
    note: u32,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let source = window.label();
    let target = partner_of(&window)?;
    let ear = scene
        .layer(&target)
        .ok_or_else(|| format!("window {target} is not listening"))?;
    scene.transfer(source, &target, (note, x, y))?;
    // Before it is asked to draw: a covered page may not paint. And a note that
    // is unpinned stays in sight, like any window no longer always on top.
    if scene::is_normal_layer(&target)
        && let Some(normal) = window.app_handle().get_webview_window(&target)
        && let Err(error) = click_through::raise(&normal)
    {
        crate::log(&format!("window {target}: cannot raise it: {error}"));
    }
    if let Err(error) = ear.send(LayerMessage::Add { note, x, y }) {
        // Still drawn by the caller, so it stays the caller's.
        scene.transfer(&target, source, (note, x, y))?;
        return Err(error.to_string());
    }
    Ok(())
}

/// A note of the calling layer was pressed: its whole group comes up. After Win+D
/// twice Windows was seen not to do so by itself, because the layer still
/// counted as the window in front while another app lay over it.
// Not async: windows may only be touched on the main thread.
#[tauri::command]
pub fn raise_layer(window: WebviewWindow) -> Result<(), String> {
    partner_of(&window)?;
    if scene::is_normal_layer(window.label()) {
        click_through::raise(&window)?;
    }
    Ok(())
}

/// The calling layer has painted a note it was sent: the other one may drop it.
#[tauri::command]
pub fn note_drawn(
    window: WebviewWindow,
    scene: State<'_, Scene>,
    note: u32,
    painted: PaintedBy,
) -> Result<(), String> {
    let source = partner_of(&window)?;
    if !scene.holds(window.label(), note) {
        return Err(format!(
            "window {} does not hold note {note}",
            window.label()
        ));
    }
    scene.set_painted(note, painted);
    scene
        .layer(&source)
        .ok_or_else(|| format!("window {source} is not listening"))?
        .send(LayerMessage::Remove { note })
        .map_err(|e| e.to_string())
}

/// The calling layer page is no longer on screen at all, which only matters
/// while it is being measured.
#[tauri::command]
pub fn layer_hidden(window: WebviewWindow, probe: State<'_, Probe>) -> Result<(), String> {
    partner_of(&window)?;
    probe.hidden();
    Ok(())
}
