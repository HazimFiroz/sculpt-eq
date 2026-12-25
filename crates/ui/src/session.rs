//! The running session: the state behind the page, and what happens after every change (the EQ is written to Equalizer
//! APO, the session is saved). Components get it with `Session::get()`.

use crate::model::actions::Levels;
use crate::model::{history::History, presets::Presets, state::State};
use crate::{dom, store, tauri};
use leptos::leptos_dom::helpers::TimeoutHandle;
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use wasm_bindgen_futures::spawn_local;

const WRITE_DELAY: Duration = Duration::from_millis(100);
const SAVE_DELAY: Duration = Duration::from_millis(400);

/// Equalizer APO's config folder, as the desktop app sees it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ApoFolder {
    pub dir: String,
    pub file: String,
    pub exists: bool,
    pub writable: bool,
    /// `config.txt` includes our file.
    pub included: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Apo {
    pub folder: ApoFolder,
    /// The last write failed, and why.
    pub error: Option<String>,
}

#[derive(Clone, Copy)]
pub struct Session {
    pub state: RwSignal<State>,
    pub history: RwSignal<History>,
    pub presets: RwSignal<Presets>,
    pub apo: RwSignal<Apo>,
    pub levels: Memo<Levels>,
    write_timer: StoredValue<Option<TimeoutHandle>>,
    save_timer: StoredValue<Option<TimeoutHandle>>,
}

impl Session {
    /// Read the saved data and start writing and saving. Call once, inside the app's root component.
    pub fn start() -> Self {
        let state = RwSignal::new(State::from_saved(store::load("state").as_ref()));
        let session = Session {
            state,
            levels: Memo::new(move |_| state.with(State::levels)),
            history: RwSignal::new(History::default()),
            presets: RwSignal::new(store::load("presets").unwrap_or_default()),
            apo: RwSignal::new(Apo::default()),
            write_timer: StoredValue::new(None),
            save_timer: StoredValue::new(None),
        };
        provide_context(session);

        // save at once when the window hides or the app quits, instead of after the usual delay
        let _ = window_event_listener_untyped("visibilitychange", move |_| {
            if dom::document().hidden() {
                session.save_now();
            }
        });
        tauri::listen("before-quit", move |_| session.save_now());

        tauri::send("set_close_to_tray", json!({ "on": session.state.with_untracked(|s| s.close_to_tray) }));
        // the tray menu's ticks
        let tray = Memo::new(move |_| state.with(|s| (s.bypass, s.mute)));
        Effect::new(move |_| {
            let (bypass, mute) = tray.get();
            tauri::send("tray_state", json!({ "bypass": bypass, "mute": mute }));
        });
        session.changed();
        spawn_local(async move {
            session.refresh_apo().await;
            session.write_if_possible().await;
        });
        session
    }
    pub fn get() -> Self {
        expect_context()
    }

    /// Change something that undo doesn't cover.
    pub fn change(self, f: impl FnOnce(&mut State)) {
        self.state.update(|s| {
            f(s);
            s.settle();
        });
        self.changed();
    }
    /// Change the EQ or the volume, as one undo step.
    pub fn edit(self, f: impl FnOnce(&mut State)) {
        self.remember();
        self.change(f);
    }
    /// Start an undo step. A drag calls this once and then `change` for every movement.
    pub fn remember(self) {
        self.history.update(|h| self.state.with_untracked(|s| h.push(s)));
    }
    pub fn undo(self) {
        self.step(History::undo);
    }
    pub fn redo(self) {
        self.step(History::redo);
    }
    fn step(self, f: impl FnOnce(&mut History, &mut State) -> bool) {
        let done = self.history.try_update(|h| self.state.try_update(|s| f(h, s))).flatten();
        if done == Some(true) {
            self.changed();
        }
    }

    pub fn save_preset(self, name: &str) {
        self.presets.update(|all| self.state.update(|s| s.save_preset(all, name)));
        self.save_presets();
        self.changed();
    }
    /// Set one field of a stored preset.
    pub fn update_preset(self, name: &str, field: &str, value: Value) {
        self.presets.update(|all| {
            if let Some(p) = all.get_mut(name).and_then(Value::as_object_mut) {
                p.insert(field.into(), value);
            }
        });
        self.save_presets();
    }
    fn save_presets(self) {
        store::save("presets", &self.presets.with_untracked(|p| json!(p)));
    }
    /// True if the preset had different left and right EQs, so the left one is used for both.
    pub fn load_preset(self, name: &str) -> bool {
        let mut split = false;
        self.edit(|s| split = self.presets.with_untracked(|all| s.load_preset(all, name)));
        split
    }
    pub fn clear_preset(self) {
        self.edit(State::clear_preset);
    }

    fn changed(self) {
        restart(self.write_timer, WRITE_DELAY, move || spawn_local(self.write_now()));
        restart(self.save_timer, SAVE_DELAY, move || self.save_now());
    }
    /// Save the session without waiting.
    pub fn save_now(self) {
        stop(self.save_timer);
        store::save("state", &self.state.with_untracked(State::to_saved));
    }
    /// Write the EQ without waiting, for changes that should be heard at once.
    pub async fn write_now(self) {
        if !tauri::available() {
            return;
        }
        let text = self.state.with_untracked(State::file_text).text;
        let error = match tauri::invoke("apo_write", &json!({ "text": text })).await {
            Ok(r) if r["ok"] == true => None,
            Ok(r) => Some(r["error"].as_str().unwrap_or("unknown error").to_string()),
            Err(e) => Some(e),
        };
        self.apo.update(|a| a.error = error);
    }
    async fn write_if_possible(self) {
        if self.apo.with_untracked(|a| a.folder.exists && a.folder.writable) {
            self.write_now().await;
        }
    }
    /// Hear only one band's frequency region, or everything again.
    pub fn set_inspect(self, band: Option<usize>) {
        self.state.update(|s| s.live.inspect = band);
        spawn_local(self.write_now());
    }

    pub async fn choose_apo_folder(self) {
        let _ = tauri::invoke("apo_choose_dir", &json!({})).await;
        self.refresh_apo().await;
        self.write_if_possible().await;
    }
    /// Add our file to Equalizer APO's `config.txt`.
    pub async fn connect_apo(self) -> Result<(), String> {
        let r = tauri::invoke("apo_connect", &json!({})).await;
        self.refresh_apo().await;
        self.write_now().await;
        let r = r?;
        if r["ok"] == true { Ok(()) } else { Err(r["error"].as_str().unwrap_or("unknown error").into()) }
    }
    /// Take our file out of Equalizer APO's `config.txt`.
    pub async fn disconnect_apo(self) {
        let _ = tauri::invoke("apo_disconnect", &json!({})).await;
        self.refresh_apo().await;
    }
    pub async fn refresh_apo(self) {
        if let Ok(v) = tauri::invoke("apo_status", &json!({})).await {
            self.apo.update(|a| a.folder = serde_json::from_value(v).unwrap_or_default());
        }
    }
}

fn stop(timer: StoredValue<Option<TimeoutHandle>>) {
    if let Some(t) = timer.try_update_value(Option::take).flatten() {
        t.clear();
    }
}
pub fn restart(timer: StoredValue<Option<TimeoutHandle>>, after: Duration, f: impl FnOnce() + 'static) {
    stop(timer);
    timer.set_value(set_timeout_with_handle(f, after).ok());
}
