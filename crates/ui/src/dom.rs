//! Small helpers over `web-sys`.

use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, Document, Element, HtmlCanvasElement, HtmlElement, KeyboardEvent, ResizeObserver, Window};

pub fn window() -> Window {
    web_sys::window().expect("runs in a page")
}
pub fn document() -> Document {
    window().document().expect("has a document")
}
pub fn root() -> Element {
    document().document_element().expect("has a root element")
}
pub fn body() -> HtmlElement {
    document().body().expect("has a body")
}
pub fn pixel_ratio() -> f64 {
    window().device_pixel_ratio()
}

/// Reads the theme's CSS variables (`--ink`, `--red`, ...) for drawing on a canvas.
pub struct Css(web_sys::CssStyleDeclaration);
impl Css {
    pub fn now() -> Self {
        Css(window().get_computed_style(&body()).ok().flatten().expect("the body has a style"))
    }
    pub fn var(&self, name: &str) -> String {
        self.0.get_property_value(name).unwrap_or_default().trim().to_string()
    }
}

pub fn context_2d(cv: &HtmlCanvasElement) -> CanvasRenderingContext2d {
    cv.get_context("2d").ok().flatten().expect("canvas 2d is always available").unchecked_into()
}

/// Call `f` for every key press before anything else on the page sees it. Lives as long as the page.
pub fn on_keydown_first(f: impl Fn(KeyboardEvent) + 'static) {
    let cb = Closure::<dyn Fn(KeyboardEvent)>::new(f);
    let _ = document().add_event_listener_with_callback_and_bool("keydown", cb.as_ref().unchecked_ref(), true);
    cb.forget();
}

/// Call `f` whenever `el` changes size, and once at the start. Lives as long as the page.
pub fn on_resize(el: &Element, f: impl Fn() + 'static) {
    let cb = Closure::<dyn Fn()>::new(f);
    if let Ok(ro) = ResizeObserver::new(cb.as_ref().unchecked_ref()) {
        ro.observe(el);
    }
    cb.forget();
}

/// Call `f` for a drag-and-drop event anywhere on the page.
pub fn on_drag(name: &str, f: impl Fn(web_sys::DragEvent) + 'static) {
    let cb = Closure::<dyn Fn(web_sys::DragEvent)>::new(f);
    let _ = document().add_event_listener_with_callback(name, cb.as_ref().unchecked_ref());
    cb.forget();
}

/// Call `f` once the bundled fonts have loaded: text on a canvas isn't redrawn when its font arrives.
pub fn when_fonts_ready(f: impl FnOnce() + 'static) {
    if let Ok(ready) = document().fonts().ready() {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(ready).await;
            f();
        });
    }
}

/// Does `f` in place of the browser's own menu: what a right-click on a slider or dial does.
pub fn instead(f: impl Fn() + 'static) -> impl Fn(web_sys::MouseEvent) + 'static {
    move |e| {
        e.prevent_default();
        f();
    }
}
