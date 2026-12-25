use crate::{model::js::to_fixed, session::Session};
use leptos::prelude::*;

/// Where the EQ is written, and the resulting preamp.
#[component]
pub fn StatusBar() -> impl IntoView {
    let session = Session::get();
    let place = move || {
        session.apo.with(|a| match (&a.folder, &a.error) {
            (f, Some(e)) if f.exists => (format!("Could not write the EQ: {e}"), None),
            (f, _) if f.exists => ("Writing to ".into(), Some(f.file.clone())),
            (f, _) => ("Config folder: ".into(), Some(if f.dir.is_empty() { "not found".into() } else { f.dir.clone() })),
        })
    };
    let db = |v: f64| to_fixed(v, 1) + " dB";
    let may_clip = move || session.levels.with(|l| session.state.with(|s| !s.auto_pre && s.eq.trim + s.vol + l.boost > 0.0));
    view! {
        <div class="statusbar">
            <span id="stLeft">
                {move || {
                    let (text, path) = place();
                    view! { {text}{path.map(|p| view! { <span class="mono">{p}</span> })} }
                }}
            </span>
            <span class="grow"></span>
            <span id="stRight">
                "Preamp "<span class="mono">{move || db(session.levels.get().total)}</span>
                " · peak boost "<span class="mono">{move || db(session.levels.get().boost)}</span>
                {move || may_clip().then_some(" · may clip: lower the preamp or turn on Auto")}
            </span>
        </div>
    }
}
