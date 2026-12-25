use super::Check;
use crate::model::state::{Convolution, Ir};
use crate::overlay::Overlay;
use crate::{session::Session, tauri};
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen_futures::spawn_local;

/// The impulse response played before the EQ, and a word on headroom.
#[component]
pub fn Chain() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let conv = Memo::new(move |_| session.state.with(|s| s.conv.clone()));
    let info = Memo::new(move |_| session.state.with(|s| s.live.ir.as_ref().map(|i| i.info.clone()).unwrap_or_default()));
    let loaded = Memo::new(move |_| conv.with(|c| !c.path.is_empty()));
    let load = move |_| {
        spawn_local(async move {
            match tauri::invoke("ir_load", &json!({})).await {
                Ok(v) if v.is_null() => {}
                Ok(v) => {
                    let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                    session.change(|s| {
                        s.conv = Convolution { path: text("path"), name: text("name"), on: true, swap: s.conv.swap };
                        s.live.ir = serde_json::from_value(v.clone()).ok();
                    });
                    overlay.toast("Impulse response loaded");
                }
                Err(e) => overlay.toast(format!("Could not read WAV: {e}")),
            }
        });
    };
    let remove = move |_| {
        session.change(|s| {
            (s.conv.path, s.conv.name) = Default::default();
            s.live.ir = None;
        })
    };
    view! {
        <h4>"Convolution " <i>"FIR / impulse response"</i></h4>
        <div class="frow">
            <button id="cvLoad" class="pri" on:click=load>{move || if loaded.get() { "Replace WAV…" } else { "Load WAV…" }}</button>
            {move || loaded.get().then(|| view! { <button id="cvX" on:click=remove>"Remove"</button> })}
        </div>
        {move || if loaded.get() {
            view! {
                <p class="note">
                    <b>{move || conv.get().name}</b>
                    {move || Some(info.get()).filter(|i| !i.is_empty()).map(|i| view! { <br/>{i} })}
                </p>
                <Check id="cvOn" on=Signal::derive(move || conv.get().on) set=move |v| session.change(|s| s.conv.on = v) text="Convolution on"/>
                <Check id="cvSwap" on=Signal::derive(move || conv.get().swap) set=move |v| session.change(|s| s.conv.swap = v) text="Swap left / right"/>
            }.into_any()
        } else {
            view! {
                <p class="note">
                    "Load a mono or stereo WAV impulse response (e.g. a room-correction or headphone filter). Its sample rate must match your playback device in Windows, or Equalizer APO ignores it."
                </p>
            }.into_any()
        }}
        <p class="note">"The impulse response is drawn as a dashed line on the graph. The parametric EQ runs alongside it."</p>
        <h4>"Headroom"</h4>
        <p class="note">
            <b>"Auto"</b>
            ", next to Preamp at the top, lowers the preamp by the largest boost across the active filters, tilt, contrast and crossfeed, so nothing clips. Turn it off to set the preamp yourself."
        </p>
    }
}

/// Only the impulse response's path is saved, so read the file again after a restart.
pub fn reload_impulse_response(session: Session) {
    let path = session.state.with_untracked(|s| s.conv.path.clone());
    if path.is_empty() || !tauri::available() {
        return;
    }
    spawn_local(async move {
        let ir = match tauri::invoke("ir_reload", &json!({ "path": path })).await {
            Ok(v) => serde_json::from_value(v).unwrap_or_default(),
            Err(_) => Ir { info: "The WAV file could not be read. Load it again.".into(), resp: Vec::new() },
        };
        session.change(|s| s.live.ir = Some(ir));
    });
}
