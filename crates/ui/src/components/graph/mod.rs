//! The graph: `paint` draws it, `input` handles the mouse and the keyboard.

mod input;
mod paint;

use super::setup_strip::SetupStrip;
use crate::audio::Tone;
use crate::dom;
use crate::{overlay::Overlay, session::Session, theme::Theme};
use input::Input;
use leptos::{html, prelude::*};
use paint::{Layout, View};

pub use paint::copy_image;

#[component]
pub fn Graph() -> impl IntoView {
    let (session, theme) = (Session::get(), Theme::get());
    let area = NodeRef::<html::Div>::new();
    let canvas = NodeRef::<html::Canvas>::new();
    let view = RwSignal::new(View::default());
    let layout = StoredValue::new(Layout::default());
    // however much changes, the graph is drawn once per frame
    let waiting = StoredValue::new(false);
    let redraw = move || {
        if !waiting.get_value() {
            waiting.set_value(true);
            request_animation_frame(move || {
                waiting.set_value(false);
                if let Some(cv) = canvas.try_get_untracked().flatten() {
                    let drawn = session.state.with_untracked(|s| view.with_untracked(|v| paint::paint(&cv, s, v, theme.light.get_untracked())));
                    if let Some(l) = drawn {
                        layout.set_value(l);
                    }
                }
            });
        }
    };
    Effect::new(move |_| {
        if let Some(area) = area.get() {
            dom::on_resize(&area, redraw);
            dom::when_fonts_ready(redraw);
        }
    });
    Effect::new(move |_| {
        session.state.track();
        view.track();
        theme.painted.track();
        canvas.track();
        redraw();
    });

    let input = Input::new(session, Overlay::get(), Tone::get(), canvas, view, layout);
    view! {
        <div class="gcv" id="gcv" node_ref=area>
            <canvas
                id="cv" tabindex="0" node_ref=canvas aria-label="EQ graph: arrow keys move the selected band, Shift for fine steps"
                style:cursor=move || input.cursor.get() title=move || input.hint.get()
                on:pointerdown=move |e| input.press(e) on:pointermove=move |e| input.drag(e) on:pointerup=move |_| input.release() on:pointercancel=move |_| input.release()
                on:pointerleave=move |_| input.over.set(false) on:dblclick=move |e| input.add_band(e)
                on:contextmenu=move |e| input.delete_band(e) on:wheel=move |e| input.wheel(e) on:keydown=move |e| input.key(e)
            ></canvas>
            <SetupStrip/>
            <div class="readout" id="readout" style:opacity=move || if input.over.get() { "1" } else { "0" }>{move || input.reading.get()}</div>
        </div>
    }
}
