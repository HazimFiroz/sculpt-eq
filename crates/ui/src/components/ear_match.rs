//! EQ by ear, for people who can't tell a change in pitch from a change in loudness, so that sweeps don't work for them.
//! Only loudness is ever compared: noise at 1 kHz and a test band take turns, and the listener moves the test band's level
//! until both are equally loud. Comparing those levels with the ISO 226 equal-loudness contours shows where the headphone
//! is too quiet or too loud, and Auto-EQ turns that into filters.

use super::icon::Icon;
use crate::audio::{Pair, Tone};
use crate::model::bands::hz_label;
use crate::model::hearing::{ear_bands, ear_correction, EAR_BANDS, PHON};
use crate::model::js::to_fixed;
use crate::overlay::{cancel, primary, Dialog, Overlay};
use crate::session::Session;
use leptos::{ev, prelude::*};
use std::sync::Arc;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlInputElement;

const STEPS: usize = EAR_BANDS.len();
const REFERENCE: f64 = 1000.0;
/// The slider's ends, in dB.
const RANGE: f64 = 24.0;

/// The step the listener is on (`STEPS`: finished) and the level found for each band.
#[derive(Clone, Copy, Default)]
struct Progress {
    step: usize,
    matched: [Option<f64>; STEPS],
}
impl Progress {
    fn count(&self) -> usize {
        self.matched.iter().flatten().count()
    }
    fn finished(&self) -> bool {
        self.step == STEPS
    }
}

pub fn open(session: Session, overlay: Overlay, tone: Tone) {
    if session.state.with_untracked(|s| s.live.locked) {
        return overlay.toast("Editing is locked");
    }
    if tone.playing.get_untracked() {
        tone.stop();
    }
    let Ok(audio) = Pair::new(tone.settings.get_untracked().level, REFERENCE, EAR_BANDS[0]) else {
        return overlay.toast("The sound could not be played");
    };
    // both outlive the view: closing the dialog asks about the progress
    let audio = StoredValue::new_local(Some(audio));
    let progress = ArcRwSignal::new(Progress::default());
    listen_without_eq(session, true);
    let shown = progress.clone();
    let body = move || view! { <EarMatch session overlay audio progress=RwSignal::from(shown.clone())/> };
    // ten steps of matching aren't lost to one click
    let before_cancel = move || {
        let p = progress.get_untracked();
        (p.count() > 0 && !p.finished()).then(|| Dialog {
            title: "Stop EQ by ear?".into(),
            body: (move || view! { <p>{format!("You've matched {} of {STEPS} bands. Stopping throws those away.", p.count())}</p> }).into(),
            buttons: vec![cancel("Keep going"), primary("Stop", "stop")],
            ..Dialog::default()
        })
    };
    let dialog = Dialog {
        title: "EQ by ear".into(),
        body: body.into(),
        buttons: vec![cancel("Close")],
        wide: true,
        sticky: true,
        before_cancel: Some(Arc::new(before_cancel)),
        ..Dialog::default()
    };
    spawn_local(async move {
        overlay.ask(dialog).await;
        audio.dispose();
        listen_without_eq(session, false);
    });
}
fn listen_without_eq(session: Session, on: bool) {
    session.state.update(|s| s.live.eq_by_ear = on);
    spawn_local(session.write_now());
}

