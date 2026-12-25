//! Light or dark, the accent colour and the zoom.

use crate::{dom, session::Session, tauri};
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

/// The accent colours to choose from: key and name.
pub const ACCENTS: [(&str, &str); 6] = [
    ("signal", "Signal red (Sculpt EQ)"), ("amber", "Amber"), ("green", "Green"), ("blue", "Blue"), ("white", "Bone (no colour)"),
    ("system", "Windows accent colour"),
];
/// `signal`, the default, is in the stylesheet: only its swatches are here, for the dark and the light theme.
const SIGNAL: [&str; 2] = ["#ff3d2e", "#e0301e"];
/// The others: key, dark theme, light theme, each as `--red`, `--redtx`, `--onred` and `--sel`.
const COLOURS: [(&str, [&str; 4], [&str; 4]); 4] = [
    ("amber", ["#ffb02e", "#ffbd52", "#121212", "#1e1b14"], ["#c77c00", "#8f5900", "#ffffff", "#f4ead6"]),
    ("green", ["#3ecf6e", "#5ad884", "#121212", "#151d17"], ["#1f8f45", "#17733a", "#ffffff", "#dfefe3"]),
    ("blue", ["#4d8dff", "#76a6ff", "#121212", "#161b24"], ["#2f63d9", "#2450b3", "#ffffff", "#e1e8f6"]),
    ("white", ["#e8e4da", "#e8e4da", "#121212", "#1e1e1c"], ["#1a1918", "#1a1918", "#ffffff", "#e2ded3"]),
];
const VARIABLES: [&str; 4] = ["--red", "--redtx", "--onred", "--sel"];

#[derive(Clone, Copy)]
pub struct Theme {
    pub light: Memo<bool>,
    /// Changes after new colours are on the page. Canvases follow it to draw themselves again.
    pub painted: RwSignal<u32>,
    /// The Windows accent colour, as `#rrggbb`.
    system: RwSignal<String>,
}

impl Theme {
    /// Apply the saved look and follow its changes. Call once, inside the app's root component.
    pub fn start(session: Session) -> Self {
        let scheme = dom::window().match_media("(prefers-color-scheme: dark)").ok().flatten();
        let system_dark = RwSignal::new(scheme.as_ref().is_some_and(|m| m.matches()));
        if let Some(m) = scheme {
            let again = m.clone();
            let cb = Closure::<dyn Fn()>::new(move || system_dark.set(again.matches()));
            m.set_onchange(Some(cb.as_ref().unchecked_ref()));
            cb.forget();
        }
        // the Windows accent colour, now and when it changes
        let system_accent = RwSignal::new("#0078d4".to_string());
        spawn_local(async move {
            if let Ok(c) = tauri::invoke("sys_accent", &json!({})).await {
                system_accent.set(c.as_str().unwrap_or("#0078d4").into());
            }
        });
        tauri::listen("accent", move |c| system_accent.set(c.as_str().unwrap_or("#0078d4").into()));

        let light = Memo::new(move |_| {
            session.state.with(|s| match s.theme.as_str() {
                "light" => true,
                "system" => !system_dark.get(),
                _ => false,
            })
        });
        let colours = Memo::new(move |_| accent(&session.state.with(|s| s.accent.clone()), light.get(), &system_accent.get()));
        let zoom = Memo::new(move |_| session.state.with(|s| if s.zoom == 0.0 { 1.0 } else { s.zoom }));

        let apply = move || {
            let body = dom::body();
            let _ = body.class_list().toggle_with_force("light", light.get());
            colours.with(|c| {
                for (i, name) in VARIABLES.iter().enumerate() {
                    let _ = match c {
                        Some(c) => body.style().set_property(name, &c[i]),
                        None => body.style().remove_property(name).map(drop),
                    };
                }
            });
        };
        untrack(apply); // before the first paint
        let theme = Theme { light, painted: RwSignal::new(0), system: system_accent };
        Effect::new(move |_| {
            apply();
            theme.painted.update(|n| *n += 1);
        });
        Effect::new(move |_| tauri::set_zoom(zoom.get()));
        provide_context(theme);
        theme
    }
    pub fn get() -> Self {
        expect_context()
    }
    /// The style of the button that picks this accent.
    pub fn swatch(self, key: &str) -> String {
        let light = self.light.get();
        let shown = match self.system.with(|s| accent(key, light, s)) {
            Some([red, ..]) => red,
            None => SIGNAL[light as usize].into(),
        };
        let letter = match key {
            "system" if brightness(rgb(&shown)) > 0.55 => " color: #000;",
            "system" => " color: #fff;",
            _ => "",
        };
        format!("background: {shown};{letter}")
    }
}

/// The four colours of an accent, or `None` for the stylesheet's own.
fn accent(key: &str, light: bool, system: &str) -> Option<[String; 4]> {
    if key == "system" {
        return Some(from_system(system, light));
    }
    let (_, d, l) = COLOURS.iter().find(|a| a.0 == key)?;
    Some((if light { l } else { d }).map(String::from))
}

fn rgb(hex: &str) -> [f64; 3] {
    [1, 3, 5].map(|i| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).map_or(0.0, f64::from))
}
/// From 0 to 1.
fn brightness(c: [f64; 3]) -> f64 {
    (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0
}

/// The Windows accent colour, made readable on both themes.
fn from_system(hex: &str, light: bool) -> [String; 4] {
    let mix = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let text = |c: [f64; 3]| c.iter().fold("#".to_string(), |s, v| s + &format!("{:02x}", v.clamp(0.0, 255.0).round() as u8));

    let mut c = rgb(hex);
    if !light && brightness(c) < 0.45 {
        c = mix(c, [255.0; 3], 0.35);
    }
    if light && brightness(c) > 0.75 {
        c = mix(c, [0.0; 3], 0.3);
    }
    let on = if brightness(c) > 0.6 { "#121212" } else { "#ffffff" };
    let selection = if light { mix([239.0, 236.0, 228.0], c, 0.12) } else { mix([18.0; 3], c, 0.14) };
    [text(c), text(c), on.into(), text(selection)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_accent_like_the_javascript_one() {
        // expected values from the JavaScript interface
        for (hex, light, want) in [
            ("#0078d4", false, ["#59a7e3", "#59a7e3", "#121212", "#1c272f"]),
            ("#0078d4", true, ["#0078d4", "#0078d4", "#ffffff", "#d2dee2"]),
            ("#ffb900", false, ["#ffb900", "#ffb900", "#121212", "#33290f"]),
            ("#ffb900", true, ["#ffb900", "#ffb900", "#121212", "#f1e6c9"]),
            ("#e3e3e3", true, ["#9f9f9f", "#9f9f9f", "#121212", "#e5e3dc"]),
        ] {
            assert_eq!(from_system(hex, light), want.map(String::from), "{hex}");
        }
        assert_eq!(accent("signal", false, "#0078d4"), None);
    }
}
