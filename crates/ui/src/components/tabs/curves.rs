use super::{quick_fit::QuickFit, target_adjust::TargetAdjust};
use crate::components::{icon::Icon, num_field::Field};
use crate::files::{clear_eq, pick, Kind};
use crate::model::{colours, js::parse_num, state::{Meas, State}};
use crate::{overlay::Overlay, session::Session, squig::Squig, theme::Theme};
use leptos::prelude::*;

/// Every curve on the graph with its controls, the target, and Auto-EQ.
#[component]
pub fn Curves() -> impl IntoView {
    let (session, overlay, squig) = (Session::get(), Overlay::get(), Squig::get());
    let count = Memo::new(move |_| session.state.with(|s| s.meas.len()));
    let several = Memo::new(move |_| session.state.with(|s| s.headphones(true).len() > 1));
    let has_target = Memo::new(move |_| session.state.with(|s| s.target.is_some()));
    let to_headphone = Memo::new(move |_| session.state.with(|s| s.target.as_ref().is_some_and(|t| t.phone.is_some())));
    view! {
        <h4>"Curves"</h4>
        <Show when=move || several.get()>
            <p class="note">
                "With several headphones showing, the graph draws one line per headphone: the average of its left and right (the squig.link way). Hide the others to see a single headphone's L and R."
            </p>
        </Show>
        <div class="frow">
            <button id="mSquig" on:click=move |_| squig.open()><Icon name="plus"/>"squig.link…"</button>
            <button id="mFile" on:click=move |_| pick(session, overlay, Kind::Measurement)>"Import file…"</button>
        </div>
        <div id="mList">
            <For each=move || 0..count.get() key=|i| *i let:i><Curve i/></For>
            {move || if count.get() == 0 {
                view! { <p class="note">"No curves yet. Use squig.link… to browse a site, or import an exported .txt."</p> }.into_any()
            } else {
                view! { <ResultRow/> }.into_any()
            }}
            <EqRow/>
        </div>
        <h4>"Target"</h4>
        <div id="tRow">
            <Show when=move || has_target.get() fallback=|| view! { <p class="note">"No target loaded."</p> }><TargetRow/></Show>
            <div class="frow"><button id="tFile" on:click=move |_| pick(session, overlay, Kind::Target)>"Import target…"</button><AnotherHeadphone/></div>
            <Show when=move || to_headphone.get()>
                <p class="note">"Above about 8 kHz a measurement depends on fit and on the ear, so an exact match there may not sound closer. To leave the treble alone, lower the upper limit in Auto-EQ's options."</p>
            </Show>
        </div>
        <div id="tAdj"><Show when=move || has_target.get()><TargetAdjust/></Show></div>
        <QuickFit/>
    }
}

/// Match another headphone instead of a target curve.
#[component]
pub fn AnotherHeadphone() -> impl IntoView {
    let squig = Squig::get();
    view! {
        <button class="tphone" title="EQ your headphone to sound like another one from the same database" on:click=move |_| squig.open_to_aim()>
            "Another headphone…"
        </button>
    }
}

/// A small lit button: the eye that shows or hides a curve, and the like.
#[component]
fn Lamp(#[prop(into)] on: Signal<bool>, icon: &'static str, title: &'static str, press: impl Fn() + 'static) -> impl IntoView {
    view! { <button class="ibtn sm lamp" class:on=move || on.get() title=title on:click=move |_| press()><Icon name=icon/></button> }
}
#[component]
fn Remove(title: &'static str, press: impl Fn() + 'static) -> impl IntoView {
    view! { <button class="ibtn sm" title=title on:click=move |_| press()><Icon name="x"/></button> }
}
/// The curve's own offset in dB.
#[component]
fn Offset(#[prop(into)] value: Signal<f64>, set: impl Fn(f64) + 'static) -> impl IntoView {
    view! {
        <span class="slot">
            <Field
                class="off" title="Offset (dB)" select=true text=Signal::derive(move || value.get().to_string())
                commit=move |t: String| set(parse_num(&t).unwrap_or(0.0).clamp(-60.0, 60.0))
            />
        </span>
    }
}

/// What a row shows of its measurement: everything but the curve itself.
#[derive(Clone, Debug, Default, PartialEq)]
struct Row {
    name: String,
    ch: String,
    on: bool,
    res: bool,
    off: f64,
    colour: String,
    /// The database it came from, for the tooltip and for the line under the name.
    from: String,
    note: String,
    smoothed: bool,
}
fn row(s: &State, i: usize) -> Option<Row> {
    let m = s.meas.get(i)?;
    let from = |m: &Meas| m.src.clone().unwrap_or_default();
    let mixed = s.meas.iter().any(|x| from(x) != from(m)) || s.meas.iter().any(|x| from(x) != from(&s.meas[0]));
    let smoothed = m.extra.get("pre").and_then(|p| p.as_bool()) == Some(true);
    let source = m.src_name.clone().filter(|n| !n.is_empty()).or(mixed.then(|| "unknown source".to_string()));
    let note = source.into_iter().chain(smoothed.then(|| "smoothed".to_string())).collect::<Vec<_>>().join(" · ");
    Some(Row {
        name: m.name.clone(), ch: m.ch.clone().unwrap_or_default(), on: m.on, res: m.res, off: m.off, colour: m.color.clone(), from: from(m), note, smoothed,
    })
}

