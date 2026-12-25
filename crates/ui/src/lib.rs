//! The Sculpt EQ interface in Rust, built with Leptos and shown in the Tauri window.
//!
//! It replaced a JavaScript interface with the same behaviour, listed in `docs/ui-parity-checklist.md`. The styles and
//! fonts are in `ui/`.
//!
//! `model` is what the app knows, without any page code; `session` keeps it running (saving, writing to Equalizer APO);
//! `components` is the page, `squig` downloads from squig.link sites and `audio` makes the sounds of the Tests tab.

mod audio;
mod components;
mod dom;
mod files;
pub mod model;
mod overlay;
pub mod session;
mod shortcuts;
mod squig;
mod store;
mod tauri;
mod theme;
mod updates;

use components::App;

/// Mount the interface. `index.html` holds only the icon set.
pub fn start() {
    if !tauri::available() {
        dom::root().class_list().add_1("nowin").ok(); // hides the window buttons
    }
    leptos::mount::mount_to_body(App);
}
