//! The panel's tabs under a dot-matrix waveform: columns of dots that swell into a peak over each tab, with a faint reflection. The open
//! tab's peak is tallest and red, and hovering a tab lifts its peak.

use crate::dom::{self, Css};
use crate::{session::Session, theme::Theme};
use leptos::{html, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlCanvasElement, HtmlElement};

const TABS: [(&str, &str); 5] = [("bands", "Bands"), ("tone", "Tone"), ("meas", "Curves"), ("gen", "Tests"), ("chain", "Chain")];

/// Which peaks are raised, as indices into `TABS`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Raised {
    open: usize,
    hovered: Option<usize>,
}
impl Raised {
    fn height(self, tab: usize) -> f64 {
        match tab {
            t if t == self.open => 20.0,
            t if Some(t) == self.hovered => 15.0,
            _ => 10.0,
        }
    }
}

#[component]
pub fn TabRail() -> impl IntoView {
    let (session, painted) = (Session::get(), Theme::get().painted);
    let nav = NodeRef::<html::Nav>::new();
    let canvas = NodeRef::<html::Canvas>::new();
    let open = Memo::new(move |_| session.state.with(|s| TABS.iter().position(|t| t.0 == s.tab).unwrap_or(0)));
    let hovered = RwSignal::new(None);
    let heights = StoredValue::new(None::<[f64; 5]>);
    let raised = move || Raised { open: open.get_untracked(), hovered: hovered.get_untracked() };
    let draw = move || {
        if let (Some(Some(nav)), Some(Some(cv))) = (nav.try_get_untracked(), canvas.try_get_untracked()) {
            let now = heights.get_value().unwrap_or_else(|| std::array::from_fn(|i| raised().height(i)));
            paint(&nav, &cv, raised(), now);
        }
    };
    // ease every peak towards its height, one step per frame
    let moving = StoredValue::new(false);
    let still = dom::window().match_media("(prefers-reduced-motion: reduce)").ok().flatten();
    let still = StoredValue::new_local(still);
    let step = StoredValue::new_local(None::<std::rc::Rc<dyn Fn()>>);
    step.set_value(Some(std::rc::Rc::new(move || {
        let (goal, jump) = (raised(), still.with_value(|m| m.as_ref().is_some_and(|m| m.matches())));
        let mut now = heights.get_value().unwrap_or_else(|| std::array::from_fn(|i| goal.height(i)));
        let mut more = false;
        for (i, h) in now.iter_mut().enumerate() {
            let to = goal.height(i);
            let next = *h + (to - *h) * 0.28;
            *h = if jump || (to - next).abs() < 0.2 { to } else { next };
            more |= *h != to;
        }
        heights.set_value(Some(now));
        draw();
        moving.set_value(more);
        if more {
            if let Some(again) = step.get_value() {
                request_animation_frame(move || again());
            }
        }
    })));
    Effect::new(move |_| {
        open.track();
        hovered.track();
        painted.track();
        nav.track();
        canvas.track();
        if !moving.get_value() {
            moving.set_value(true);
            if let Some(f) = step.get_value() {
                request_animation_frame(move || f());
            }
        }
    });
    Effect::new(move |_| {
        if let Some(nav) = nav.get() {
            dom::on_resize(&nav, draw);
        }
    });
    let over = move |e: web_sys::PointerEvent| {
        let button = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("button[data-t]").ok().flatten());
        let tab = button.and_then(|b| b.get_attribute("data-t")).and_then(|t| TABS.iter().position(|x| x.0 == t));
        if hovered.get_untracked() != tab {
            hovered.set(tab);
        }
    };
    let tab = move |(i, (key, name)): (usize, (&'static str, &'static str))| {
        view! {
            <button
                data-t=key class:on=move || open.get() == i role="tab" aria-selected=move || (open.get() == i).to_string()
                on:click=move |_| session.change(|s| s.tab = key.into())
            >{name}</button>
        }
    };
    view! {
        <nav class="tabs" id="tabs" role="tablist" node_ref=nav on:pointermove=over on:pointerleave=move |_| hovered.set(None)>
            <canvas class="wave" id="tabWave" aria-hidden="true" node_ref=canvas></canvas>
            {TABS.into_iter().enumerate().map(tab).collect_view()}
        </nav>
    }
}

/// A tab's peak: its centre and width in px, and height.
struct Peak {
    centre: f64,
    width: f64,
    height: f64,
    open: bool,
    hovered: bool,
}

/// The columns' fixed, organic texture (0.78 to 1).
pub fn texture(i: u32) -> f64 {
    0.78 + 0.22 * ((i as f64 * 12.9898).sin() * 43758.5453 % 1.0).abs()
}

fn peaks(nav: &HtmlElement, raised: Raised, heights: [f64; 5]) -> Vec<Peak> {
    let left = nav.get_bounding_client_rect().left();
    let Ok(tabs) = nav.query_selector_all("button[data-t]") else { return Vec::new() };
    (0..tabs.length())
        .filter_map(|i| tabs.get(i)?.dyn_into::<Element>().ok())
        .zip(heights)
        .enumerate()
        .map(|(i, (b, height))| {
            let r = b.get_bounding_client_rect();
            Peak { centre: r.left() - left + r.width() / 2.0, width: r.width(), height, open: i == raised.open, hovered: Some(i) == raised.hovered }
        })
        .collect()
}

fn paint(nav: &HtmlElement, cv: &HtmlCanvasElement, raised: Raised, heights: [f64; 5]) {
    let (r, dpr) = (nav.get_bounding_client_rect(), dom::pixel_ratio());
    let (w, h) = (r.width(), r.height());
    let peaks = peaks(nav, raised, heights);
    if w == 0.0 || peaks.is_empty() {
        return;
    }
    cv.set_width((w * dpr).round() as u32);
    cv.set_height((h * dpr).round() as u32);
    let ctx = dom::context_2d(cv);
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, w, h);
    let css = Css::now();
    let (red, ink, muted, edge) = (css.var("--red"), css.var("--ink"), css.var("--mut"), css.var("--edge"));
    let (base, step) = (26.0, 4.0);
    let dot = |x: f64, y: f64| {
        ctx.begin_path();
        let _ = ctx.arc(x + 1.2, y, 1.2, 0.0, 7.0);
        ctx.fill();
    };
    let spread = |p: &Peak| (p.width * 0.17).min(20.0);
    let (mut x, mut i) = (3.0, 0);
    while x < w - 2.0 {
        let near = peaks.iter().min_by(|a, b| (x - a.centre).abs().total_cmp(&(x - b.centre).abs())).expect("not empty");
        let swell: f64 = peaks.iter().map(|p| p.height * (-(x - p.centre).powi(2) / (2.0 * spread(p).powi(2))).exp()).sum();
        let height = (2.0 + swell) * texture(i);
        let lit = (x - near.centre).abs() < spread(near) * 1.9;
        ctx.set_fill_style_str(match lit {
            true if near.open => &red,
            true if near.hovered => &ink,
            true => &muted,
            false => &edge,
        });
        let rows = (height / step).round().max(1.0) as u32;
        (0..rows).for_each(|n| dot(x, base - 1.2 - n as f64 * step));
        if rows > 2 {
            ctx.set_global_alpha(0.28);
            dot(x, base - 1.2 + step);
            ctx.set_global_alpha(1.0);
        }
        x += step;
        i += 1;
    }
}
