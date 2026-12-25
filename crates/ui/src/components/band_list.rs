use super::{icon::Icon, num_field::Field};
use crate::files::{export, pick, Kind};
use crate::model::{bands::{type_icon, type_name, Param}, eq::Band, js::parse_num};
use crate::overlay::{cancel, choice, in_a_field, primary, Dialog, Overlay};
use crate::{dom, session::Session};
use leptos::{html, prelude::*};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlElement;

pub const BAND_DELETED: &str = "Band deleted. Ctrl+Z brings it back.";

#[component]
pub fn BandList() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let count = Memo::new(move |_| session.state.with(|s| s.bands().len()));
    let summary = Memo::new(move |_| {
        session.state.with(|s| {
            let (n, on, picked) = (s.bands().len(), s.bands().iter().filter(|b| b.on).count(), s.live.selected.len());
            let selected = if picked > 1 { format!(" · {picked} selected") } else { String::new() };
            format!("{n} band{}, {on} on{selected}", if n == 1 { "" } else { "s" })
        })
    });
    let add = move |_| {
        if !session.state.with_untracked(|s| s.live.locked) {
            session.edit(|s| s.add_band(s.suggested_band()));
        }
    };
    view! {
        <div class="bhead">
            <span class="cap" id="bcount">{summary}</span>
            <span class="grow"></span>
            <button class="ibtn" id="importCfg" title="Import filters from a text file (Equalizer APO, squig.link, AutoEQ, Peace)" aria-label="Import filters" on:click=move |_| pick(session, overlay, Kind::Filters)>
                <Icon name="down"/>
            </button>
            <button class="ibtn" id="exportCfg" title="Export your EQ for Equalizer APO, Wavelet, JamesDSP and others" aria-label="Export EQ" on:click=move |_| export(session, overlay)>
                <Icon name="up"/>
            </button>
            <button class="btn" id="addBand" on:click=add><Icon name="plus"/>"Add band"</button>
            <button class="ibtn sm" id="sortBands" title="Sort by frequency" on:click=move |_| session.edit(|s| s.sort_bands())>
                <Icon name="sort"/>
            </button>
        </div>
        <div class="blist" id="blist" role="listbox" aria-label="Bands">
            <For each=move || 0..count.get() key=|i| *i let:i>
                <Row i/>
            </For>
            <Show when=move || count.get() == 0>
                <p class="note">"No bands yet. Double-click the graph to add one, or run Auto-EQ."</p>
            </Show>
        </div>
    }
}

/// Ask for a band's name; leaving it empty brings the automatic one back.
pub fn rename_band(session: Session, overlay: Overlay, i: usize) {
    let Some(now) = session.state.with_untracked(|s| s.bands().get(i).map(Band::title)) else { return };
    spawn_local(async move {
        let dialog = Dialog {
            title: format!("Name band {}", i + 1),
            buttons: vec![cancel("Cancel"), choice("Use automatic name", ""), primary("Save", "")],
            input: Some(now),
            ..Dialog::default()
        };
        if let Some(name) = overlay.ask(dialog).await {
            session.edit(|s| s.bands_mut().get_mut(i).into_iter().for_each(|b| b.rename(&name)));
        }
    });
}

