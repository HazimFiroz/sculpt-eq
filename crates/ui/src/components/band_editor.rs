use super::band_list::{rename_band, BAND_DELETED};
use super::{dial::Dial, icon::Icon, num_field::Field};
use crate::model::bands::{type_name, Batch, Param, COMMON_TYPES};
use crate::model::{eq::Band, js::parse_num};
use crate::{overlay::Overlay, session::Session};
use leptos::prelude::*;
use sculpt_dsp::filters::TYPES;

/// A twelfth of an octave.
const TWELFTH: f64 = 1.0 / 12.0;

#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Nothing,
    One,
    Several,
}

/// The selected band's controls, or the changes for several bands; with nothing selected, a hint.
#[component]
pub fn BandEditor() -> impl IntoView {
    let session = Session::get();
    let shown = Memo::new(move |_| {
        session.state.with(|s| match s.live.selected.len() {
            0 => Shown::Nothing,
            1 => Shown::One,
            _ => Shown::Several,
        })
    });
    view! {
        <div class="editor" id="popup">
            {move || match shown.get() {
                Shown::Nothing => view! {
                    <p class="hint">
                        "Select a band on the graph or in the list below to tune it here. Drag a band to move it, scroll over it to change its width (Q), hold Shift for fine steps, or use the arrow keys."
                    </p>
                }.into_any(),
                Shown::One => view! { <OneBand/> }.into_any(),
                Shown::Several => view! { <SeveralBands/> }.into_any(),
            }}
        </div>
    }
}

/// The band in the editor. It stands still while the last band is being removed.
pub fn current_band(session: Session) -> Memo<Band> {
    Memo::new(move |old: Option<&Band>| session.state.with(|s| s.current_band().or(old).cloned().unwrap_or_default()))
}
/// Change the band in the editor as one undo step.
pub fn edit_current(session: Session, f: impl FnOnce(&mut Band)) {
    session.edit(|s| {
        if let Some(b) = s.current_band_mut() {
            f(b);
        }
    });
}
/// What a field under a dial or beside a slider does with the text typed into it.
pub fn commit_typed(session: Session, param: Param) -> impl Fn(String) + 'static {
    move |t| {
        if let Some(v) = parse_num(&t) {
            edit_current(session, |b| param.set(b, v));
        }
    }
}

#[component]
fn OneBand() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let band = current_band(session);
    let at = Memo::new(move |old: Option<&usize>| session.state.with(|s| s.current()).or(old.copied()).unwrap_or(0));
    let kind = Memo::new(move |_| band.with(|b| b.t.clone()));
    let on = Memo::new(move |_| band.with(|b| b.on));
    let locked = Memo::new(move |_| band.with(|b| b.lock));
    let inspected = Memo::new(move |_| session.state.with(|s| s.live.inspect == Some(at.get())));
    let dials = Memo::new(move |_| session.state.with(|s| s.controls == "dial"));
    let rare = move || Some(kind.get()).filter(|t| !COMMON_TYPES.contains(&t.as_str()));
    let key = |on: bool| if on { "key on" } else { "key" };
    let delete = move |_| {
        session.edit(|s| s.delete_band(at.get_untracked()));
        overlay.toast(BAND_DELETED);
    };
    view! {
        <div class="ehead">
            <b id="pNum">{move || format!("{:02}", at.get() + 1)}</b>
            <span class="nm" id="pName" on:dblclick=move |_| rename_band(session, overlay, at.get_untracked())>{move || band.with(Band::title)}</span>
            <span class="grow"></span>
            <button
                class="plain" id="pCtl" title="Switch between dials and sliders"
                on:click=move |_| session.change(|s| s.controls = if s.controls == "dial" { "slider" } else { "dial" }.into())
            >
                {move || if dials.get() { "Use sliders" } else { "Use dials" }}
            </button>
        </div>
        <div class="etypes">
            <div class="seg" id="pTypes">
                {COMMON_TYPES.map(|t| view! {
                    <button data-t=t class:on=move || kind.get() == t on:click=move |_| edit_current(session, |b| b.t = t.into())>
                        {type_name(t)}
                    </button>
                })}
            </div>
            <select
                id="pType" title="Other filter types" aria-label="Other filter types" class:on=move || rare().is_some()
                prop:value=move || rare().unwrap_or_default()
                on:change=move |e| {
                    let t = event_target_value(&e);
                    if !t.is_empty() {
                        edit_current(session, |b| b.t = t);
                    }
                }
            >
                <option value="">"More types"</option>
                {TYPES.into_iter().filter(|t| !COMMON_TYPES.contains(t)).map(|t| view! { <option value=t>{type_name(t)}</option> }).collect_view()}
            </select>
        </div>
        {move || if dials.get() {
            view! {
                <div class="kns">
                    <Dial param=Param::Freq label="Freq" ends=("20", "20k")/>
                    <Dial param=Param::Gain label="Gain" ends=("−20", "+20")/>
                    <Dial param=Param::Width label="Width (Q)" ends=("0.1", "20")/>
                </div>
            }.into_any()
        } else {
            view! {
                <div class="sls">
                    <Slider param=Param::Freq label="Freq"/>
                    <Slider param=Param::Gain label="Gain"/>
                    <Slider param=Param::Width label="Q"/>
                </div>
            }.into_any()
        }}
        <div class="ekeys">
            <button
                class=move || key(on.get()) id="pPow" title="Switch this band on or off" aria-pressed=move || on.get().to_string()
                on:click=move |_| edit_current(session, |b| b.on = !b.on)
            >
                {move || if on.get() { "Band on" } else { "Band off" }}
            </button>
            <button
                class=move || key(inspected.get()) id="pIns" title="Hear only this band's frequency region (click again to stop)"
                aria-pressed=move || inspected.get().to_string()
                on:click=move |_| session.set_inspect((!inspected.get_untracked()).then_some(at.get_untracked()))
            >
                "Inspect"
            </button>
            <button
                class=move || key(locked.get()) id="pLock" title="Lock this band so it cannot be moved" aria-pressed=move || locked.get().to_string()
                on:click=move |_| session.change(|s| s.current_band_mut().into_iter().for_each(|b| b.lock = !b.lock))
            >
                {move || if locked.get() { "Locked" } else { "Lock" }}
            </button>
            <MoveButton id="pMove" title="Move this band to the other channel"/>
            <button class="ibtn" id="pDel" title="Delete this band" aria-label="Delete this band" on:click=delete><Icon name="trash"/></button>
        </div>
    }
}