#[component]
fn EarMatch(session: Session, overlay: Overlay, audio: StoredValue<Option<Pair>, LocalStorage>, progress: RwSignal<Progress>) -> impl IntoView {
    let playing = RwSignal::new(false);
    let level = RwSignal::new(0.0);
    let (strength, keep) = (RwSignal::new(70.0), RwSignal::new(false));
    let step = Memo::new(move |_| progress.get().step);
    let finished = Memo::new(move |_| progress.get().finished());

    let on_audio = move |f: &dyn Fn(&mut Pair)| audio.update_value(|a| a.iter_mut().for_each(f));
    let play = move |on: bool| {
        on_audio(&|a| if on { a.play() } else { a.stop() });
        playing.set(on);
    };
    let set_level = move |db: f64| {
        let p = progress.get_untracked();
        if !p.finished() {
            let db = ((db * 2.0 + 0.5).floor() / 2.0).clamp(-RANGE, RANGE);
            level.set(db);
            on_audio(&|a| a.set(EAR_BANDS[p.step], db));
        }
    };
    let go = move |to: usize| {
        progress.update(|p| p.step = to);
        match EAR_BANDS.get(to) {
            Some(_) => set_level(progress.get_untracked().matched[to].unwrap_or(0.0)),
            None => play(false),
        }
    };
    // `None` skips the band
    let next = move |found: Option<f64>| {
        let at = step.get_untracked();
        if at < STEPS {
            progress.update(|p| p.matched[at] = found);
            go(at + 1);
        }
    };
    go(0); // silent until the listener has set their volume and presses Play

    let keys = window_event_listener(ev::keydown, move |e| {
        // not behind the question about stopping, nor in the tick box
        let typing = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).is_some_and(|i| i.type_() != "range");
        if overlay.nested() || typing {
            return;
        }
        let by = if e.shift_key() { 2.0 } else { 0.5 };
        match e.key().as_str() {
            "ArrowRight" | "ArrowUp" => set_level(level.get_untracked() + by),
            "ArrowLeft" | "ArrowDown" => set_level(level.get_untracked() - by),
            "Enter" if !finished.get_untracked() => next(Some(level.get_untracked())),
            " " if !finished.get_untracked() => play(!playing.get_untracked()),
            " " => {}
            _ => return,
        }
        e.prevent_default();
    });
    on_cleanup(move || keys.remove());

    let correction = Memo::new(move |_| Some(progress.get()).filter(|p| p.finished() && p.count() >= 2).map(|p| ear_correction(&p.matched)));
    let result = Memo::new(move |_| correction.get().map(|c| ear_bands(&c, strength.get() / 100.0)));
    let summary = move || match (finished.get(), correction.get(), result.get()) {
        (false, ..) => String::new(),
        (_, Some(c), Some(bands)) => {
            let one = |&(f, c): &(f64, f64)| format!("{} {}{}", hz_label(f), if c > 0.0 { "+" } else { "" }, to_fixed(c, 1));
            let all: Vec<_> = c.iter().filter(|(f, _)| *f != REFERENCE).map(one).collect();
            format!("Your headphone, compared with equal loudness: {} dB. The EQ below uses {} filters.", all.join(", "), bands.len())
        }
        _ => "Match at least two bands to get an EQ.".into(),
    };
    let apply = move |_| {
        let Some(new) = result.get_untracked().filter(|b| !b.is_empty()) else {
            return overlay.toast("Nothing to change: every band already sounded about right");
        };
        let n = new.len();
        overlay.answer("done");
        session.edit(|s| {
            let mut bands = if keep.get_untracked() { s.bands().to_vec() } else { Vec::new() };
            bands.extend(new);
            bands.sort_by(|a, b| a.f.total_cmp(&b.f));
            *s.bands_mut() = bands;
            s.select(None);
        });
        overlay.toast(format!("EQ by ear: added {n} filters. Ctrl+Z undoes it."));
    };
    view! {
        <p class="note">
            "You'll hear two short sounds over and over: first a " <b>"reference"</b> ", then a " <b>"test"</b>
            " sound. They have different pitches. " <b>"Ignore the pitch"</b> " and only judge which is louder. Move the slider until they sound "
            <b>"equally loud"</b> ", then press " <i>"Next"</i> "."
        </p>
        <p class="note">
            "Your EQ is switched off while you do this. Keep your normal listening volume and don't change it until the end. Keys: left and right arrows adjust (Shift for bigger steps), Enter goes to the next step, Space plays or pauses. Press Play when you're ready."
        </p>
        <div class="earstep">
            <span id="eaN">{move || if finished.get() { "Done".into() } else { format!("Step {} of {STEPS}", step.get() + 1) }}</span>
            <b id="eaF">
                {move || match EAR_BANDS.get(step.get()) {
                    Some(f) => format!("Test sound: {} (reference 1 kHz)", hz_label(*f)),
                    None => format!("{} of {STEPS} bands matched", progress.get().count()),
                }}
            </b>
        </div>
        <div class="earrow">
            <span>"quieter"</span>
            <input
                type="range" id="eaSl" min=-RANGE max=RANGE step="0.5" disabled=move || finished.get() prop:value=move || level.get().to_string()
                class:home=move || level.get() == 0.0 title="Right-click to reset"
                on:input=move |e| set_level(event_target_value(&e).parse().unwrap_or(0.0)) on:contextmenu=crate::dom::instead(move || if !finished.get_untracked() { set_level(0.0) })
            />
            <span>"louder"</span>
            <b id="eaV">{move || format!("{}{} dB", if level.get() > 0.0 { "+" } else { "" }, to_fixed(level.get(), 1))}</b>
        </div>
        <div class="abxbar">
            <button id="eaPlay" class="key" class:on=move || playing.get() disabled=move || finished.get() on:click=move |_| play(!playing.get_untracked())>
                <Icon name=Signal::derive(move || if playing.get() { "pause" } else { "play" })/>
                {move || if playing.get() { "Pause" } else { "Play" }}
            </button>
            <button id="eaBack" disabled=move || step.get() == 0 on:click=move |_| go(step.get_untracked().saturating_sub(1))>"Back"</button>
            <button id="eaSkip" disabled=move || finished.get() on:click=move |_| next(None)>"Skip this one"</button>
            <button id="eaNext" class="pri" disabled=move || finished.get() on:click=move |_| next(Some(level.get_untracked()))>"Equally loud, next"</button>
        </div>
        <div id="eaDone" style:display=move || if finished.get() { "" } else { "none" }>
            <p id="eaSum" class="note">{summary}</p>
            <div class="frow">
                <label>"Strength"</label>
                <input
                    type="range" id="eaStr" min="20" max="100" step="5" prop:value=move || strength.get().to_string()
                    class:home=move || strength.get() == 70.0 title="Right-click to reset"
                    on:input=move |e| strength.set(event_target_value(&e).parse().unwrap_or(70.0)) on:contextmenu=crate::dom::instead(move || strength.set(70.0))
                />
                <b id="eaStrV">{move || format!("{}%", strength.get())}</b>
            </div>
            <label class="chk">
                <input type="checkbox" id="eaKeep" prop:checked=move || keep.get() on:change=move |e| keep.set(event_target_checked(&e))/>
                " Keep my existing filters (add on top)"
            </label>
            <p class="note">
                {format!("The result makes every band about equally loud according to the ISO 226 equal-loudness contours at {PHON} phon. Most people like a little more bass than that: add some with Tilt on the Tone tab. It is only as good as your matching, so if it sounds odd, run it again.")}
            </p>
            <div class="abxbar"><button id="eaApply" class="pri" disabled=move || result.with(Option::is_none) on:click=apply>"Apply EQ"</button></div>
        </div>
    }
}
