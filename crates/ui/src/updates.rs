//! In-app updates. A chip in the header appears when there is a newer signed release; one click downloads it, saves the
//! session and installs it, and Sculpt EQ reopens on the new version. Equalizer APO keeps applying the EQ meanwhile.

use crate::components::icon::Icon;
use crate::{overlay::Overlay, session::Session, tauri};
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use wasm_bindgen_futures::spawn_local;

const FIRST_CHECK: Duration = Duration::from_secs(4);
const EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Info {
    version: String,
    /// The running version.
    current: String,
    notes: Option<String>,
}
/// How far the running update is: the chip's text and the share downloaded, in percent.
#[derive(Clone, Debug, PartialEq)]
struct Progress {
    text: String,
    percent: f64,
}
impl Progress {
    fn of(downloaded: f64, total: Option<f64>) -> Self {
        match total.filter(|t| *t > 0.0) {
            Some(t) => {
                let percent = (downloaded / t * 100.0).round().min(100.0);
                Progress { text: format!("Downloading… {percent}%"), percent }
            }
            None => Progress { text: format!("Downloading… {:.1} MB", downloaded / 1_048_576.0), percent: 0.0 },
        }
    }
}

#[derive(Clone, Copy)]
pub struct Updates {
    offered: RwSignal<Option<Info>>,
    running: RwSignal<Option<Progress>>,
    overlay: Overlay,
}

impl Updates {
    /// Look for updates now and then. Call once, inside the app's root component.
    pub fn start(overlay: Overlay) -> Self {
        let u = Updates { offered: RwSignal::new(None), running: RwSignal::new(None), overlay };
        provide_context(u);
        if tauri::available() {
            tauri::listen("update-progress", move |p| {
                if u.running.with_untracked(Option::is_some) {
                    u.running.set(Some(Progress::of(p["downloaded"].as_f64().unwrap_or(0.0), p["total"].as_f64())));
                }
            });
            tauri::listen("update-installing", move |_| u.running.set(Some(Progress { text: "Installing… Sculpt EQ will reopen".into(), percent: 100.0 })));
            set_timeout(move || u.check(false), FIRST_CHECK);
            set_interval(move || u.check(false), EVERY);
        }
        u
    }
    pub fn get() -> Self {
        expect_context()
    }

    /// `asked`: the user wants an answer in any case. Otherwise a failure, such as being offline, is not worth a message.
    pub fn check(self, asked: bool) {
        if self.running.with_untracked(Option::is_some) {
            return;
        }
        if !tauri::available() {
            return self.overlay.toast("Updates work in the installed app");
        }
        spawn_local(async move {
            let answer = match tauri::invoke("update_check", &json!({})).await {
                Ok(v) => {
                    let info: Option<Info> = serde_json::from_value(v).unwrap_or_default();
                    self.offered.set(info.clone());
                    match info {
                        Some(i) => format!("Sculpt EQ {} is available. Click the update button at the top to install it.", i.version),
                        None => "You're on the latest version".into(),
                    }
                }
                Err(e) => format!("Could not check for updates: {e}"),
            };
            if asked {
                self.overlay.toast(answer);
            }
        });
    }

    fn install(self, session: Session) {
        if self.running.with_untracked(Option::is_some) || self.offered.with_untracked(Option::is_none) {
            return;
        }
        self.running.set(Some(Progress { text: "Downloading…".into(), percent: 0.0 }));
        session.save_now(); // the installer closes the app
        spawn_local(async move {
            if let Err(e) = tauri::invoke("update_install", &json!({})).await {
                self.running.set(None);
                self.overlay.toast(format!("The update could not be installed: {e}"));
            }
        });
    }
}

#[component]
pub fn UpdateChip() -> impl IntoView {
    let (session, u) = (Session::get(), Updates::get());
    let text = move || match (u.running.get(), u.offered.get()) {
        (Some(p), _) => p.text,
        (None, Some(i)) => format!("Update {} available · Install", i.version),
        _ => String::new(),
    };
    let title = move || {
        let i = u.offered.get().filter(|_| u.running.with(Option::is_none))?;
        let notes = i.notes.filter(|n| !n.is_empty()).map(|n| format!("\n\n{n}")).unwrap_or_default();
        Some(format!("Sculpt EQ {} (you have {}). Click to download and install it; the app reopens by itself.{notes}", i.version, i.current))
    };
    let percent = move || u.offered.with(Option::is_some).then(|| format!("--p: {}%;", u.running.with(|r| r.as_ref().map_or(0.0, |p| p.percent))));
    view! {
        <button
            class="chip upd" class:busy=move || u.running.with(Option::is_some) id="updChip" hidden=move || u.offered.with(Option::is_none)
            title=title style=percent on:click=move |_| u.install(session)
        >
            <Icon name="down"/>
            <span id="updText">{text}</span>
        </button>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_with_and_without_a_size() {
        assert_eq!(Progress::of(50.0, Some(200.0)), Progress { text: "Downloading… 25%".into(), percent: 25.0 });
        assert_eq!(Progress::of(3_145_728.0, None).text, "Downloading… 3.0 MB");
        assert_eq!(Progress::of(3_145_728.0, Some(0.0)).percent, 0.0);
    }
}
