use super::{band_editor::BandEditor, band_list::BandList, icon::Icon, tab_rail::TabRail, tabs::TabPane};
use crate::{dom, session::Session};
use leptos::{html, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::Element;

const USUAL_WIDTH: f64 = 404.0;
/// The narrowest and widest the panel can be made.
const WIDTHS: (f64, f64) = (320.0, 620.0);
/// What an arrow key adds or takes.
const STEP: f64 = 16.0;

/// The resize grip, the panel with its tabs, and the button that brings a hidden panel back.
#[component]
pub fn SidePanel() -> impl IntoView {
    let session = Session::get();
    let hidden = Memo::new(move |_| session.state.with(|s| s.panel_hidden));
    let width = Memo::new(move |_| session.state.with(|s| if s.panel_width == 0.0 { USUAL_WIDTH } else { s.panel_width }.clamp(WIDTHS.0, WIDTHS.1)));
    let bands = Memo::new(move |_| session.state.with(|s| s.tab == "bands"));
    Effect::new(move |_| {
        if let Ok(root) = dom::root().dyn_into::<web_sys::HtmlElement>() {
            let _ = root.style().set_property("--panelW", &format!("{}px", width.get()));
        }
        if let Some(app) = dom::document().get_element_by_id("app") {
            let _ = app.class_list().toggle_with_force("panel-hidden", hidden.get());
        }
    });
    let resize = move |w: f64| session.change(|s| s.panel_width = w.clamp(WIDTHS.0, WIDTHS.1));

    // the pointer and the width at the start of a drag
    let from = RwSignal::new(None::<(f64, f64)>);
    let grip = NodeRef::<html::Div>::new();
    let on_button = |e: &web_sys::Event| e.target().and_then(|t| t.dyn_into::<Element>().ok()).is_some_and(|t| t.closest("button").ok().flatten().is_some());
    let grab = move |e: web_sys::PointerEvent| {
        if on_button(&e) {
            return;
        }
        from.set(Some((e.client_x() as f64, width.get_untracked())));
        if let Some(g) = grip.get_untracked() {
            let _ = g.set_pointer_capture(e.pointer_id());
        }
    };
    let drag = move |e: web_sys::PointerEvent| {
        if let Some((x, w)) = from.get_untracked() {
            resize(w - (e.client_x() as f64 - x));
        }
    };
    let keys = move |e: web_sys::KeyboardEvent| {
        let by = match e.key().as_str() {
            "ArrowLeft" => STEP,
            "ArrowRight" => -STEP,
            _ => return,
        };
        e.prevent_default();
        resize(width.get_untracked() + by);
    };
    view! {
        <div
            class="grip" class:drag=move || from.get().is_some() id="panelGrip" title="Drag to resize the panel · double-click to reset" role="separator"
            aria-orientation="vertical" tabindex="0" node_ref=grip
            on:pointerdown=grab on:pointermove=drag on:pointerup=move |_| from.set(None) on:keydown=keys
            on:dblclick=move |e| if !on_button(&e) { resize(USUAL_WIDTH) }
        >
            <i></i><i></i><i></i>
            <button class="peek" id="panelHide" title="Hide the panel" aria-label="Hide the panel" on:click=move |_| session.change(|s| s.panel_hidden = true)>
                <Icon name="chev-r"/>
            </button>
        </div>
        <aside class="bands" id="sidePanel">
            <TabRail/>
            <div id="bandsView" class="view" style:display=move || if bands.get() { "" } else { "none" }>
                <BandEditor/>
                <BandList/>
            </div>
            <TabPane/>
        </aside>
        <button
            class="show peek" id="panelShow" title="Show the panel" aria-label="Show the panel" hidden=move || !hidden.get()
            on:click=move |_| session.change(|s| s.panel_hidden = false)
        ><Icon name="chev-l"/></button>
    }
}
