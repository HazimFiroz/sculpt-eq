//! Choosing, saving and updating presets, and the questions asked when one was made for another headphone.

use super::icon::Icon;
use crate::overlay::{cancel, choice, primary, Dialog, Overlay};
use crate::{session::Session, squig::Squig};
use leptos::{html, prelude::*};
use serde_json::{json, Value};
use wasm_bindgen_futures::spawn_local;

pub fn short_name(n: &str) -> String {
    if n.chars().count() > 28 {
        n.chars().take(27).chain(['…']).collect()
    } else {
        n.into()
    }
}
/// The preset's name and the headphone it was made for.
fn list_text(name: &str, p: &Value) -> String {
    match p["for"]["names"][0].as_str() {
        Some(h) => format!("{name} — {}", h.chars().take(28).collect::<String>()),
        None => name.into(),
    }
}

#[component]
pub fn PresetPicker() -> impl IntoView {
    let (session, overlay, squig) = (Session::get(), Overlay::get(), Squig::get());
    let list = NodeRef::<html::Select>::new();
    let current = Memo::new(move |_| session.state.with(|s| s.preset.clone()));
    let changed = Memo::new(move |_| session.presets.with(|all| session.state.with(|s| s.preset_changed(all))));
    let mismatch = Memo::new(move |_| {
        session.presets.with(|all| session.state.with(|s| s.preset_mismatch(all.get(&s.preset)?)))
            .map(|m| format!("This preset was made for {}, but {} is loaded", m.made_for.join(", "), m.shown.join(", ")))
    });
    let names = Memo::new(move |_| session.presets.with(|all| all.iter().map(|(k, p)| (k.clone(), list_text(k, p))).collect::<Vec<_>>()));
    let option = move |(name, text): (String, String)| {
        let value = name.clone();
        view! { <option value=value prop:selected=move || current.with(|c| *c == name)>{text}</option> }
    };
    let choose = move |e| {
        let name = event_target_value(&e);
        spawn_local(async move {
            pick(session, overlay, squig, name).await;
            // the list already shows the new choice; after Cancel it has to go back
            if let Some(l) = list.get_untracked() {
                current.with_untracked(|c| l.set_value(c));
            }
        });
    };
    let save_as = move || {
        spawn_local(async move {
            let dialog = Dialog {
                title: "Save as a new preset".into(),
                body: ViewFn::default(),
                buttons: vec![cancel("Cancel"), primary("Save", "save")],
                input: Some(String::new()),
                ..Dialog::default()
            };
            if let Some(name) = overlay.ask(dialog).await.filter(|n| !n.is_empty()) {
                session.save_preset(&name);
                overlay.toast("Preset saved");
            }
        });
    };
    let save = move |_| match current.get_untracked() {
        name if name.is_empty() => save_as(),
        name => {
            session.save_preset(&name);
            overlay.toast(format!("Saved {name}"));
        }
    };
    let save_title = move || match (current.get(), changed.get()) {
        (name, _) if name.is_empty() => "Save this EQ as a preset".to_string(),
        (name, true) => format!("Save the changes to {name}"),
        _ => "No unsaved changes".into(),
    };
    let shown = |on: bool| if on { "display: inline-block;" } else { "display: none;" };
    view! {
        <div class="pill">
            <select id="presetSel" aria-label="Preset" node_ref=list on:change=choose>
                {option((String::new(), "Unsaved EQ".into()))}
                {move || names.get().into_iter().map(option).collect_view()}
            </select>
            <i class="dirty" id="dirty" title="Unsaved changes" style=move || shown(changed.get())></i>
            <i
                class="pwarn" id="presetWarn" style=move || shown(mismatch.with(Option::is_some)) title=move || mismatch.get()
                role="img" aria-label="Preset made for a different headphone"
            >
                <Icon name="warn"/>
            </i>
            <button
                id="presetUpdate" class="plain" title=save_title on:click=save
                disabled=move || !current.with(String::is_empty) && !changed.get()
            >"Save"</button>
            <button id="presetSave" class="plain" on:click=move |_| save_as()>"Save as…"</button>
        </div>
    }
}

