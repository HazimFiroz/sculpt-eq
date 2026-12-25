use crate::audio::{Side, Sound, Tone};
use crate::components::{ear_match, icon::Icon, num_field::Field};
use crate::model::bands::{hz_label, hz_text};
use crate::model::eq::Band;
use crate::model::hearing::filter_between;
use crate::model::js::{parse_num, round, round_to};
use crate::{overlay::Overlay, session::Session};
use leptos::prelude::*;

const SOUNDS: [(&str, &str, Sound); 4] = [
    ("sine", "Sine", Sound::Sine), ("pink", "Pink noise (full band)", Sound::Pink), ("pink1", "Pink noise, 1 octave", Sound::Octave),
    ("pink3", "Pink noise, 1/3 octave", Sound::ThirdOctave),
];
const SIDES: [(&str, &str, Side); 3] = [("stereo", "Stereo", Side::Both), ("L", "Left", Side::Left), ("R", "Right", Side::Right)];

/// Cut or boost, and by how many dB: what "Fix a resonance" will add. Kept while another tab is open.
#[derive(Clone, Copy)]
pub struct Fix {
    boost: RwSignal<bool>,
    gain: RwSignal<f64>,
}
impl Fix {
    /// Call once, inside the app's root component.
    pub fn start() {
        provide_context(Fix { boost: RwSignal::new(false), gain: RwSignal::new(3.0) });
    }
}

/// EQ by ear, a test tone, and turning a resonance heard with it into a filter.
#[component]
pub fn Tests() -> impl IntoView {
    let (session, overlay, tone) = (Session::get(), Overlay::get(), Tone::get());
    view! {
        <h4>"EQ by ear " <i>"no pitch judging needed"</i></h4>
        <p class="note">
            "If sweeps don't work for you because you can't tell a change in pitch from a change in volume, use this instead: you only ever decide which of two sounds is louder."
        </p>
        <div class="frow"><button class="pri wide" id="earGo" on:click=move |_| ear_match::open(session, overlay, tone)>"Start EQ by ear…"</button></div>
        <TestTone/>
        <h4>"Fix a resonance"</h4>
        <ol class="steps">
            <li><b>"1"</b><span>"Play a tone above and move " <em>"Freq"</em> ", or sweep across the graph, until you hear the problem."</span></li>
            <li>
                <b>"2"</b>
                <span>"Mark where the problem " <em>"starts"</em> " and " <em>"ends"</em> "."</span>
                <Mark which=0/>
                <Mark which=1/>
            </li>
            <li><b>"3"</b><span>"Choose what to do and add the filter."</span><AddFilter/></li>
        </ol>
    }
}

#[component]
fn TestTone() -> impl IntoView {
    let (session, tone) = (Session::get(), Tone::get());
    let sweep = Memo::new(move |_| session.state.with(|s| s.live.sweep));
    let sound = Memo::new(move |_| tone.settings.get().sound);
    let side = Memo::new(move |_| tone.settings.get().side);
    let freq = Memo::new(move |_| tone.settings.get().freq);
    let level = Memo::new(move |_| tone.settings.get().level);
    let set_freq = move |f: f64| tone.glide(|t| t.freq = f.clamp(20.0, 20000.0));
    let nudge = move |up: bool, fine: bool| {
        let k = if fine { 1.001 } else { 1.005 };
        set_freq(freq.get_untracked() * if up { k } else { 1.0 / k });
    };
    let set_level = move |db: f64| tone.glide(|t| t.level = round(db).clamp(-70.0, -6.0));
    let choose_sound = move |e| {
        let v = event_target_value(&e);
        if let Some(s) = SOUNDS.iter().find(|s| s.0 == v) {
            tone.restart_with(|t| t.sound = s.2);
        }
    };
    let choose_side = move |e| {
        let v = event_target_value(&e);
        if let Some(s) = SIDES.iter().find(|s| s.0 == v) {
            tone.restart_with(|t| t.side = s.2);
        }
    };
    view! {
        <h4>"Test tone"</h4>
        <p class="note warn">"Plays through your default Windows output (so through Equalizer APO). Start quiet — the maximum is −6 dBFS."</p>
        <div class="frow">
            <select id="gType" prop:value=move || SOUNDS.iter().find(|s| s.2 == sound.get()).map(|s| s.0) on:change=choose_sound>
                {SOUNDS.map(|(key, name, _)| view! { <option value=key>{name}</option> })}
            </select>
            <select id="gOut" prop:value=move || SIDES.iter().find(|s| s.2 == side.get()).map(|s| s.0) on:change=choose_side>
                {SIDES.map(|(key, name, _)| view! { <option value=key>{name}</option> })}
            </select>
        </div>
        <div class="frow">
            <label>"Freq"</label>
            <input
                type="range" id="gFreq" min="0" max="1000" step="any" title="Arrow keys and the mouse wheel move it in small steps, with Shift in very small ones. Right-click to reset."
                class:home=move || freq.get() == 1000.0 on:contextmenu=crate::dom::instead(move || set_freq(1000.0))
                prop:value=move || ((freq.get() / 20.0).ln() / 1000f64.ln() * 1000.0).to_string()
                on:keydown=move |e| {
                    let up = match e.key().as_str() {
                        "ArrowRight" | "ArrowUp" => true,
                        "ArrowLeft" | "ArrowDown" => false,
                        _ => return,
                    };
                    e.prevent_default();
                    nudge(up, e.shift_key());
                }
                on:wheel=move |e| {
                    e.prevent_default();
                    // Shift turns the wheel sideways
                    nudge(e.delta_y() + e.delta_x() < 0.0, e.shift_key());
                }
                on:input=move |e| set_freq(20.0 * 1000f64.powf(event_target_value(&e).parse::<f64>().unwrap_or(0.0) / 1000.0))
            />
            <span class="fld">
                <Field
                    class="num" id="gFreqN" text=Signal::derive(move || hz_text(freq.get())) disabled=Signal::derive(move || sound.get() == Sound::Pink)
                    commit=move |t: String| if let Some(v) = parse_num(&t) { set_freq(v) }
                />
                <span class="u">"Hz"</span>
            </span>
        </div>
        <div class="frow">
            <label>"Level"</label>
            <input
                type="range" id="gLvl" min="-70" max="-6" step="1" prop:value=move || level.get().to_string()
                class:home=move || level.get() == -30.0 title="Right-click to reset"
                on:input=move |e| set_level(event_target_value(&e).parse().unwrap_or(-30.0)) on:contextmenu=crate::dom::instead(move || set_level(-30.0))
            />
            <span class="fld">
                <Field
                    class="num" id="gLvlN" text=Signal::derive(move || level.get().to_string())
                    commit=move |t: String| if let Some(v) = parse_num(&t) { set_level(v) }
                />
                <span class="u">"dB"</span>
            </span>
        </div>
        <div class="frow">
            <button class="pri wide" id="gPlay" on:click=move |_| tone.toggle()>
                <Icon name=Signal::derive(move || if tone.playing.get() { "pause" } else { "play" })/>
                {move || if tone.playing.get() { "Stop" } else { "Play" }}
            </button>
            <button
                class="key" id="gSweep" class:on=move || sweep.get() aria-pressed=move || sweep.get().to_string()
                on:click=move |_| session.state.update(|s| s.live.sweep = !s.live.sweep)
            >"Sweep on graph"</button>
        </div>
        <p class="note">
            {move || if sweep.get() {
                "Drag across the graph to hear the tone move; it stops when you let go. Shift makes it finer. Press the button again or Esc to edit bands."
            } else {
                "You can also hold Alt and drag across the graph at any time to sweep the tone."
            }}
        </p>
    }
}

