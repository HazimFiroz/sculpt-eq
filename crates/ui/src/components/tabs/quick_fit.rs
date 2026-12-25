use super::{curves::AnotherHeadphone, Check};
use crate::audio::Tone;
use crate::components::{ear_match, icon::Icon, num_field::Field};
use crate::files::{auto_eq, clear_eq, export, fit_again, pick, Kind};
use crate::model::js::{parse_num, round};
use crate::model::state::State;
use crate::{overlay::Overlay, session::Session, squig::Squig};
use leptos::prelude::*;

/// Auto-EQ in three steps: the headphone, the target, and how strongly to correct.
#[component]
pub fn QuickFit() -> impl IntoView {
    let (session, overlay, squig, tone) = (Session::get(), Overlay::get(), Squig::get(), Tone::get());
    let headphone = Memo::new(move |_| session.state.with(|s| s.meas.iter().find(|m| m.on).or(s.meas.first()).map(|m| m.base_name().to_string())));
    let target = Memo::new(move |_| session.state.with(|s| s.target.as_ref().map(|t| t.name.clone())));
    let suggested = Memo::new(move |_| session.state.with(|s| s.site_targets().into_iter().map(|t| t.name).filter(|n| !n.starts_with(['Δ', '∆'])).take(5).collect::<Vec<_>>()));
    let of = move |f: fn(&State) -> f64| Memo::new(move |_| session.state.with(f));
    let (strength, count) = (of(|s| s.match_opt.strength()), of(|s| s.match_opt.n));
    let (lo, hi) = (of(|s| or(s.match_opt.lo, 20.0)), of(|s| or(s.match_opt.hi, 20000.0)));
    let option = move |f: fn(&State) -> bool| Memo::new(move |_| session.state.with(f));

    let timer = StoredValue::new(None);
    let set_strength = move |v: f64| {
        session.change(|s| s.match_opt.strength = Some(round(v).clamp(0.0, 100.0)));
        fit_again(session, overlay, timer);
    };
    let step = |n: u8, text: &'static str| view! { <b>{n}</b><span>{text}</span> };
    let done = |text: &'static str, what: String| view! { <b><Icon name="check"/></b><span>{text}</span><em class="v">{what}</em> };
    view! {
        <div class="qf">
            <h4>"Auto-EQ"</h4>
            <ol class="steps">
                <li class:done=move || headphone.get().is_some()>
                    {move || match headphone.get() {
                        Some(h) => done("Your headphone", h).into_any(),
                        None => view! {
                            {step(1, "Your headphone")}
                            <div class="frow">
                                <button class="pri" id="qfMeas" on:click=move |_| squig.open()>"Browse squig.link…"</button>
                                <button id="qfFile" on:click=move |_| pick(session, overlay, Kind::Measurement)>"Import file…"</button>
                            </div>
                        }.into_any(),
                    }}
                </li>
                <li class:done=move || target.get().is_some()>
                    {move || match target.get() {
                        Some(t) => done("What to aim for", t).into_any(),
                        None => {
                            let chip = |name: String| {
                                let to = name.clone();
                                view! { <button class="chip2" data-t=name.clone() on:click=move |_| squig.pick_target(to.clone())>{name.clone()}</button> }
                            };
                            let chips = Some(suggested.get()).filter(|s| !s.is_empty());
                            view! {
                                {step(2, "What to aim for")}
                                {chips.map(|s| view! { <div class="frow">{s.into_iter().map(chip).collect_view()}</div> })}
                                <div class="frow"><button id="qfTgt" on:click=move |_| pick(session, overlay, Kind::Target)>"Import target…"</button><AnotherHeadphone/></div>
                            }.into_any()
                        }
                    }}
                </li>
                <li>
                    {step(3, "How strongly to correct")}
                    <div class="frow">
                        <input
                            type="range" id="qfSl" min="0" max="100" step="5" prop:value=move || strength.get().to_string()
                            class:home=move || strength.get() == 100.0 title="Right-click to reset"
                            on:input=move |e| set_strength(event_target_value(&e).parse().unwrap_or(100.0)) on:contextmenu=crate::dom::instead(move || set_strength(100.0))
                        />
                        <span class="fld">
                            <Field
                                class="num" id="qfN" text=Signal::derive(move || strength.get().to_string())
                                commit=move |t: String| if let Some(v) = parse_num(&t) { set_strength(v) }
                            />
                            <span class="u">"%"</span>
                        </span>
                    </div>
                    <button class="pri wide" id="qfApply" on:click=move |_| auto_eq(session, overlay)>"Apply EQ"</button>
                    <p class="note">
                        "0% leaves your headphone alone, 100% matches the target as closely as it can. After applying, drag the slider to hear the in-between."
                    </p>
                </li>
            </ol>
            <p class="note">
                "No measurement of your headphone? "
                <button class="link" id="qfEar" on:click=move |_| ear_match::open(session, overlay, tone)>"Tune it by ear"</button>
                " instead: you only compare loudness."
            </p>
            <div class="frow">
                <button id="aExport" title="Save or copy this EQ for another app" on:click=move |_| export(session, overlay)>"Export EQ…"</button>
                <button id="aClear" title="Remove every filter on every channel, plus tilt and contrast" on:click=move |_| clear_eq(session, overlay)>"Clear EQ"</button>
            </div>
            <details class="opts">
                <summary>"Options"</summary>
                <div class="frow">
                    <label>"Bands"</label>
                    <Field
                        class="num" kind="number" id="aN" range=("1", "30") text=Signal::derive(move || count.get().to_string())
                        commit=move |t: String| session.change(|s| s.match_opt.n = or(t.trim().parse().unwrap_or(0.0), 8.0).clamp(1.0, 30.0).floor())
                    />
                </div>
                <div class="frow">
                    <label>"Correct from"</label>
                    <span class="fld">
                        <Field
                            class="num" id="aLo" text=Signal::derive(move || lo.get().to_string())
                            commit=move |t: String| if let Some(v) = parse_num(&t) {
                                session.change(|s| s.match_opt.lo = round(v).clamp(20.0, or(s.match_opt.hi, 20000.0) - 100.0));
                            }
                        />
                        <span class="u">"Hz"</span>
                    </span>
                    <label>"to"</label>
                    <span class="fld">
                        <Field
                            class="num" id="aHi" text=Signal::derive(move || hi.get().to_string())
                            commit=move |t: String| if let Some(v) = parse_num(&t) {
                                session.change(|s| s.match_opt.hi = round(v).clamp(or(s.match_opt.lo, 20.0) + 100.0, 20000.0));
                            }
                        />
                        <span class="u">"Hz"</span>
                    </span>
                </div>
                <p class="note">
                    "Outside this range the EQ is kept flat. For example, set the upper limit to 5000 Hz to leave the treble alone. The ignored areas are shaded on the graph."
                </p>
                <Check id="aShelf" on=option(|s| s.match_opt.shelf) set=move |v| session.change(|s| s.match_opt.shelf = v) text="Use a low shelf where it helps"/>
                <Check id="aPres" on=option(|s| s.match_opt.preserve) set=move |v| session.change(|s| s.match_opt.preserve = v) text="Keep my existing filters (add on top)"/>
                <Check id="aInd" on=option(|s| s.match_opt.indep) set=move |v| session.change(|s| s.match_opt.indep = v) text="Correct left and right separately"/>
            </details>
        </div>
    }
}

fn or(v: f64, default: f64) -> f64 {
    if v == 0.0 { default } else { v }
}
