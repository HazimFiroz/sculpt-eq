//! The window, one module per part, in the order they appear on screen.

mod apo_chip;
mod band_editor;
mod band_list;
mod blind_test;
mod dial;
mod dock;
mod ear_match;
pub mod export;
mod graph;
mod header;
pub mod icon;
mod num_field;
mod preset_picker;
mod settings;
mod setup_strip;
mod side_panel;
pub mod squig_browser;
mod status_bar;
mod tab_rail;
mod tabs;
mod target_strip;
mod tools_row;

use crate::overlay::{Overlay, OverlayRoot};
use crate::{audio::Tone, dom, files, session::Session, shortcuts, squig::Squig, theme::Theme, updates::Updates};
use leptos::prelude::*;

/// Everything on the page. Dialogs and the toast stay outside `#app`, over it.
#[component]
pub fn App() -> impl IntoView {
    let (overlay, session) = (Overlay::start(), Session::start());
    Theme::start(session);
    Updates::start(overlay);
    Squig::start(session, overlay);
    Tone::new(session, overlay);
    tabs::Fix::start();
    shortcuts::start(session, overlay);
    files::accept_drops(session, overlay);
    tabs::reload_impulse_response(session);
    let locked = Memo::new(move |_| session.state.with(|s| s.live.locked));
    Effect::new(move |_| dom::body().class_list().toggle_with_force("locked", locked.get()).ok());
    view! {
        <div id="app">
            <header::Header/>
            <div class="mid">
                <section class="graph" id="graph" class:arming=move || session.state.with(|s| s.live.placing.is_some())>
                    <tools_row::ToolsRow/>
                    <graph::Graph/>
                    <target_strip::TargetStrip/>
                </section>
                <side_panel::SidePanel/>
            </div>
            <dock::Dock/>
            <status_bar::StatusBar/>
        </div>
        <OverlayRoot/>
    }
}
