//! The blind test: can you hear your EQ? EQ off and on, matched in loudness, and a hidden X that is one of them.

use crate::model::hearing::chance_of_guessing;
use crate::model::js::to_fixed;
use crate::model::output::{BlindTest, Heard};
use crate::model::state::State;
use crate::overlay::{cancel, in_a_field, Dialog, Overlay};
use crate::session::Session;
use leptos::{ev, prelude::*};
use wasm_bindgen_futures::spawn_local;

const TRIALS: u32 = 10;
/// Below this chance of guessing it, a result counts as hearing the difference.
const CONVINCING: f64 = 0.05;

pub fn open(session: Session, overlay: Overlay) {
    if !session.apo.with_untracked(|a| a.folder.exists && a.folder.included) {
        return overlay.toast("Connect Equalizer APO first: the blind test switches the EQ you actually hear");
    }
    if !session.state.with_untracked(|s| s.eq.is_audible()) {
        return overlay.toast("Add some EQ first — there is nothing to compare yet");
    }
    hear(session, Some(new_test()));
    let dialog = Dialog {
        title: "Blind test: can you hear your EQ?".into(),
        body: (move || view! { <Trials session/> }).into(),
        buttons: vec![cancel("Close")],
        wide: true,
        ..Dialog::default()
    };
    spawn_local(async move {
        overlay.ask(dialog).await;
        hear(session, None);
    });
}
fn new_test() -> BlindTest {
    BlindTest { playing: Heard::A, x_is_eq: js_sys::Math::random() < 0.5 }
}
fn hear(session: Session, test: Option<BlindTest>) {
    session.state.update(|s| s.live.blind_test = test);
    spawn_local(session.write_now());
}

#[component]
fn Trials(session: Session) -> impl IntoView {
    let (answers, hits) = (RwSignal::new(0), RwSignal::new(0));
    let done = Memo::new(move |_| answers.get() == TRIALS);
    let test = Memo::new(move |_| session.state.with(|s| s.live.blind_test));
    // the test starts with A, so this is about EQ off. Following what plays would give away what X is
    let clamped = session.state.with_untracked(State::file_text).clamped;

    let listen = move |to: Heard| {
        if let Some(t) = test.get_untracked().filter(|_| !done.get_untracked()) {
            hear(session, Some(BlindTest { playing: to, ..t }));
        }
    };
    let answer = move |is_eq: bool| {
        let Some(t) = test.get_untracked().filter(|_| !done.get_untracked()) else { return };
        if t.x_is_eq == is_eq {
            hits.update(|h| *h += 1);
        }
        answers.update(|n| *n += 1);
        if !done.get_untracked() {
            hear(session, Some(new_test()));
        }
    };
    let again = move |_| {
        answers.set(0);
        hits.set(0);
        hear(session, Some(new_test()));
    };
    let keys = window_event_listener(ev::keydown, move |e| {
        if in_a_field(&e) || e.ctrl_key() {
            return;
        }
        match e.key().to_lowercase().as_str() {
            "a" => listen(Heard::A),
            "b" => listen(Heard::B),
            "x" => listen(Heard::X),
            _ => {}
        }
    });
    on_cleanup(move || keys.remove());

    let switch = move |to: Heard, key: &'static str, name: &'static str| {
        view! { <button data-m=key class:on=move || test.get().is_some_and(|t| t.playing == to) on:click=move |_| listen(to)>{name}</button> }
    };
    let result = move || {
        let p = chance_of_guessing(hits.get(), TRIALS);
        let text = if p <= CONVINCING {
            format!("The chance of guessing that well is {}%, so you can really hear the difference.", to_fixed(p * 100.0, 1))
        } else {
            format!("The chance of guessing that well is {}%, so you could be guessing. The EQ may be too subtle to hear on your music, or try more trials.", to_fixed(p * 100.0, 0))
        };
        view! { <b>{format!("{} / {TRIALS} correct.", hits.get())}</b> {format!(" {text} ")} <button id="abAgain" on:click=again>"Run again"</button> }
    };
    view! {
        <p>
            "Play some music, then switch between " <b>"A"</b> " (EQ off) and " <b>"B"</b>
            " (EQ on). Both are matched to the same loudness, so only the tone differs. " <b>"X"</b>
            " is secretly one of them. Decide which, and answer. Keys: " <b>"A"</b> ", " <b>"B"</b> ", " <b>"X"</b> "."
        </p>
        <div class="abxbar">{switch(Heard::A, "A", "A · EQ off")}{switch(Heard::B, "B", "B · EQ on")}{switch(Heard::X, "X", "X · ?")}</div>
        <p class="abxq" id="abQ">
            {move || if done.get() {
                "Finished.".into()
            } else {
                format!("Trial {} of {TRIALS} — which one is X?  ({} correct so far)", answers.get() + 1, hits.get())
            }}
        </p>
        <div class="abxbar">
            <button id="abXA" class="pri" disabled=move || done.get() on:click=move |_| answer(false)>"X is A"</button>
            <button id="abXB" class="pri" disabled=move || done.get() on:click=move |_| answer(true)>"X is B"</button>
        </div>
        <p id="abRes" class="note">
            {move || if done.get() {
                result().into_any()
            } else if clamped {
                "Note: EQ-off could not be raised all the way to match the loudness without risking clipping, so the match is slightly short.".into_any()
            } else {
                ().into_any()
            }}
        </p>
        <p class="note">"Each switch takes a moment while Equalizer APO reloads. Close this window to go back to normal."</p>
    }
}
