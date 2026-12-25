//! What the side panel shows under each tab except Bands.

mod chain;
mod curves;
mod quick_fit;
mod target_adjust;
mod tests;
mod tone;

pub use chain::reload_impulse_response;
pub use curves::AnotherHeadphone;
pub use tests::Fix;

use crate::session::Session;
use leptos::{html, prelude::*};

#[component]
pub fn TabPane() -> impl IntoView {
    let tab = Memo::new(move |_| Session::get().state.with(|s| s.tab.clone()));
    let pane = NodeRef::<html::Div>::new();
    Effect::new(move |_| {
        tab.track();
        if let Some(p) = pane.get() {
            p.set_scroll_top(0);
        }
    });
    view! {
        <div id="tabpane" class="view tabpane" node_ref=pane style:display=move || if tab.get() == "bands" { "none" } else { "" }>
            {move || match tab.get().as_str() {
                "tone" => view! { <tone::Tone/> }.into_any(),
                "meas" => view! { <curves::Curves/> }.into_any(),
                "gen" => view! { <tests::Tests/> }.into_any(),
                "chain" => view! { <chain::Chain/> }.into_any(),
                _ => ().into_any(),
            }}
        </div>
    }
}

/// A tick box with its text.
#[component]
pub fn Check(#[prop(optional)] id: &'static str, #[prop(into)] on: Signal<bool>, set: impl Fn(bool) + 'static, text: &'static str) -> impl IntoView {
    view! {
        <label class="chk">
            <input type="checkbox" id=id prop:checked=move || on.get() on:change=move |e| set(event_target_checked(&e))/>
            " "
            {text}
        </label>
    }
}
