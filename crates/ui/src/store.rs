//! Where the session, the presets and the last squig.link address are kept: JSON files written by the desktop app, or
//! `localStorage` when the page is open in a plain browser.

use crate::{dom, tauri};
use js_sys::{Reflect, JSON};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::cell::Cell;
use wasm_bindgen_futures::spawn_local;

/// The desktop app's start-up copy comes back with every reload, so after a reset it is ignored until the app restarts.
const WAS_RESET: &str = "sculpt.reset";

thread_local! {
    /// Nothing may save the old session again between the reset and the reload.
    static RESETTING: Cell<bool> = const { Cell::new(false) };
}

/// Forget the settings, the presets and the session, and start the page again.
pub async fn reset() -> Result<(), String> {
    RESETTING.set(true);
    let done = if tauri::available() {
        tauri::invoke("store_clear", &json!({})).await.map(|_| {
            if let Ok(Some(s)) = dom::window().session_storage() {
                let _ = s.set_item(WAS_RESET, "1");
            }
        })
    } else {
        if let Ok(Some(local)) = dom::window().local_storage() {
            let _ = local.clear();
        }
        Ok(())
    };
    match &done {
        Ok(()) => {
            let _ = dom::window().location().reload();
        }
        Err(_) => RESETTING.set(false),
    }
    done
}
fn was_reset() -> bool {
    dom::window().session_storage().ok().flatten().is_some_and(|s| matches!(s.get_item(WAS_RESET), Ok(Some(_))))
}

/// What was saved under `key`: `state`, `presets` or `squig`. The desktop app puts it on the page before the page starts.
/// Read straight into `T`, so presets keep their order.
pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    let text = match Reflect::get(&dom::window(), &"__SCULPT_STORE__".into()).ok().filter(|v| v.is_object()) {
        Some(_) if was_reset() => return None,
        Some(data) => JSON::stringify(&Reflect::get(&data, &key.into()).ok()?).ok()?.as_string()?,
        None => dom::window().local_storage().ok()??.get_item(&format!("sculpt.{key}")).ok()??,
    };
    serde_json::from_str(&text).ok()
}

pub fn save(key: &'static str, value: &Value) {
    if RESETTING.get() {
        return;
    }
    if tauri::available() {
        let sent = tauri::invoke("store_set", &json!({ "key": key, "value": value }));
        spawn_local(async move {
            if let Err(e) = sent.await {
                leptos::logging::error!("could not save {key}: {e}");
            }
        });
    } else if let Ok(Some(local)) = dom::window().local_storage() {
        let _ = local.set_item(&format!("sculpt.{key}"), &value.to_string());
    }
}