#[component]
fn Curve(i: usize) -> impl IntoView {
    let (session, squig, light) = (Session::get(), Squig::get(), Theme::get().light);
    let row = Memo::new(move |_| session.state.with(|s| row(s, i)).unwrap_or_default());
    let change = move |f: &dyn Fn(&mut Meas)| session.change(|s| s.meas.get_mut(i).into_iter().for_each(f));
    let part = move |f: fn(&Row) -> bool| Memo::new(move |_| row.with(f));
    let remove = move || {
        session.change(|s| {
            if i < s.meas.len() {
                s.meas.remove(i);
            }
        })
    };
    let note = move || Some(row.get()).filter(|r| !r.note.is_empty()).map(|r| {
        let why = if r.smoothed { "This file looks already smoothed. " } else { "" };
        view! { <em title=format!("{why}{}", r.from)>{r.note}</em> }
    });
    view! {
        <div class="crow">
            <i class="dot" style:background=move || colours::shown(&row.get().colour, light.get())></i>
            <span class="nm" title=move || row.get().name>{move || row.get().name}</span>
            <span class="ctl">
                <select
                    prop:value=move || row.get().ch
                    on:change=move |e| {
                        let ch = event_target_value(&e);
                        change(&|m| m.ch = Some(ch.clone()));
                    }
                >
                    <option value="both">"L+R"</option>
                    <option value="L">"L"</option>
                    <option value="R">"R"</option>
                </select>
                <Offset value=Signal::derive(move || row.with(|r| r.off)) set=move |v| change(&|m| m.off = v)/>
                <Lamp icon="eye" title="Show or hide" on=part(|r| r.on) press=move || change(&|m| m.on = !m.on)/>
                <Lamp icon="wave" title="Show with EQ applied" on=part(|r| r.res) press=move || change(&|m| m.res = !m.res)/>
                <button class="ibtn sm" title="Use as target: EQ another headphone to sound like this one" on:click=move |_| squig.aim_for_loaded(i)><Icon name="aim"/></button>
                <Remove title="Remove" press=remove/>
            </span>
            {note}
        </div>
    }
}

/// The curves with the EQ applied are a layer too, with its own eye.
#[component]
fn ResultRow() -> impl IntoView {
    let session = Session::get();
    let on = Memo::new(move |_| session.state.with(|s| s.show_result));
    view! {
        <div class="crow">
            <i class="dot" style="background: var(--acc);"></i>
            <span class="nm">"Result with EQ (L+R average)"</span>
            <span class="ctl">
                <Lamp
                    icon="eye" title="Show or hide the result line (your curves with the EQ applied)" on
                    press=move || session.change(|s| s.show_result = !s.show_result)
                />
            </span>
        </div>
    }
}

/// So is the EQ itself. Its eye is remembered separately for with and without a result on screen.
#[component]
fn EqRow() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let over = |s: &State| s.show_result && s.meas.iter().any(|m| m.on && m.res);
    let on = Memo::new(move |_| session.state.with(|s| if over(s) { s.show_eq_over } else { s.show_eq }));
    let count = Memo::new(move |_| {
        session.state.with(|s| match s.bands().len() {
            _ if s.shows_both_sides() => format!("L {} · R {} filters", s.eq.l.len(), s.eq.r.len()),
            n => format!("{n} filter{}", if n == 1 { "" } else { "s" }),
        })
    });
    let toggle = move || {
        session.change(|s| {
            let on = if over(s) { &mut s.show_eq_over } else { &mut s.show_eq };
            *on = !*on;
        })
    };
    view! {
        <div class="crow">
            <i class="dot" style="background: var(--acc);"></i>
            <span class="nm">"EQ curve — "{count}</span>
            <span class="ctl">
                <Lamp icon="eye" title="Show or hide the EQ filter curve" on press=toggle/>
                <Remove title="Remove all filters (every channel)" press=move || clear_eq(session, overlay)/>
            </span>
        </div>
    }
}

#[component]
fn TargetRow() -> impl IntoView {
    let session = Session::get();
    let name = Memo::new(move |_| session.state.with(|s| s.target.as_ref().map(|t| t.name.clone()).unwrap_or_default()));
    let off = Memo::new(move |_| session.state.with(|s| s.target.as_ref().map_or(0.0, |t| t.off)));
    let flat = Memo::new(move |_| session.state.with(|s| s.flat));
    let remove = move || {
        session.change(|s| {
            s.target = None;
            s.flat = false;
        })
    };
    view! {
        <div class="crow">
            <i class="dot" style="background: var(--mut);"></i>
            <span class="nm" title=move || name.get()>{name}" Target"</span>
            <span class="ctl">
                <button
                    class=move || if flat.get() { "key on" } else { "key" } id="tFlat" title="Flatten the target: show measurements relative to it"
                    on:click=move |_| session.change(|s| s.flat = !s.flat)
                >"Compensate"</button>
                <Offset value=off set=move |v| session.change(|s| s.target.iter_mut().for_each(|t| t.off = v))/>
                <Lamp
                    icon="eye" title="Show or hide" on=Memo::new(move |_| session.state.with(|s| s.show_target))
                    press=move || session.change(|s| s.show_target = !s.show_target)
                />
                <Remove title="Remove target" press=remove/>
            </span>
        </div>
    }
}
