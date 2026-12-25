use crate::files::{copy_text, save_text};
use crate::model::state::State;
use crate::overlay::{cancel, choice, primary, Dialog, Overlay};
use crate::session::Session;
use leptos::prelude::*;

/// Copy or save the EQ for another app.
pub async fn export_dialog(session: Session, overlay: Overlay) {
    let graphic = RwSignal::new(false);
    let body = move || view! {
        <p>"Pick the format your other app understands."</p>
        <label class="opt">
            <input type="radio" name="xf" value="param" prop:checked=move || !graphic.get() on:change=move |_| graphic.set(false)/>
            " "
            <span>
                <b>"Parametric filters (text)"</b>
                <br/>
                <em>"Equalizer APO, Peace, squig.link's tool, and apps that read AutoEQ / Equalizer APO text. Check your app's import menu."</em>
            </span>
        </label>
        <label class="opt">
            <input type="radio" name="xf" value="graphic" prop:checked=move || graphic.get() on:change=move |_| graphic.set(true)/>
            " "
            <span>
                <b>"Graphic EQ curve"</b>
                " (one "
                <code>"GraphicEQ:"</code>
                " line, 127 points, 20 Hz–20 kHz)"
                <br/>
                <em>
                    "Android apps such as Wavelet and JamesDSP, and Equalizer APO's GraphicEQ. It's the exact curve of your EQ, so tilt and contrast are included. Left channel only."
                </em>
            </span>
        </label>
    };
    let buttons = vec![cancel("Cancel"), choice("Copy", "copy"), primary("Save file…", "save")];
    let Some(answer) = overlay.ask(Dialog { title: "Export EQ".into(), body: body.into(), buttons, ..Dialog::default() }).await else { return };
    let (name, text) = if graphic.get_untracked() {
        ("sculpt-eq-graphic.txt", session.state.with_untracked(State::graphic_eq_text))
    } else {
        ("sculpt-eq-preset.txt", session.state.with_untracked(State::export_text))
    };
    if answer == "copy" {
        overlay.toast(if copy_text(&text).await.is_ok() { "Copied" } else { "Could not copy" });
    } else {
        match save_text(name, &text).await {
            Ok(true) => overlay.toast("Exported"),
            Ok(false) => {}
            Err(e) => overlay.toast(e),
        }
    }
}
