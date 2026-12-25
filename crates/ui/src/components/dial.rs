//! A flat rotary dial: a printed 270° calibration ring (ticks up to the value in ink), a flat disc and one red index line.

use super::band_editor::{commit_typed, current_band, edit_current};
use super::num_field::Field;
use crate::model::bands::Param;
use crate::session::Session;
use leptos::{prelude::*, svg};
use web_sys::PointerEvent;

const SIZE: f64 = 96.0;
const R: f64 = SIZE / 2.0;
/// Where the scale starts, clockwise from the right, and how far it goes round.
const START: f64 = 135.0;
const SWEEP: f64 = 270.0;
const TICKS: usize = 40;

fn point(degrees: f64, r: f64) -> (f64, f64) {
    let a = (START + degrees).to_radians();
    (R + r * a.cos(), R + r * a.sin())
}
fn px(v: f64) -> String {
    format!("{v:.1}")
}

/// A drag round the dial.
#[derive(Clone, Copy)]
struct Turn {
    /// The position it started from.
    from: f64,
    turned: f64,
    /// The pointer's last angle, in degrees.
    last: f64,
}

#[component]
pub fn Dial(param: Param, label: &'static str, ends: (&'static str, &'static str)) -> impl IntoView {
    let session = Session::get();
    let band = current_band(session);
    let place = Memo::new(move |_| band.with(|b| param.position(b)));
    let fixed = Memo::new(move |_| band.with(|b| !param.applies(b)));
    let text = Signal::derive(move || band.with(|b| param.text(b)));
    let svg = NodeRef::<svg::Svg>::new();
    let turn = StoredValue::new(None::<Turn>);
    let turning = RwSignal::new(false);

    let movable = move || band.with_untracked(|b| !b.lock && param.applies(b));
    let angle = move |e: &PointerEvent| {
        svg.get_untracked().map_or(0.0, |s| {
            let r = s.get_bounding_client_rect();
            (e.client_y() as f64 - (r.top() + r.height() / 2.0)).atan2(e.client_x() as f64 - (r.left() + r.width() / 2.0)).to_degrees()
        })
    };
    let grab = move |e: PointerEvent| {
        if !movable() {
            return;
        }
        session.remember();
        turn.set_value(Some(Turn { from: place.get_untracked(), turned: 0.0, last: angle(&e) }));
        turning.set(true);
        if let Some(s) = svg.get_untracked() {
            let _ = s.set_pointer_capture(e.pointer_id());
        }
    };
    let drag = move |e: PointerEvent| {
        let Some(mut t) = turn.get_value() else { return };
        let a = angle(&e);
        let d = match a - t.last {
            d if d > 180.0 => d - 360.0,
            d if d < -180.0 => d + 360.0,
            d => d,
        };
        t.last = a;
        t.turned = (t.turned + d * if e.shift_key() { 0.25 } else { 1.0 }).clamp(-t.from * SWEEP, ((1.0 - t.from) * SWEEP).max(-t.from * SWEEP));
        turn.set_value(Some(t));
        session.change(|s| s.current_band_mut().into_iter().for_each(|b| param.move_to(b, t.from + t.turned / SWEEP)));
    };
    let release = move |_: PointerEvent| {
        turn.set_value(None);
        turning.set(false);
    };
    let nudge = move |up: bool, fine: bool| {
        if movable() {
            let step = if fine { 0.002 } else { 0.01 };
            edit_current(session, |b| param.move_to(b, param.position(b) + if up { step } else { -step }));
        }
    };
    let keys = move |e: web_sys::KeyboardEvent| {
        let up = match e.key().as_str() {
            "ArrowUp" | "ArrowRight" => true,
            "ArrowDown" | "ArrowLeft" => false,
            _ => return,
        };
        e.prevent_default();
        e.stop_propagation();
        nudge(up, e.shift_key());
    };

    let tick = move |k: usize| {
        let (at, major) = (k as f64 / TICKS as f64, k % 10 == 0);
        let ((x1, y1), (x2, y2)) = (point(at * SWEEP, R - 2.0), point(at * SWEEP, R - if major { 10.0 } else { 6.0 }));
        let reached = Memo::new(move |_| at <= place.get() + 1e-9);
        view! {
            <line
                x1=px(x1) y1=px(y1) x2=px(x2) y2=px(y2) stroke-width=if major { "1.3" } else { "0.9" }
                stroke=move || if reached.get() { "var(--ink)" } else { "var(--dim)" }
            ></line>
        }
    };
    let needle = move || point(place.get() * SWEEP, R - 18.0);
    view! {
        <div class=if param == Param::Gain { "kn gain" } else { "kn" }>
            <svg
                class="dial" node_ref=svg width="96" height="106" viewBox="0 0 96 106" role="slider" tabindex="0" aria-label=label
                aria-valuetext=move || format!("{} {}", text.get(), param.unit())
                style:opacity=move || if fixed.get() { "0.35" } else { "1" } style:cursor=move || if turning.get() { "grabbing" } else { "" }
                on:pointerdown=grab on:pointermove=drag on:pointerup=release on:pointercancel=release on:keydown=keys
                on:wheel=move |e| {
                    e.prevent_default();
                    nudge(e.delta_y() < 0.0, e.shift_key());
                }
                on:dblclick=move |_| edit_current(session, |b| param.reset(b))
            >
                // a shape with only fixed attributes would be put in a <g> of its own, hence R
                <g class="tk">{(0..=TICKS).map(tick).collect_view()}</g>
                <circle cx=R cy=R r="33" fill="var(--bg2)" stroke="var(--hair2)"></circle>
                <line class="ln" x1="48" y1="48" x2=move || px(needle().0) y2=move || px(needle().1) stroke="var(--red)" stroke-width="2.4"></line>
                <circle cx=R cy=R r="2.6" fill="var(--red)"></circle>
                <text x="5" y="104" class="dl">{ends.0}</text>
                <text x="91" y="104" class="dl" text-anchor="end">{ends.1}</text>
            </svg>
            <span class="fld">
                <Field text commit=commit_typed(session, param) disabled=fixed select=true/>
                <span class="u">{param.unit()}</span>
            </span>
            <label>{label}</label>
        </div>
    }
}
