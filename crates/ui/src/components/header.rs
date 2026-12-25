use super::{apo_chip::ApoChip, icon::Icon, num_field::NumField, preset_picker::{short_name, PresetPicker}, settings};
use crate::model::js::{parse_num, to_fixed};
use crate::{files::auto_eq, overlay::{choice, primary, Dialog, Overlay}, session::Session, squig::Squig, tauri, theme::Theme, updates::{UpdateChip, Updates}};
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn Header() -> impl IntoView {
    let (session, overlay, theme, updates) = (Session::get(), Overlay::get(), Theme::get(), Updates::get());
    view! {
        <header class="top" data-tauri-drag-region="">
            <div class="brand" data-tauri-drag-region="">
                <svg width="22" height="18" viewBox="0 0 26 22" aria-hidden="true">
                    <path d="M1 12C6 2 9 2 13 11S20 20 25 8" fill="none" stroke="currentColor" stroke-width="2.4"></path>
                </svg>
                <span>"Sculpt EQ"</span>
            </div>
            <ApoChip/>
            <UpdateChip/>
            <PresetPicker/>
            <Preamp/>
            <InspectBadge/>
            <span class="grow drag" data-tauri-drag-region=""></span>
            <NextStep/>
            <ThemeButton/>
            <button class="plain" id="settingsBtn" title="Appearance, behaviour and Equalizer APO settings" on:click=move |_| settings::open(session, overlay, theme, updates)>
                <Icon name="gear"/>
                <span>"Settings"</span>
            </button>
            <WindowButtons/>
        </header>
    }
}

/// The output gain before the EQ: the user's own, or Auto's.
#[component]
fn Preamp() -> impl IntoView {
    let session = Session::get();
    let preamp = Memo::new(move |_| session.levels.get().preamp);
    let auto = Memo::new(move |_| session.state.with(|s| s.auto_pre));
    let typed = move |t: String| {
        if let Some(v) = parse_num(&t) {
            session.edit(|s| s.set_preamp(((v * 10.0 + 0.5).floor() / 10.0).clamp(-60.0, 20.0)));
        }
    };
    view! {
        <div class="pre" title="Output gain applied before the EQ. Drag to set your own; Auto lowers it by the peak boost so the EQ can't clip.">
            <span class="cap">"Preamp"</span>
            <input
                type="range" id="preSl" class="cal" min="-30" max="12" step="0.1" value="0" aria-label="Preamp"
                prop:value=move || preamp.get().to_string() class:home=move || auto.get()
                title="Right-click to go back to Auto" on:contextmenu=crate::dom::instead(move || if !auto.get_untracked() { session.edit(|s| s.toggle_auto()) })
                on:pointerdown=move |_| session.remember()
                on:input=move |e| {
                    if let Ok(v) = event_target_value(&e).parse() {
                        session.change(|s| s.set_preamp(v));
                    }
                }
            />
            <NumField id="preN" label="Preamp in dB" unit="dB" text=Signal::derive(move || to_fixed(preamp.get(), 1)) commit=typed/>
            <button
                class=move || if auto.get() { "key on" } else { "key" } id="autoBtn" title="Auto: set the preamp from the EQ's peak boost"
                aria-pressed=move || auto.get().to_string() on:click=move |_| session.edit(|s| s.toggle_auto())
            >"Auto"</button>
        </div>
    }
}

#[component]
fn InspectBadge() -> impl IntoView {
    let session = Session::get();
    let band = Memo::new(move |_| session.state.with(|s| s.live.inspect));
    view! {
        <span
            class=move || if band.get().is_some() { "badge show" } else { "badge" } id="inspectBadge" title="Click to stop inspecting"
            on:click=move |_| if band.get_untracked().is_some() { session.set_inspect(None) }
        >
            {move || band.get().map_or("Inspecting".into(), |i| format!("Inspecting band {}", i + 1))}
        </span>
    }
}

/// The red key always names the next step towards an EQ.
#[component]
fn NextStep() -> impl IntoView {
    let (session, overlay, squig) = (Session::get(), Overlay::get(), Squig::get());
    let step = Memo::new(move |_| {
        session.state.with(|s| match &s.target {
            _ if !s.meas.iter().any(|m| m.on) => ("Pick a headphone".to_string(), "Browse squig.link for your headphone".to_string()),
            None => ("Pick a target".into(), "Choose what to aim for in the Curves tab".into()),
            Some(t) => (
                format!("Auto-EQ to {}", short_name(&t.name)),
                format!("Fit filters that bring your headphone closer to {} (strength and options are in the Curves tab)", t.name),
            ),
        })
    });
    let go = move |_| match session.state.with_untracked(|s| (s.meas.iter().any(|m| m.on), s.target.is_some())) {
        (false, _) => squig.open(),
        (true, false) => {
            session.change(|s| s.tab = "meas".into());
            overlay.toast("Pick a target in the Curves tab, or import one");
        }
        (true, true) => auto_eq(session, overlay),
    };
    view! { <button class="redkey" id="autoEqBtn" title=move || step.get().1 on:click=go>{move || step.get().0}</button> }
}

#[component]
fn ThemeButton() -> impl IntoView {
    let (session, light) = (Session::get(), Theme::get().light);
    let switch = move |_| {
        let to = if light.get_untracked() { "dark" } else { "light" };
        session.change(|s| s.theme = to.into());
    };
    view! {
        <button class="ibtn" id="themeBtn" title="Light or dark" on:click=switch>
            <Icon name=Signal::derive(move || if light.get() { "sun" } else { "moon" })/>
        </button>
    }
}

/// Minimise, maximise and close: the window has no system title bar.
#[component]
fn WindowButtons() -> impl IntoView {
    let (session, overlay) = (Session::get(), Overlay::get());
    let (maximised, set_maximised) = signal(false);
    tauri::watch_maximised(move |m| set_maximised.set(m));
    view! {
        <div class="wctl">
            <button id="wMin" title="Minimise" on:click=|_| tauri::minimise()><Icon name="min"/></button>
            <button id="wMax" title=move || if maximised.get() { "Restore" } else { "Maximise" } on:click=|_| tauri::toggle_maximise()>
                <Icon name=Signal::derive(move || if maximised.get() { "restore" } else { "max" })/>
            </button>
            <button id="wClose" class="x" title="Close" on:click=move |_| spawn_local(close(session, overlay))><Icon name="x"/></button>
        </div>
    }
}

/// The first time, explain that closing only hides the window in the tray.
async fn close(session: Session, overlay: Overlay) {
    if session.state.with_untracked(|s| s.close_to_tray && !s.tray_notice_shown) {
        let body = || view! {
            <p>
                "Closing the window hides Sculpt EQ to the system tray (by the clock). Click the tray icon to bring it back, or right-click it and choose "
                <b>"Quit"</b>
                "."
            </p>
            <p>"Your EQ stays on either way: Equalizer APO applies it, even when Sculpt EQ is not running. You can change what closing does in Settings."</p>
        };
        let buttons = vec![choice("Quit instead", "quit"), primary("OK", "ok")];
        let Some(answer) = overlay.ask(Dialog { title: "Sculpt EQ keeps running in the tray".into(), body: body.into(), buttons, ..Dialog::default() }).await else { return };
        let stay = answer == "ok";
        session.change(|s| {
            s.tray_notice_shown = true;
            s.close_to_tray = stay;
        });
        if !stay {
            let _ = tauri::invoke("set_close_to_tray", &json!({ "on": false })).await;
        }
    }
    session.save_now();
    tauri::close();
}
