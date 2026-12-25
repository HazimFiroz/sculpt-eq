use super::Check;
use crate::components::num_field::Field;
use crate::model::js::{parse_num, round, to_fixed};
use crate::model::state::State;
use crate::{overlay::Overlay, session::Session};
use leptos::prelude::*;

/// Tilt, contrast, routing and crossfeed.
#[component]
pub fn Tone() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let exact = Memo::new(move |_| session.state.with(|s| s.eq.tilt.exact == Some(true)));
    let of = move |f: fn(&State) -> f64| Memo::new(move |_| session.state.with(f));
    let (tilt, contrast) = (of(|s| s.eq.tilt.amt), of(|s| s.eq.contrast));
    let (cutoff, feed) = (of(|s| s.eq.xf.fc), of(|s| s.eq.xf.feed));
    let mode = Memo::new(move |_| session.state.with(|s| s.eq.tilt.mode.clone()));
    let preset = Memo::new(move |_| session.state.with(|s| s.eq.xf.preset.clone()));

    let limit = move || if exact.get_untracked() { 3.0 } else { 6.0 };
    let set_tilt = move |v: f64| {
        let v = (round(v * 100.0) / 100.0).clamp(-limit(), limit());
        session.change(|s| s.eq.tilt.amt = v);
    };
    let shape = move |to: bool, name: &'static str| {
        let choose = move |_| {
            session.edit(|s| {
                s.eq.tilt.exact = Some(to);
                s.eq.tilt.amt = 0.0;
            })
        };
        view! { <button data-x=if to { "1" } else { "0" } class:on=move || exact.get() == to on:click=choose>{name}</button> }
    };
    let bake = move |_| {
        let mut next = session.state.get_untracked();
        overlay.toast(match next.bake() {
            Ok(()) => {
                session.edit(|s| *s = next);
                "Tilt and contrast baked into the bands"
            }
            Err(why) => why,
        });
    };
    let typed = move |set: fn(&mut State, f64)| move |t: String| {
        if let Some(v) = parse_num(&t) {
            session.change(|s| {
                set(s, v);
                s.eq.xf.preset = "custom".into();
            });
        }
    };
    let choose_crossfeed = move |e| {
        let to = event_target_value(&e);
        session.change(|s| {
            match to.as_str() {
                "chumoy" => (s.eq.xf.fc, s.eq.xf.feed) = (700.0, 6.0),
                "meier" => (s.eq.xf.fc, s.eq.xf.feed) = (650.0, 9.5),
                _ => {}
            }
            s.eq.xf.preset = to;
        });
    };
    view! {
        <h4>"Tilt " <i>"pivot 633 Hz"</i></h4>
        <div class="frow"><div class="seg" id="tShape">{shape(false, "Smooth shelves")}{shape(true, "Exact slope")}</div></div>
        <div class="frow" style:display=move || if exact.get() { "none" } else { "" }>
            <select id="tMode" prop:value=move || mode.get() on:change=move |e| session.edit(|s| s.eq.tilt.mode = event_target_value(&e))>
                <option value="full">"Full spectrum"</option>
                <option value="bt">"Bass / treble"</option>
                <option value="mid">"Midrange only"</option>
            </select>
        </div>
        <div class="frow">
            {move || {
                let l = if exact.get() { 3 } else { 6 };
                view! {
                    <input
                        type="range" id="tAmt" min=-l max=l step="0.01" prop:value=move || tilt.get().to_string()
                        on:pointerdown=move |_| session.remember()
                        class:home=move || tilt.get() == 0.0 title="Right-click to reset"
                        on:contextmenu=crate::dom::instead(move || set_tilt(0.0))
                        on:input=move |e| set_tilt(event_target_value(&e).parse().unwrap_or(0.0))
                        on:wheel=move |e| {
                            e.prevent_default();
                            let step = if e.shift_key() { 0.01 } else { 0.1 };
                            set_tilt(tilt.get_untracked() + if e.delta_y() < 0.0 { step } else { -step });
                        }
                    />
                }
            }}
            <span class="fld">
                <Field
                    class="num" id="tAmtN" text=Signal::derive(move || to_fixed(tilt.get(), 2))
                    commit=move |t: String| if let Some(v) = parse_num(&t) {
                        session.remember();
                        set_tilt(v);
                    }
                />
                <span class="u">{move || if exact.get() { "dB/oct" } else { "dB" }}</span>
            </span>
        </div>
        <p class="note">
            {move || if exact.get() {
                "Exact: a perfectly straight dB-per-octave slope through 633 Hz, written as an Equalizer APO GraphicEQ (FIR) filter. It adds a little latency."
            } else {
                "Smooth: two shelf filters, no added latency. The amount is the total difference between bass and treble."
            }}
        </p>
        <h4>"Contrast"</h4>
        <div class="frow">
            <input
                type="range" id="cCon" min="-100" max="100" step="1" prop:value=move || contrast.get().to_string()
                on:pointerdown=move |_| session.remember()
                class:home=move || contrast.get() == 0.0 title="Right-click to reset"
                on:contextmenu=crate::dom::instead(move || session.change(|s| s.eq.contrast = 0.0))
                on:input=move |e| session.change(|s| s.eq.contrast = event_target_value(&e).parse().unwrap_or(0.0))
            />
            <span class="fld">
                <Field
                    class="num" id="cConN" text=Signal::derive(move || contrast.get().to_string())
                    commit=move |t: String| if let Some(v) = parse_num(&t) {
                        session.edit(|s| s.eq.contrast = round(v).clamp(-100.0, 100.0));
                    }
                />
                <span class="u">"%"</span>
            </span>
        </div>
        <p class="note">"Contrast scales the gain of every peak/dip filter (+ sharpens, − flattens). Both controls are exported as normal filters."</p>
        <div class="frow"><button id="bake" on:click=bake>"Bake into bands"</button></div>
        <h4>"Routing"</h4>
        <Check id="rMono" on=Memo::new(move |_| session.state.with(|s| s.mono)) set=move |v| session.change(|s| s.mono = v) text="Mono output"/>
        <Check id="rPol" on=Memo::new(move |_| session.state.with(|s| s.polarity)) set=move |v| session.change(|s| s.polarity = v) text="Invert polarity"/>
        <h4>"Crossfeed " <i>"headphones"</i></h4>
        <Check id="xOn" on=Memo::new(move |_| session.state.with(|s| s.eq.xf.on)) set=move |v| session.edit(|s| s.eq.xf.on = v) text="Enable crossfeed"/>
        <div class="frow">
            <select id="xPre" prop:value=move || preset.get() on:change=choose_crossfeed>
                <option value="chumoy">"Chu Moy (700 Hz, 6 dB)"</option>
                <option value="meier">"Jan Meier (650 Hz, 9.5 dB)"</option>
                <option value="custom">"Custom"</option>
            </select>
        </div>
        <div class="frow">
            <label>"Cutoff"</label>
            <span class="fld">
                <Field class="num" id="xFc" text=Signal::derive(move || cutoff.get().to_string()) commit=typed(|s, v| s.eq.xf.fc = v.clamp(100.0, 3000.0))/>
                <span class="u">"Hz"</span>
            </span>
            <label>"Feed"</label>
            <span class="fld">
                <Field class="num" id="xFeed" text=Signal::derive(move || feed.get().to_string()) commit=typed(|s, v| s.eq.xf.feed = v.clamp(1.0, 20.0))/>
                <span class="u">"dB"</span>
            </span>
        </div>
        <p class="note">
            "Implemented as low-shelf filters on the mid and side signals (Equalizer APO has no crossfeed filter). Uses the linked EQ for both channels."
        </p>
    }
}
