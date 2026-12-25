use super::icon::Icon;
use crate::dom;
use crate::session::Session;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

/// The four steps to a working EQ. `Go` presses the control that does the step.
const STEPS: [(&str, &str); 4] = [("Connect Equalizer APO", "apoChip"), ("Pick your headphone", "gSquig"), ("Pick a target", ""), ("Run Auto-EQ", "autoEqBtn")];

/// First-run strip over the graph; it goes away once the first three steps are done.
#[component]
pub fn SetupStrip() -> impl IntoView {
    let session = Session::get();
    let done = Memo::new(move |_| {
        let connected = session.apo.with(|a| a.folder.exists && a.folder.included);
        session.state.with(|s| [connected, !s.meas.is_empty(), s.target.is_some(), s.live.fitted.is_some()])
    });
    let hidden = Memo::new(move |_| session.state.with(|s| s.setup_hidden) || done.get()[..3].iter().all(|d| *d));
    let go = move |i: usize| {
        if i == 2 {
            return session.change(|s| s.tab = "meas".into());
        }
        if let Some(e) = dom::document().get_element_by_id(STEPS[i].1).and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
            e.click();
        }
    };
    let step = move |i: usize| {
        let is_done = move || done.get()[i];
        let next = Memo::new(move |_| done.get().iter().position(|d| !d) == Some(i));
        view! {
            <span class="st" class:done=is_done class:next=next>
                <b>{move || if is_done() { view! { <Icon name="check"/> }.into_any() } else { (i + 1).into_any() }}</b>
                <span class="t">{STEPS[i].0}</span>
                {move || next.get().then(|| view! {
                    " "
                    <button
                        data-i=i
                        on:click=move |e| {
                            e.stop_propagation(); // or this click would close a menu the step opens
                            go(i);
                        }
                    >"Go"</button>
                })}
            </span>
        }
    };
    view! {
        <div class="setup" id="setup" hidden=move || hidden.get()>
            {(0..STEPS.len()).map(step).collect_view()}
            <button class="x" title="Hide these steps" on:click=move |_| session.change(|s| s.setup_hidden = true)><Icon name="x"/></button>
        </div>
    }
}
