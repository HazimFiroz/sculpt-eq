//! Calls into the desktop app through `window.__TAURI__` (`withGlobalTauri` is on): its commands (`src-tauri/src/main.rs`)
//! and events, and the window buttons, because the window has no system title bar.

use crate::dom;
use std::future::Future;
use js_sys::{Function, Promise, Reflect, JSON};
use serde_json::Value;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    fn invoke_js(cmd: &str, args: &JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen)]
    fn listen_js(event: &str, f: &Function) -> Promise;

    type Webview;
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "webview"], js_name = getCurrentWebview)]
    fn current_webview() -> Webview;
    #[wasm_bindgen(method, js_name = setZoom)]
    fn set_webview_zoom(this: &Webview, factor: f64) -> Promise;

    /// The current Tauri window.
    pub type AppWindow;
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "window"], js_name = getCurrentWindow)]
    fn current_window() -> AppWindow;
    #[wasm_bindgen(method)]
    fn minimize(this: &AppWindow) -> Promise;
    #[wasm_bindgen(method, js_name = toggleMaximize)]
    fn toggle_maximize(this: &AppWindow) -> Promise;
    #[wasm_bindgen(method, js_name = isMaximized)]
    fn is_maximized(this: &AppWindow) -> Promise;
    #[wasm_bindgen(method)]
    fn close(this: &AppWindow) -> Promise;
    #[wasm_bindgen(method, js_name = onResized)]
    fn on_resized(this: &AppWindow, f: &Function) -> Promise;
}

/// False when the page is open in a plain browser.
pub fn available() -> bool {
    Reflect::get(&dom::window(), &"__TAURI__".into()).is_ok_and(|t| t.is_object())
}

/// Run one of the app's commands. Fails when the command does, and always in a plain browser. The command is sent at
/// once, not when the result is first awaited: a last save must be on its way before the window closes.
pub fn invoke(cmd: &str, args: &Value) -> impl Future<Output = Result<Value, String>> + 'static {
    let text = |v: &JsValue| v.as_string().or_else(|| JSON::stringify(v).ok()?.as_string()).unwrap_or_default();
    let sent = match JSON::parse(&args.to_string()) {
        _ if !available() => Err("Not running inside the desktop app".into()),
        Ok(args) => Ok(invoke_js(cmd, &args)),
        Err(e) => Err(text(&e)),
    };
    async move {
        let out = JsFuture::from(sent?).await.map_err(|e| text(&e))?;
        // a command without a result gives `undefined`, which has no JSON
        Ok(JSON::stringify(&out).ok().and_then(|s| serde_json::from_str(&s.as_string()?).ok()).unwrap_or_default())
    }
}
/// Run a command whose result doesn't matter.
pub fn send(cmd: &'static str, args: Value) {
    if available() {
        let sent = invoke(cmd, &args);
        spawn_local(async move {
            if let Err(e) = sent.await {
                leptos::logging::error!("{cmd} failed: {e}");
            }
        });
    }
}
/// Call `f` with the payload whenever the app sends `event`, for as long as the page lives.
pub fn listen(event: &str, f: impl Fn(Value) + 'static) {
    if available() {
        let cb = Closure::<dyn Fn(JsValue)>::new(move |e: JsValue| {
            let payload = Reflect::get(&e, &"payload".into()).ok().and_then(|p| JSON::stringify(&p).ok()?.as_string());
            f(payload.and_then(|p| serde_json::from_str(&p).ok()).unwrap_or_default());
        });
        run(listen_js(event, cb.as_ref().unchecked_ref()));
        cb.forget();
    }
}

/// Run a call whose result doesn't matter, logging a refusal instead of leaving it unhandled.
fn run(p: Promise) {
    spawn_local(async move {
        if let Err(e) = JsFuture::from(p).await {
            leptos::logging::error!("window call failed: {e:?}");
        }
    });
}

/// Scale the page like the browser's own zoom, 1 being normal.
pub fn set_zoom(factor: f64) {
    if available() {
        run(current_webview().set_webview_zoom(factor));
    } else {
        let _ = dom::body().style().set_property("zoom", &factor.to_string());
    }
}

pub fn minimise() {
    if available() {
        run(current_window().minimize());
    }
}
pub fn toggle_maximise() {
    if available() {
        run(current_window().toggle_maximize());
    }
}
pub fn close() {
    if available() {
        run(current_window().close());
    }
}

/// Report whether the window is maximised, now and after every resize.
pub fn watch_maximised(f: impl Fn(bool) + Clone + 'static) {
    if !available() {
        return;
    }
    let check = move || {
        let f = f.clone();
        spawn_local(async move {
            if let Ok(v) = JsFuture::from(current_window().is_maximized()).await {
                f(v.is_truthy());
            }
        });
    };
    check();
    let cb = Closure::<dyn Fn()>::new(check);
    run(current_window().on_resized(cb.as_ref().unchecked_ref()));
    cb.forget();
}