/// Load a preset, after asking when it may not suit the headphone on screen. Does nothing if the user cancels.
async fn pick(session: Session, overlay: Overlay, squig: Squig, name: String) {
    if name.is_empty() {
        session.clear_preset();
        overlay.toast("EQ cleared. Ctrl+Z brings it back.");
        return;
    }
    let Some(p) = session.presets.with_untracked(|all| all.get(&name).cloned()) else { return };
    let (shown, mismatch) = session.state.with_untracked(|s| (s.headphones_shown(), s.preset_mismatch(&p)));
    let can_download = p["for"]["curves"].as_array().is_some_and(|c| !c.is_empty());
    let loaded = session.state.with_untracked(|s| s.has_headphone_of(&p));
    let (mut download, mut anyway) = (false, false);
    let title = name.clone();
    if !p["for"].is_object() && p["generic"] != true && !shown.is_empty() {
        // saved before presets remembered their headphone
        let (first, all) = (short_name(&shown[0]), shown.join(", "));
        let body = move || view! {
            <p>
                <b>{title.clone()}</b>" was saved before presets recorded their headphone, so I can't tell whether it suits "
                <b>{all.clone()}</b>". An EQ fitted to one headphone usually doesn't suit another."
            </p>
            <p>"Tell me once and I'll remember."</p>
        };
        let buttons = vec![
            cancel("Cancel"), choice("Apply once", "once"), choice("Works with any headphone", "any"),
            primary(format!("It's for {first}"), "this"),
        ];
        let Some(answer) = overlay.ask(Dialog { title: "Which headphone is this preset for?".into(), body: body.into(), buttons, ..Dialog::default() }).await else { return };
        match answer.as_str() {
            "this" => {
                let made_for = session.state.with_untracked(|s| s.made_for());
                session.update_preset(&name, "for", json!({ "names": made_for["names"], "src": made_for["src"] }));
            }
            "any" => session.update_preset(&name, "generic", json!(true)),
            _ => {}
        }
    } else if let Some(m) = mismatch.filter(|_| !loaded) {
        let first = m.made_for[0].clone();
        let mut buttons = vec![cancel("Cancel"), choice("Apply anyway", "apply")];
        if can_download {
            buttons.push(primary(format!("Load {} and apply", short_name(&first)), "load"));
        }
        let (made_for, now) = (m.made_for.join(", "), m.shown.join(", "));
        let mut advice = "An EQ fitted to one headphone usually doesn't suit another, so it may be wrong here.".to_string();
        if can_download {
            advice += &format!(" I can load {first} first.");
        }
        let body = move || view! {
            <p><b>{title.clone()}</b>" was made for "<b>{made_for.clone()}</b>", but you have "<b>{now.clone()}</b>" loaded."</p>
            <p>{advice.clone()}</p>
        };
        let Some(answer) = overlay.ask(Dialog { title: "Different headphone".into(), body: body.into(), buttons, ..Dialog::default() }).await else { return };
        download = answer == "load";
        anyway = !download;
    } else if can_download && shown.is_empty() && !loaded {
        download = true; // the preset brings its headphone with it
    }
    if download && !squig.load_headphone(&p).await {
        overlay.toast("Could not download that headphone, so I applied the EQ without it");
    }
    if session.load_preset(&name) {
        overlay.toast("Left and right had different EQs, so the left one is used for both. Ctrl+Z undoes it.");
    }
    if anyway {
        return;
    }
    let mut hidden = Vec::new();
    session.change(|s| hidden = s.show_headphone_of(&p));
    if !hidden.is_empty() {
        overlay.toast(format!("{} hidden: this preset is for another headphone. Click a name on the graph to show it.", hidden.join(", ")));
    }
    squig.follow_preset(&name, &p).await;
}
