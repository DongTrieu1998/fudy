//! X11 and Wayland do the hit testing themselves: the window is given an input
//! region once, and no pointer has to be watched.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use gtk::cairo::{RectangleInt, Region};
use gtk::glib;
use gtk::prelude::{GtkWindowExt, WidgetExt, WidgetExtManual};
use tauri::WebviewWindow;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, ImageFormat, Window};
use x11rb::rust_connection::RustConnection;

use crate::shape::{self, Polygon};

thread_local! {
    /// The latest region of each window that is not on screen yet, by label.
    static UNMAPPED: RefCell<HashMap<String, Region>> = RefCell::default();
}

/// For a window not yet shown, so without an input region anywhere.
pub fn show_let_through(window: &WebviewWindow, focus: bool) -> Result<(), String> {
    let label = window.label().to_string();
    UNMAPPED.with_borrow_mut(|all| all.insert(label.clone(), Region::create()));
    apply(window, Vec::new())?;
    let gtk_window = window.gtk_window().map_err(|e| e.to_string())?;
    gtk_window.connect_map_event(move |window, _| {
        // Only the first time.
        if let Some(region) = UNMAPPED.with_borrow_mut(|all| all.remove(&label)) {
            // Again: a window manager that frames the window (openbox) only
            // copies a region it sees change after it took the window over. The
            // latest one, as the page may have sent its outlines before this.
            window.input_shape_combine_region(Some(&region));
            // And GTK does not give the keyboard to a window shown after it
            // was built.
            if focus {
                window.present();
            }
        }
        glib::Propagation::Proceed
    });
    window.show().map_err(|e| e.to_string())
}

/// Puts a window above the others of its kind, without giving it the keyboard.
pub fn raise(window: &WebviewWindow) -> Result<(), String> {
    let gtk_window = window.gtk_window().map_err(|e| e.to_string())?;
    gtk_window
        .window()
        .ok_or("the window is not on screen yet")?
        .raise();
    Ok(())
}

/// For the click test, on X11: one connection and the root window of its screen.
fn screen() -> Option<&'static (RustConnection, usize)> {
    static SCREEN: OnceLock<Option<(RustConnection, usize)>> = OnceLock::new();
    SCREEN.get_or_init(|| x11rb::connect(None).ok()).as_ref()
}

fn root() -> Option<(&'static RustConnection, Window)> {
    let (connection, screen) = screen()?;
    Some((connection, connection.setup().roots.get(*screen)?.root))
}

fn atom(connection: &RustConnection, name: &str) -> Option<u32> {
    let cookie = connection.intern_atom(false, name.as_bytes()).ok()?;
    Some(cookie.reply().ok()?.atom)
}

/// Without a compositor the see-through parts of a window show black.
pub fn has_compositor() -> bool {
    let owner = || {
        let (connection, number) = screen()?;
        let selection = atom(connection, &format!("_NET_WM_CM_S{number}"))?;
        let cookie = connection.get_selection_owner(selection).ok()?;
        Some(cookie.reply().ok()?.owner)
    };
    owner().is_some_and(|owner| owner != x11rb::NONE)
}

/// What the screen shows at a pixel, as red, green, blue. Assumes the 24 bit
/// colour of every desktop and of Xvfb as the tests run it.
pub fn screen_pixel((x, y): (i32, i32)) -> Option<(u8, u8, u8)> {
    let (connection, root) = root()?;
    let (x, y) = (i16::try_from(x).ok()?, i16::try_from(y).ok()?);
    let image = connection
        .get_image(ImageFormat::Z_PIXMAP, root, x, y, 1, 1, !0)
        .ok()?
        .reply()
        .ok()?;
    match image.data[..] {
        [blue, green, red, ..] => Some((red, green, blue)),
        _ => None,
    }
}

/// The titles of the windows the window manager stacks, the lowest first.
pub fn stacked_titles() -> Option<Vec<String>> {
    let (connection, root) = root()?;
    let read = |window, property, kind| {
        let cookie = connection
            .get_property(false, window, property, kind, 0, 4096)
            .ok()?;
        cookie.reply().ok()
    };
    let list = atom(connection, "_NET_CLIENT_LIST_STACKING")?;
    let name = atom(connection, "_NET_WM_NAME")?;
    let utf8 = atom(connection, "UTF8_STRING")?;
    let stack = read(root, list, AtomEnum::WINDOW.into())?;
    let title = |window| {
        read(window, name, utf8)
            .map(|p| String::from_utf8_lossy(&p.value).into_owned())
            .unwrap_or_default()
    };
    Some(stack.value32()?.map(title).collect())
}

pub fn apply(window: &WebviewWindow, papers: Vec<Polygon>) -> Result<(), String> {
    let gtk_window = window.gtk_window().map_err(|e| e.to_string())?;
    // The region is in GTK units, which `GDK_SCALE` makes several pixels wide.
    let unit = f64::from(gtk_window.scale_factor());
    // All at once: adding them one by one gets slow with many notes.
    let rects: Vec<RectangleInt> = shape::rects(&papers, unit)
        .into_iter()
        .map(|(x, y, width, height)| RectangleInt::new(x, y, width, height))
        .collect();
    let region = Region::create_rectangles(&rects);
    gtk_window.input_shape_combine_region(Some(&region));
    UNMAPPED.with_borrow_mut(|all| {
        if let Some(latest) = all.get_mut(window.label()) {
            *latest = region;
        }
    });
    Ok(())
}
