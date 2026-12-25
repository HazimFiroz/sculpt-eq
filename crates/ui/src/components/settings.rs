//! The settings window.

use super::tabs::Check;
use crate::model::{js::to_fixed, state::State};
use crate::overlay::{cancel, primary, Dialog, Overlay};
use crate::{session::Session, store, tauri, theme::{Theme, ACCENTS}, updates::Updates};
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen_futures::spawn_local;

pub fn open(session: Session, overlay: Overlay, theme: Theme, updates: Updates) {
    let body = move || view! { <Settings session overlay theme updates/> };
    let dialog = Dialog { title: "Settings".into(), body: body.into(), buttons: vec![primary("Close", "close")], wide: true, ..Dialog::default() };
    spawn_local(async move {
        overlay.ask(dialog).await;
    });
}

#[component]
fn Settings(session: Session, overlay: Overlay, theme: Theme, updates: Updates) -> impl IntoView {
    let is = move |f: fn(&State) -> bool| Memo::new(move |_| session.state.with(f));
    let version = RwSignal::new("…".to_string());
    spawn_local(async move {
        let v = tauri::invoke("app_version", &json!({})).await;
        version.set(format!("v{}", v.as_ref().ok().and_then(|v| v.as_str()).unwrap_or("dev")));
    });
    let themes = [("dark", "Dark"), ("light", "Light"), ("system", "System")].map(|(key, name)| {
        view! { <button data-v=key class:on=move || session.state.with(|s| s.theme == key) on:click=move |_| session.change(|s| s.theme = key.into())>{name}</button> }
    });
    let swatches = ACCENTS.map(|(key, name)| {
        let style = move || theme.swatch(key);
        view! {
            <button class="sw" class:on=move || session.state.with(|s| s.accent == key) data-a=key title=name style=style on:click=move |_| session.change(|s| s.accent = key.into())>
                {(key == "system").then(|| view! { <i>"W"</i> })}
            </button>
        }
    });
    let zoom = Memo::new(move |_| session.state.with(|s| if s.zoom == 0.0 { 1.0 } else { s.zoom }.to_string()));
    let thickness = Memo::new(move |_| session.state.with(|s| if s.line_width == 0.0 { 1.0 } else { s.line_width }));
    let set_tray = move |on: bool| {
        session.change(|s| {
            s.close_to_tray = on;
            s.tray_notice_shown = true;
        });
        tauri::send("set_close_to_tray", json!({ "on": on }));
    };

    let change_folder = move |_| {
        spawn_local(async move {
            session.choose_apo_folder().await;
            overlay.toast("Config folder updated");
        })
    };
    let disconnect = move |_| {
        spawn_local(async move {
            let body = || view! { <p>"Your EQ stops applying to all audio straight away. Your bands stay here, and Reconnect turns them back on."</p> };
            let buttons = vec![cancel("Cancel"), primary("Disconnect", "disconnect")];
            if overlay.ask(Dialog { title: "Disconnect from Equalizer APO?".into(), body: body.into(), buttons, ..Dialog::default() }).await.is_some() {
                session.disconnect_apo().await;
                overlay.toast("Disconnected. Your EQ is no longer applied");
            }
        })
    };
    let reconnect = move |_| {
        spawn_local(async move {
            overlay.toast(session.connect_apo().await.err().unwrap_or("Connected".into()));
        })
    };
    let reset = move |_| {
        spawn_local(async move {
            let body = || view! {
                <p>"This clears your settings, presets, loaded curves and the current EQ, then restarts the interface. Your Equalizer APO config file is left as it is."</p>
            };
            let buttons = vec![cancel("Cancel"), primary("Reset", "reset")];
            if overlay.ask(Dialog { title: "Reset everything?".into(), body: body.into(), buttons, ..Dialog::default() }).await.is_some() {
                if let Err(e) = store::reset().await {
                    overlay.toast(format!("Could not reset: {e}"));
                }
            }
        })
    };
    view! {
        <div class="set">
            <h4>"Appearance"</h4>
            <div class="srow"><label>"Theme"</label><div class="seg" id="stTheme">{themes}</div></div>
            <p class="note" style="margin: -2px 0px 6px;">
                "System follows your Windows light/dark setting. The swatch marked W follows your Windows accent colour (Settings → Personalization → Colors)."
            </p>
            <div class="srow"><label>"Accent colour"</label><div class="sws" id="stSw">{swatches}</div></div>
            <div class="srow">
                <label>"Interface size"</label>
                <select id="stZoom" prop:value=move || zoom.get() on:change=move |e| session.change(|s| s.zoom = event_target_value(&e).parse().unwrap_or(1.0))>
                    <option value="0.85">"85%"</option>
                    <option value="1">"100%"</option>
                    <option value="1.15">"115%"</option>
                    <option value="1.3">"130%"</option>
                    <option value="1.5">"150%"</option>
                </select>
            </div>
            <div class="srow">
                <label>"Curve thickness"</label>
                <input
                    type="range" id="stLine" min="0.5" max="3" step="0.1" prop:value=move || thickness.get().to_string()
                    class:home=move || thickness.get() == 1.0 title="Right-click to reset"
                    on:input=move |e| session.change(|s| s.line_width = event_target_value(&e).parse().unwrap_or(1.0))
                    on:contextmenu=crate::dom::instead(move || session.change(|s| s.line_width = 1.0))
                />
                <b id="stLineV" class="num-ro">{move || to_fixed(thickness.get(), 1)}"×"</b>
            </div>
            <Check id="stLabels" on=is(|s| s.labels) set=move |v| session.change(|s| s.labels = v) text="Show curve labels on the graph"/>
            <h4>"Behaviour"</h4>
            <Check
                id="stIndep" on=is(|s| s.match_opt.indep) set=move |v| session.change(|s| s.match_opt.indep = v)
                text="Auto-EQ corrects left and right separately (off = one linked EQ)"
            />
            <Check id="stAhr" on=is(|s| s.ahr_export) set=move |v| session.change(|s| s.ahr_export = v) text="Include automatic headroom (AHR) in exported presets"/>
            <Check id="stTray" on=is(|s| s.close_to_tray) set=set_tray text="Closing the window keeps Sculpt EQ running in the tray (your EQ stays on either way)"/>
            <h4>"Equalizer APO"</h4>
            <p class="note">
                "Config folder: "
                <code>{move || session.apo.with(|a| if a.folder.dir.is_empty() { "?".into() } else { a.folder.dir.clone() })}</code>
                <br/>
                "Output file: "
                <code>{move || session.apo.with(|a| a.folder.file.clone())}</code>
                <br/>
                "Sculpt EQ writes its own file and includes it from "
                <code>"config.txt"</code>
                ", the way Peace does. The EQ keeps running after you close this app."
            </p>
            <div class="frow">
                <button id="stDir" on:click=change_folder>"Change folder…"</button>
                <button id="stDisc" on:click=disconnect>"Disconnect"</button>
                <button id="stConn" on:click=reconnect>"Reconnect"</button>
            </div>
            <h4>"Shortcuts"</h4>
            <p class="note">
                "Ctrl+Z and Ctrl+Y undo and redo · Delete removes the selected bands · Shift-click or drag a box to select several · Shift while dragging is fine · mouse wheel over a band changes its width (Q) · Ctrl+wheel zooms the graph vertically · with the graph focused: arrows move the selected band, [ and ] change its width, comma and full stop pick the previous or next band · Inspect in the band editor solos one band."
            </p>
            <h4>"Data"</h4>
            <div class="frow"><button id="stReset" on:click=reset>"Reset all settings and saved data…"</button></div>
            <h4>"About"</h4>
            <p class="note">"Sculpt EQ " <b id="stVer">{version}</b> " · MIT licence · github.com/HazimFiroz/sculpt-eq"</p>
            <div class="frow"><button id="stUpd" on:click=move |_| updates.check(true)>"Check for updates"</button></div>
        </div>
    }
}
