//! The connection to Equalizer APO: its state in the header, and the dialogs that fix or test it.

use crate::overlay::{cancel, primary, Dialog, Overlay};
use crate::session::{Apo, Session};
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen_futures::spawn_local;

/// The lamp's colour and the chip's text.
fn state(a: &Apo, bypass: bool, mute: bool, inspecting: bool) -> (&'static str, &'static str) {
    let f = &a.folder;
    match () {
        _ if !f.exists => ("bad", "APO not found · set up"),
        _ if !f.writable => ("bad", "No permission · fix"),
        _ if !f.included => ("warn", "Not connected · connect"),
        _ if a.error.is_some() => ("bad", "Write failed · details"),
        _ if bypass => ("ok", "Live · bypassed"),
        _ if mute => ("ok", "Live · muted"),
        _ if inspecting => ("ok", "Live · inspecting"),
        _ => ("ok", "Live"),
    }
}

#[component]
pub fn ApoChip() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let now = Memo::new(move |_| session.apo.with(|a| session.state.with(|s| state(a, s.bypass, s.mute, s.live.inspect.is_some()))));
    view! {
        <button class="chip" id="apoChip" title="Equalizer APO connection" on:click=move |_| spawn_local(open(session, overlay))>
            <i class=move || format!("led {}", now.get().0) id="apoLed"></i>
            <span id="apoText">{move || now.get().1}</span>
        </button>
    }
}

async fn open(session: Session, overlay: Overlay) {
    let Apo { folder, error } = session.apo.get_untracked();
    let dialog = |title: &str, body: ViewFn, buttons| Dialog { title: title.into(), body, buttons, ..Dialog::default() };
    let ok = || vec![primary("OK", "ok")];
    if let (true, Some(error)) = (folder.exists, error) {
        let file = folder.file;
        let body = move || view! {
            <p>"Sculpt EQ couldn't write "<code>{file.clone()}</code>":"</p>
            <p><code>{error.clone()}</code></p>
            <p>"Check that Equalizer APO's config folder still exists and that your Windows user can modify it. Your EQ is kept here and is written again on the next change."</p>
        };
        overlay.ask(dialog("Writing the EQ failed", body.into(), ok())).await;
    } else if !folder.exists {
        let dir = folder.dir;
        let body = move || view! {
            <p>"Sculpt EQ looked in "<code>{dir.clone()}</code>"."</p>
            <p>
                "Install Equalizer APO from "<code>"sourceforge.net/projects/equalizerapo"</code>
                " and tick your playback device in its Configurator, or choose its "<code>"config"</code>" folder if it is installed somewhere else."
            </p>
        };
        if overlay.ask(dialog("Equalizer APO not found", body.into(), vec![cancel("Cancel"), primary("Choose folder…", "choose")])).await.is_some() {
            session.choose_apo_folder().await;
        }
    } else if !folder.writable {
        let dir = folder.dir;
        let body = move || view! {
            <p>"Sculpt EQ can't write to "<code>{dir.clone()}</code>"."</p>
            <p>"Give your Windows user \"Modify\" rights on that folder, then restart the app."</p>
        };
        overlay.ask(dialog("No write permission", body.into(), ok())).await;
    } else if folder.included {
        let body = || view! {
            <p>
                "Play some music, then press "<b>"Start test"</b>
                ". If Equalizer APO is processing your audio, the volume will drop sharply for 3 seconds and then come back."
            </p>
            <p>
                "If nothing changes, the config is being written correctly but Windows is not sending your audio through Equalizer APO. Common causes: the app is playing in exclusive mode / ASIO, the Windows device you listen on is not ticked in Equalizer APO’s Configurator, or the audio service needs a restart (or a reboot after installing)."
            </p>
        };
        if overlay.ask(dialog("Test the connection", body.into(), vec![cancel("Close"), primary("Start test", "test")])).await.is_some() {
            session.state.update(|s| s.live.connection_test = true);
            session.write_now().await;
            overlay.toast("Test running — the volume should drop for 3 seconds");
            let stop = move || {
                session.state.update(|s| s.live.connection_test = false);
                spawn_local(session.write_now());
            };
            set_timeout(stop, Duration::from_secs(3));
        }
    } else {
        let body = || view! {
            <p>"This adds one line to "<code>"config.txt"</code>":"</p>
            <p><code>"Include: sculpt-eq.txt"</code></p>
            <p>
                "A backup is saved as "<code>"config.txt.sculpt-backup"</code>
                ". Existing includes (e.g. Peace) are kept — but if they apply their own EQ, both stack."
            </p>
        };
        if overlay.ask(dialog("Connect to Equalizer APO", body.into(), vec![cancel("Cancel"), primary("Connect", "connect")])).await.is_some() {
            if let Err(e) = session.connect_apo().await {
                overlay.toast(e);
            }
        }
    }
}