/// Moves the selected bands to the other channel.
#[component]
fn MoveButton(id: &'static str, #[prop(optional)] title: Option<&'static str>) -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let other = Memo::new(move |_| session.state.with(|s| s.channel_names().1));
    let go = move |_| {
        if !session.state.with_untracked(|s| s.can_move_bands()) {
            return overlay.toast("Switch to L or R first: Linked mirrors both channels");
        }
        let (to, mut n) = (other.get_untracked(), 0);
        session.edit(|s| n = s.move_selected());
        overlay.toast(format!("Moved {n} band{} to {to}", if n > 1 { "s" } else { "" }));
    };
    view! {
        <button class="btn" id=id title=title on:click=go><Icon name="move"/><span>{move || format!("Move to {}", other.get())}</span></button>
    }
}

#[component]
fn Slider(param: Param, label: &'static str) -> impl IntoView {
    let session = Session::get();
    let band = current_band(session);
    let place = Memo::new(move |_| band.with(|b| (param.position(b) * 1000.0 + 0.5).floor()));
    let fixed = Memo::new(move |_| band.with(|b| !param.applies(b)));
    let slide = move |e| {
        let Ok(v) = event_target_value(&e).parse::<f64>() else { return };
        session.change(|s| s.current_band_mut().into_iter().filter(|b| !b.lock).for_each(|b| param.move_to(b, v / 1000.0)));
    };
    let reset = move || {
        if !fixed.get_untracked() && band.with_untracked(|b| !b.lock) {
            edit_current(session, |b| param.reset(b));
        }
    };
    view! {
        <div class="sl">
            <label>{label}</label>
            <input
                type="range" min="0" max="1000" aria-label=label disabled=move || fixed.get() prop:value=move || place.get().to_string()
                on:pointerdown=move |_| session.remember() on:input=slide on:dblclick=move |_| reset()
                title="Right-click to reset" on:contextmenu=crate::dom::instead(reset)
            />
            <span class="fld">
                <Field
                    class="num" label=format!("{label} value") text=Signal::derive(move || band.with(|b| param.text(b)))
                    commit=commit_typed(session, param) disabled=fixed select=true
                />
                <span class="u">{param.unit()}</span>
            </span>
        </div>
    }
}

/// Changes for all selected bands at once.
#[component]
fn SeveralBands() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let count = Memo::new(move |_| session.state.with(|s| s.live.selected.len()));
    let button = move |id: &'static str, text: &'static str, change: Batch| {
        view! { <button class="btn" id=id on:click=move |_| session.edit(|s| s.change_selected(change))>{text}</button> }
    };
    let delete = move |_| {
        session.edit(|s| s.delete_selected());
        overlay.toast("Bands deleted. Ctrl+Z brings them back.");
    };
    view! {
        <div class="ehead"><span class="nm">{move || format!("{} bands selected", count.get())}</span></div>
        <div class="mult">
            <div class="row">
                <span class="cap">"Gain scale"</span>
                {button("gs1", "−10%", Batch::Scale(0.9))}
                {button("gs2", "+10%", Batch::Scale(1.1))}
                {button("gs3", "Invert", Batch::Invert)}
            </div>
            <div class="row">
                <span class="cap">"Gain shift"</span>
                {button("gh1", "−0.5 dB", Batch::Shift(-0.5))}
                {button("gh2", "+0.5 dB", Batch::Shift(0.5))}
            </div>
            <div class="row">
                <span class="cap">"Frequency"</span>
                {button("fq1", "−1/12 oct", Batch::Move(-TWELFTH))}
                {button("fq2", "+1/12 oct", Batch::Move(TWELFTH))}
            </div>
            <div class="row">
                <button class="btn" id="mPow" on:click=move |_| session.edit(|s| s.change_selected(Batch::Power))><Icon name="power"/>"On / off"</button>
                <MoveButton id="mMove"/>
                <button class="btn" id="mDel" on:click=delete><Icon name="trash"/>"Delete"</button>
            </div>
        </div>
    }
}