/// Where the resonance starts (0) or ends (1): typed, from the tone, or by clicking the graph.
#[component]
fn Mark(which: usize) -> impl IntoView {
    let (session, overlay, tone) = (Session::get(), Overlay::get(), Tone::get());
    let (name, word, field, from_tone, on_graph) = [("Start", "start", "mkA", "tA", "pA"), ("End", "end", "mkB", "tB", "pB")][which];
    let at = Memo::new(move |_| session.state.with(|s| s.live.marks[which]));
    let set = move |f: f64| session.state.update(|s| s.live.marks[which] = Some(f));
    let place = move |_| {
        session.state.update(|s| s.live.placing = Some(which));
        overlay.toast(format!("Click the graph to place the {word} mark"));
    };
    view! {
        <div class="mkrow">
            <label>{name}</label>
            <span class="fld">
                <Field
                    class="num" id=field placeholder="—" text=Signal::derive(move || at.get().map(hz_text).unwrap_or_default())
                    commit=move |t: String| if let Some(v) = parse_num(&t) { set(v.clamp(20.0, 20000.0)) }
                />
                <span class="u">"Hz"</span>
            </span>
            <button id=from_tone title="Use the tone's current frequency" on:click=move |_| set(round(tone.settings.get_untracked().freq))>"From tone"</button>
            <button id=on_graph title="Then click the graph" on:click=place>"On graph"</button>
        </div>
    }
}

#[component]
fn AddFilter() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let Fix { boost, gain } = expect_context();
    let filter = Memo::new(move |_| match session.state.with(|s| s.live.marks) {
        [Some(a), Some(b)] => Some(filter_between(a, b)),
        _ => None,
    });
    let what = |boost: bool| if boost { "boost" } else { "cut" };
    let mode = move |to: bool, key: &'static str, name: &'static str| {
        view! { <button data-m=key class:on=move || boost.get() == to on:click=move |_| boost.set(to)>{name}</button> }
    };
    let add = move |_| {
        let Some((f, q)) = filter.get_untracked() else { return overlay.toast("Mark both a start and an end first") };
        if session.state.with_untracked(|s| s.live.locked) {
            return;
        }
        let (up, g) = (boost.get_untracked(), gain.get_untracked());
        session.edit(|s| {
            s.bands_mut().push(Band { g: if up { g } else { -g }, q, ..Band::at(round_to(f, 1)) });
            s.select(Some(s.bands().len() - 1));
        });
        overlay.toast(format!("Added {} at {}, Q {q}", what(up), hz_label(f)));
    };
    view! {
        <div class="frow">
            <div class="seg" id="mkMode">{mode(false, "dip", "Cut")}{mode(true, "peak", "Boost")}</div>
            <span class="fld">
                <Field
                    class="num" id="mkG" text=Signal::derive(move || gain.get().to_string())
                    commit=move |t: String| if let Some(v) = parse_num(&t) { gain.set(round_to(v.abs(), 1).clamp(0.5, 20.0)) }
                />
                <span class="u">"dB"</span>
            </span>
        </div>
        <p class="note" id="mkPrev">
            {move || match filter.get() {
                Some((f, q)) => format!("Will add a {} of {} dB at {} (Q {q}).", what(boost.get()), gain.get(), hz_label(f)),
                None => "Set both marks to see the filter.".into(),
            }}
        </p>
        <div class="frow">
            <button class="pri wide" id="mkAdd" on:click=add>"Add filter"</button>
            <button id="mkClr" title="Remove both marks" on:click=move |_| session.state.update(|s| s.live.marks = [None; 2])>"Reset marks"</button>
        </div>
    }
}
