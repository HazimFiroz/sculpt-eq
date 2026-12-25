use super::{blind_test, icon::Icon};
use crate::model::js::to_fixed;
use crate::model::state::{Edit, Slot, State};
use crate::{overlay::Overlay, session::Session};
use leptos::{ev::Event, prelude::*};

/// The control strip: what is edited, A/B compare, volume, mute and bypass.
#[component]
pub fn Dock() -> impl IntoView {
    view! {
        <footer class="dock">
            <EditControls/>
            <Compare/>
            <Volume/>
            <Switches/>
        </footer>
    }
}

/// `on` as a class name, for buttons that show a state.
fn lit(on: bool) -> &'static str {
    if on { "on" } else { "" }
}

#[component]
fn EditControls() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let read = move |f: fn(&State) -> bool| Memo::new(move |_| session.state.with(f));
    let (mid_side, locked) = (read(|s| s.eq.ms), read(|s| s.live.locked));
    let edit = Memo::new(move |_| session.state.with(|s| s.edit));
    let history = Memo::new(move |_| session.history.with(|h| (h.undo_len() > 0, h.redo_len() > 0)));

    let choose = move |to: Edit| {
        if session.state.with_untracked(|s| s.linking_changes_right(to)) {
            session.remember();
            overlay.toast("Linked: the right channel now follows the left. Ctrl+Z undoes it.");
        }
        session.change(|s| s.set_edit(to));
    };
    let mode = move |(key, name, to): (&'static str, &'static str, Edit)| {
        view! { <button data-m=key class=move || lit(edit.get() == to) on:click=move |_| choose(to)>{name}</button> }
    };
    let modes = move || match mid_side.get() {
        true => [("M", "Mid", Edit::M), ("S", "Side", Edit::S)].map(mode).collect_view(),
        false => [("L", "L", Edit::L), ("linked", "Linked", Edit::Linked), ("R", "R", Edit::R)].map(mode).collect_view(),
    };
    let toggle_mid_side = move |_| {
        session.edit(|s| s.toggle_mid_side());
        if mid_side.get_untracked() {
            overlay.toast("Mid/Side EQ: filters are applied to the mid and side signals");
        }
    };
    let clear = move |_| {
        if session.state.with_untracked(|s| !s.live.locked && !s.bands().is_empty()) {
            session.edit(|s| {
                s.bands_mut().clear();
                s.select(None);
            });
            overlay.toast("All bands deleted. Ctrl+Z brings them back.");
        }
    };
    view! {
        <div class="grp">
            <span class="cap">"Edit"</span>
            <div class="seg" id="chSeg">{modes}</div>
            <button
                class=move || format!("key {}", lit(mid_side.get())) id="msBtn" title="Mid/Side EQ: filters apply to the mid and side signals"
                aria-pressed=move || mid_side.get().to_string() on:click=toggle_mid_side
            >"Mid/Side"</button>
            <button class="ibtn sm" id="undoBtn" title="Undo (Ctrl+Z)" disabled=move || !history.get().0 on:click=move |_| session.undo()>
                <Icon name="undo"/>
            </button>
            <button class="ibtn sm" id="redoBtn" title="Redo (Ctrl+Y)" disabled=move || !history.get().1 on:click=move |_| session.redo()>
                <Icon name="redo"/>
            </button>
            <button class="ibtn sm" id="clearBtn" title="Delete all bands (Ctrl+Z undoes it)" on:click=clear><Icon name="trash"/></button>
            <button
                class=move || format!("ibtn sm lamp {}", lit(locked.get())) id="lockBtn"
                title=move || if locked.get() { "Editing is locked: click to unlock" } else { "Lock editing" }
                aria-pressed=move || locked.get().to_string() on:click=move |_| session.change(|s| s.live.locked = !s.live.locked)
            >
                <Icon name=Signal::derive(move || if locked.get() { "lock" } else { "unlock" })/>
            </button>
        </div>
    }
}

