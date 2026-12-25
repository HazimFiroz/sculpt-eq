//! Opening, dropping and saving files, and running Auto-EQ: what several parts of the page can start.

use crate::components::export::export_dialog;
use crate::model::import::{has_curve, has_filters, looks_like_target, TextFile};
use crate::model::state::State;
use crate::overlay::{cancel, choice, item, primary, Dialog, Overlay};
use crate::session::{restart, Session};
use crate::{dom, tauri};
use leptos::leptos_dom::helpers::TimeoutHandle;
use leptos::prelude::*;
use serde_json::json;
use std::time::Duration;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{DragEvent, Element, File};

/// Larger dropped files can't be measurements or filter lists.
const LARGEST: f64 = 20.0 * 1024.0 * 1024.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Measurement,
    Target,
    Filters,
}
impl Kind {
    fn title(self) -> &'static str {
        match self {
            Kind::Measurement => "Import measurement (squig.link .txt/.csv export)",
            Kind::Target => "Import target curve (e.g. a Harman .txt from squig.link)",
            Kind::Filters => "Import filters (Equalizer APO / squig.link / AutoEQ text)",
        }
    }
}

fn import(session: Session, overlay: Overlay, kind: Kind, file: &TextFile) {
    // on a copy, so that a file without anything usable leaves no undo step
    let mut next = session.state.get_untracked();
    let done = match kind {
        Kind::Measurement => next.import_meas(file),
        Kind::Target => next.import_target(file),
        Kind::Filters => next.import_filters(file),
    };
    if done.is_ok() {
        if kind == Kind::Filters {
            session.remember();
        }
        session.change(|s| *s = next);
    }
    overlay.toast(done.unwrap_or_else(|e| e));
}
/// Ask for a file and import it.
pub fn pick(session: Session, overlay: Overlay, kind: Kind) {
    spawn_local(async move {
        match tauri::invoke("file_open", &json!({ "title": kind.title() })).await {
            Ok(v) => {
                if let Ok(file) = serde_json::from_value::<TextFile>(v) {
                    import(session, overlay, kind, &file);
                }
            }
            Err(e) => overlay.toast(e),
        }
    });
}
pub fn import_menu(session: Session, overlay: Overlay, under: &Element) {
    let entry = |label: &str, hint, kind| item(label, hint, move || pick(session, overlay, kind));
    overlay.pop_menu(under, vec![
        entry("Measurement…", "A headphone's frequency response (.txt / .csv)", Kind::Measurement),
        entry("Target…", "A target curve such as Harman, to aim Auto-EQ at", Kind::Target),
        entry("EQ filters…", "Equalizer APO, Peace, AutoEQ or squig.link filter text", Kind::Filters),
    ]);
}

/// Files can be dropped anywhere on the window: filter lists become the EQ, curves a measurement or a target.
pub fn accept_drops(session: Session, overlay: Overlay) {
    let mark = |on: bool| {
        if let Some(g) = dom::document().get_element_by_id("graph") {
            let _ = g.class_list().toggle_with_force("dropping", on);
        }
    };
    dom::on_drag("dragover", move |e| {
        let types = e.data_transfer().map(|d| d.types()).unwrap_or_default();
        if types.includes(&"Files".into(), 0) {
            e.prevent_default();
            mark(true);
        }
    });
    dom::on_drag("dragleave", move |e| {
        if e.related_target().is_none() {
            mark(false);
        }
    });
    dom::on_drag("drop", move |e: DragEvent| {
        e.prevent_default();
        mark(false);
        // the list is emptied once this handler returns
        let list = e.data_transfer().and_then(|d| d.files());
        let files: Vec<File> = list.map(|l| (0..l.length()).filter_map(|i| l.get(i)).collect()).unwrap_or_default();
        spawn_local(async move {
            for f in files {
                if f.size() > LARGEST {
                    overlay.toast(format!("{} is too large", f.name()));
                    continue;
                }
                let text = JsFuture::from(f.text()).await.ok().and_then(|t| t.as_string()).unwrap_or_default();
                dropped(session, overlay, TextFile { name: f.name(), text }).await;
            }
        });
    });
}
async fn dropped(session: Session, overlay: Overlay, file: TextFile) {
    if has_filters(&file.text) {
        return import(session, overlay, Kind::Filters, &file);
    }
    if !has_curve(&file.text) {
        return overlay.toast(format!("{}: no frequency response or filters found", file.name));
    }
    let likely = if looks_like_target(&file.name) { "target" } else { "meas" };
    let button = |label: &str, answer| if answer == likely { primary(label, answer) } else { choice(label, answer) };
    let answer = overlay.ask(Dialog {
        title: format!("Import {}", file.name),
        body: (|| view! { <p>"Is this a measurement of a headphone, or a target to aim for?"</p> }).into(),
        buttons: vec![cancel("Cancel"), button("Measurement", "meas"), button("Target", "target")],
        ..Dialog::default()
    });
    match answer.await.as_deref() {
        Some("meas") => import(session, overlay, Kind::Measurement, &file),
        Some("target") => import(session, overlay, Kind::Target, &file),
        _ => {}
    }
}

/// Ask where to save a text. `false` if the user cancelled.
pub async fn save_text(name: &str, text: &str) -> Result<bool, String> {
    Ok(tauri::invoke("file_save", &json!({ "name": name, "text": text })).await? == true)
}
pub async fn copy_text(text: &str) -> Result<(), JsValue> {
    JsFuture::from(dom::window().navigator().clipboard().write_text(text)).await.map(drop)
}
pub fn export(session: Session, overlay: Overlay) {
    spawn_local(export_dialog(session, overlay));
}

/// Fit filters to the target as one undo step, starting from the EQ as it is.
pub fn auto_eq(session: Session, overlay: Overlay) {
    let mut next = session.state.get_untracked();
    let base = next.all_bands();
    overlay.toast(match next.auto_eq() {
        Ok(done) => {
            next.live.fit_base = Some(base);
            session.edit(|s| *s = next);
            done
        }
        Err(why) => why.into(),
    });
}
/// After the strength changed: fit again from the EQ as it was before the last fit, unless it was edited since.
pub fn fit_again(session: Session, overlay: Overlay, timer: StoredValue<Option<TimeoutHandle>>) {
    restart(timer, Duration::from_millis(60), move || {
        let mut next = session.state.get_untracked();
        let (Some(base), Some(fitted)) = (next.live.fit_base.clone(), &next.live.fitted) else { return };
        if *fitted != next.all_bands() {
            return overlay.toast("You changed the EQ by hand since the last fit — press Apply EQ to fit again");
        }
        next.set_all_bands(base);
        match next.auto_eq() {
            Ok(_) => session.change(|s| *s = next),
            Err(why) => overlay.toast(why),
        }
    });
}
pub fn clear_eq(session: Session, overlay: Overlay) {
    if session.state.with_untracked(|s| s.live.locked) {
        return overlay.toast("Editing is locked");
    }
    session.edit(State::clear_eq);
    overlay.toast("EQ cleared");
}