/// The band in one place of the list. It stays when bands before it go, and shows whichever band is there then.
#[component]
fn Row(i: usize) -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let band = Memo::new(move |_| session.state.with(|s| s.bands().get(i).cloned().unwrap_or_default()));
    let selected = Memo::new(move |_| session.state.with(|s| s.is_selected(i)));
    let first_stop = Memo::new(move |_| session.state.with(|s| s.is_selected(i) || (i == 0 && s.current().is_none())));
    let on = Memo::new(move |_| band.with(|b| b.on));
    let kind = Memo::new(move |_| band.with(|b| b.t.clone()));
    let row = NodeRef::<html::Div>::new();
    // A click also focuses the row. The click itself decides what is selected then, so Ctrl+click can add to it.
    let pressed = StoredValue::new(false);
    let at_row = move |t: Option<web_sys::EventTarget>| t.is_some() && t == row.get_untracked().map(|r| r.unchecked_into());
    let press = move |e: web_sys::MouseEvent| {
        pressed.set_value(false);
        if in_a_field(&e) {
            return;
        }
        let add = e.ctrl_key() || e.shift_key() || e.meta_key();
        session.change(|s| if add { s.toggle_selected(i) } else { s.select(Some(i)) });
    };
    let keys = move |e: web_sys::KeyboardEvent| {
        let step: isize = match e.key().as_str() {
            "ArrowDown" => 1,
            "ArrowUp" => -1,
            _ => return,
        };
        if !at_row(e.target()) {
            return;
        }
        e.prevent_default();
        let to = i.saturating_add_signed(step).min(session.state.with_untracked(|s| s.bands().len()).saturating_sub(1));
        session.change(|s| s.select(Some(to)));
        let next = dom::document().get_element_by_id("blist").and_then(|l| l.children().item(to as u32));
        if let Some(r) = next.and_then(|r| r.dyn_into::<HtmlElement>().ok()) {
            let _ = r.focus();
        }
    };
    view! {
        <div
            class="brow" class:sel=selected class:off=move || !on.get() node_ref=row role="option"
            aria-selected=move || selected.get().to_string() tabindex=move || if first_stop.get() { "0" } else { "-1" }
            on:mousedown=move |_| pressed.set_value(true)
            on:click=press
            on:focus=move |_| {
                if !pressed.get_value() && !selected.get_untracked() {
                    session.change(|s| s.select(Some(i)));
                }
            }
            on:keydown=keys
        >
            <button
                class="del pw" title=move || if on.get() { "Switch this band off" } else { "Switch this band on" }
                aria-pressed=move || on.get().to_string()
                on:click=move |e| {
                    e.stop_propagation();
                    session.edit(|s| s.bands_mut()[i].on ^= true);
                }
            >
                <Icon name="power"/>
            </button>
            <span class="idx">{format!("{:02}", i + 1)}</span>
            <span class="ty" title=move || type_name(&kind.get()).to_string()>
                <Icon name=Signal::derive(move || type_icon(&kind.get())) class="ty"/>
            </span>
            <span
                class="nm" title="Double-click to rename"
                on:dblclick=move |e| {
                    e.stop_propagation();
                    rename_band(session, overlay, i);
                }
            >{move || band.with(Band::title)}</span>
            <span class="sc"><Show when=move || !on.get()><span class="stamp">"Off"</span></Show></span>
            <Cell i band param=Param::Freq/>
            <Cell i band param=Param::Gain/>
            <Cell i band param=Param::Width/>
            <button
                class="del" title=format!("Delete band {}", i + 1)
                on:click=move |e| {
                    e.stop_propagation();
                    session.edit(|s| s.delete_band(i));
                    overlay.toast(BAND_DELETED);
                }
            >
                <Icon name="x"/>
            </button>
        </div>
    }
}

/// One of the numbers in a row.
#[component]
fn Cell(i: usize, band: Memo<Band>, param: Param) -> impl IntoView {
    let session = Session::get();
    let (class, what) = match param {
        Param::Freq => ("f", "frequency in Hz"),
        Param::Gain => ("g", "gain in dB"),
        Param::Width => ("q", "Q"),
    };
    let usable = Memo::new(move |_| band.with(|b| param.applies(b)));
    let text = Signal::derive(move || band.with(|b| if param.applies(b) { param.text(b) } else { "—".into() }));
    let commit = move |t: String| {
        session.edit(|s| {
            if let (Some(b), Some(v)) = (s.bands_mut().get_mut(i), parse_num(&t)) {
                param.set(b, v);
            }
        })
    };
    view! { <Field class label=format!("Band {} {what}", i + 1) text commit disabled=Signal::derive(move || !usable.get()) select=true/> }
}