#[component]
fn Compare() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let slot = Memo::new(move |_| session.state.with(|s| s.live.slot));
    let flat = Memo::new(move |_| session.state.with(|s| s.cmp.flat));
    let matched = Memo::new(move |_| session.state.with(|s| s.cmp.matched));
    let slot_button = move |to: Slot| {
        let go = move |_| {
            if slot.get_untracked() != to {
                session.change(|s| s.set_slot(to));
            }
        };
        view! { <button data-s=to.name() class=move || lit(slot.get() == to) on:click=go>{to.name()}</button> }
    };
    let choose_b = move |e: Event| {
        let to = event_target_value(&e) == "flat";
        if to != flat.get_untracked() {
            session.change(|s| s.set_compare_flat(to));
            if to && slot.get_untracked() == Slot::B {
                overlay.toast("B is now your audio with the EQ off");
            }
        }
    };
    let copy = move |_| {
        session.change(|s| s.copy_slot()); // while B plays, its level depends on what A holds
        let from = slot.get_untracked();
        overlay.toast(format!("Copied {} to {}", from.name(), from.other().name()));
    };
    let gain = move || match slot.get() {
        Slot::A => "—".to_string(),
        Slot::B => {
            let g = session.levels.get().compare;
            format!("{}{} dB", if g >= 0.0 { "+" } else { "" }, to_fixed(g, 1))
        }
    };
    view! {
        <div class="grp wide">
            <span class="cap">"Compare"</span>
            <div class="seg" id="abSeg">{[Slot::A, Slot::B].map(slot_button).collect_view()}</div>
            <select id="cmpFlat" aria-label="What B is" prop:value=move || if flat.get() { "flat" } else { "slot" } on:change=choose_b>
                <option value="slot">"B: second EQ"</option>
                <option value="flat">"B: EQ off"</option>
            </select>
            <button class="btn" id="abCopy" title="Copy the current slot into the other one" on:click=copy>
                {move || format!("Copy to {}", slot.get().other().name())}
            </button>
            <button
                class=move || format!("key {}", lit(matched.get())) id="cmpMatch" aria-pressed=move || matched.get().to_string()
                title="Match the loudness of B to A, so the louder one doesn't win by default"
                on:click=move |_| session.change(|s| s.cmp.matched = !s.cmp.matched)
            >"Match level"</button>
            <span class="num-ro" id="cmpGain">{gain}</span>
            <button
                class="ibtn sm" id="matchMore" title="How loudness is matched" aria-haspopup="true"
                aria-expanded=move || overlay.menu_open("match").to_string()
                on:click=move |e| {
                    e.stop_propagation();
                    overlay.toggle_menu("match");
                }
            ><Icon name="caret"/></button>
            <MatchMenu/>
            <button class="btn" id="abxBtn" title="Blind test: can you actually hear your EQ? Loudness-matched, with a hidden random X." on:click=move |_| blind_test::open(session, overlay)>"Blind test"</button>
        </div>
    }
}

/// How loudness is matched between A and B.
#[component]
fn MatchMenu() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let offset = Memo::new(move |_| session.state.with(|s| s.cmp.offset));
    let set_offset = move |e: Event| {
        let v = event_target_value(&e).parse().unwrap_or(0.0);
        session.change(|s| s.cmp.offset = v);
        event_target::<web_sys::HtmlInputElement>(&e).set_value(&v.to_string());
    };
    view! {
        <div class="menu up" id="matchMenu" hidden=move || !overlay.menu_open("match") on:click=|e| e.stop_propagation()>
            <label class="mrow">
                <span>"Weighting"</span>
                <select
                    id="cmpWeight" prop:value=move || session.state.with(|s| s.cmp.weight.clone())
                    on:change=move |e| session.change(|s| s.cmp.weight = event_target_value(&e))
                >
                    <option value="K">"K-weighted"</option>
                    <option value="A">"A-weighted"</option>
                    <option value="none">"Unweighted"</option>
                </select>
            </label>
            <label
                class="mrow"
                title="The spectrum assumed for your music when matching loudness. IEC 60268-1 is the standard programme-simulation noise (shaped like typical music); pink noise has equal energy in every octave."
            >
                <span>"Music spectrum"</span>
                <select
                    id="cmpProg" prop:value=move || session.state.with(|s| s.cmp.prog.clone())
                    on:change=move |e| session.change(|s| s.cmp.prog = event_target_value(&e))
                >
                    <option value="iec">"IEC 60268-1 music"</option>
                    <option value="pink">"Pink noise"</option>
                </select>
            </label>
            <label class="mrow">
                <span>"Extra offset"</span>
                <span class="fld">
                    <input type="number" id="cmpOff" step="0.1" value="0" prop:value=move || offset.get().to_string() on:change=set_offset/>
                    <span class="u">"dB"</span>
                </span>
            </label>
        </div>
    }
}

#[component]
fn Volume() -> impl IntoView {
    let session = Session::get();
    let vol = Memo::new(move |_| session.state.with(|s| s.vol));
    view! {
        <div class="grp levels">
            <span class="cap">"Vol"</span>
            <input
                type="range" id="vol" class="cal" min="-30" max="0" step="0.5" value="0" aria-label="Volume"
                prop:value=move || vol.get().to_string()
                on:input=move |e| {
                    if let Ok(v) = event_target_value(&e).parse() {
                        session.change(|s| s.vol = v);
                    }
                }
                class:home=move || vol.get() == 0.0 title="Right-click to reset" on:dblclick=move |_| session.change(|s| s.vol = 0.0)
                on:contextmenu=crate::dom::instead(move || session.change(|s| s.vol = 0.0))
            />
            <span class="num-ro" id="volV">{move || to_fixed(vol.get(), 1) + " dB"}</span>
        </div>
    }
}

#[component]
fn Switches() -> impl IntoView {
    let session = Session::get();
    let mute = Memo::new(move |_| session.state.with(|s| s.mute));
    let bypass = Memo::new(move |_| session.state.with(|s| s.bypass));
    view! {
        <div class="grp end">
            <button
                class=move || format!("key big mute {}", lit(mute.get())) id="muteBtn" aria-pressed=move || mute.get().to_string()
                on:click=move |_| session.change(|s| s.mute = !s.mute)
            >{move || if mute.get() { "Muted" } else { "Mute" }}</button>
            <button
                class=move || format!("key big {}", lit(bypass.get())) id="bypassBtn" aria-pressed=move || bypass.get().to_string()
                on:click=move |_| session.change(|s| s.bypass = !s.bypass)
            >{move || if bypass.get() { "Bypassed" } else { "Bypass" }}</button>
        </div>
    }
}
