//! X11 and Wayland do the hit testing themselves: the window is given an input
//! region once, and no pointer has to be watched.

use std::cell::RefCell;
use std::collections::HashMap;

use gtk::cairo::{RectangleInt, Region};
use gtk::glib;
use gtk::prelude::{GtkWindowExt, WidgetExt, WidgetExtManual};
use tauri::WebviewWindow;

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
