//! The row above the graph: what is loaded, importing, normalising, zoom and the View menu.

use super::icon::Icon;
use crate::components::graph::copy_image;
use crate::dom::{self, Css};
use crate::model::{colours, js, state::State};
use crate::overlay::{item, primary, Dialog, Overlay};
use crate::{files::import_menu, session::Session, squig::Squig, theme::Theme};
use leptos::{html, prelude::*};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Blob, HtmlCanvasElement};

#[component]
pub fn ToolsRow() -> impl IntoView {
    let (session, overlay, squig) = (Session::get(), Overlay::get(), Squig::get());
    view! {
        <div class="gbar" id="gbar">
            <Loaded/>
            <button class="btn" id="gImport" title="Import a measurement, a target curve or EQ filters (or drop files onto the window)" on:click=move |e| import_menu(session, overlay, &event_target(&e))>
                "Import"<Icon name="caret"/>
            </button>
            <button class="btn" id="gSquig" title="Browse a squig.link database" on:click=move |_| squig.open()><Icon name="plus"/>"squig.link"</button>
            <span class="grow"></span>
            <div class="nzg">
                <span class="cap">"Normalise"</span>
                <Normalise
                    by=By::Loudness id="nzDb" input_id="normDb" unit="dB" label="Normalise loudness in phon"
                    title="Match every headphone to the same loudness in phon (the ISO 226 method squig.link uses). The y axis is centred on this level."
                />
                <Normalise
                    by=By::Frequency id="nzHz" input_id="normHz" unit="Hz" label="Normalise at frequency"
                    title="Put every headphone at 60 dB at this frequency (squig.link style)"
                />
            </div>
            <span class="cap">"Zoom"</span>
            <div class="seg" id="zoomSeg">
                <Zoom id="zAll" name="All" hz=[20.0, 20000.0]/>
                <Zoom id="zBass" name="Bass" hz=[20.0, 400.0]/>
                <Zoom id="zMids" name="Mids" hz=[200.0, 6000.0]/>
                <Zoom id="zTreble" name="Treble" hz=[2000.0, 20000.0]/>
            </div>
            <button
                class="btn" id="viewBtn" aria-haspopup="true" aria-expanded=move || overlay.menu_open("view").to_string()
                on:click=move |e| {
                    e.stop_propagation();
                    overlay.toggle_menu("view");
                }
            >
                "View"<Icon name="caret"/>
            </button>
            <ViewMenu session overlay/>
        </div>
    }
}

/// What is loaded: "7Hz Zero 3 L R → Harman 2019 IEM".
#[component]
fn Loaded() -> impl IntoView {
    let session = Session::get();
    let names = Memo::new(move |_| {
        session.state.with(|s| {
            let (mut names, mut sides) = (Vec::<String>::new(), Vec::<String>::new());
            for m in s.meas.iter().filter(|m| m.on) {
                let (name, side) = (m.base_name().to_string(), m.ch.clone().filter(|_| m.is_side()));
                if !names.contains(&name) {
                    names.push(name);
                }
                sides.extend(side.filter(|c| !sides.contains(c)));
            }
            let what = if names.len() > 1 { format!("{} headphones", names.len()) } else { names.pop().unwrap_or_default() };
            (what, sides.join(" "), s.target.as_ref().map(|t| t.name.clone()))
        })
    });
    view! {
        <span class="src" id="gSrc">
            {move || {
                let (what, sides, target) = names.get();
                // each text in one piece: split texts are laid out a fraction of a pixel wider
                let gap = |more: bool| if more { " " } else { "" };
                let (has_sides, has_target) = (!sides.is_empty(), target.is_some());
                view! {
                    {if what.is_empty() {
                        view! { <em>"No headphone loaded"</em>{gap(has_target)} }.into_any()
                    } else {
                        format!("{what}{}", gap(has_sides || has_target)).into_any()
                    }}
                    {has_sides.then(|| view! { <em>{sides}</em>{gap(has_target)} })}
                    {target.map(|t| view! { <em>"→"</em>{format!(" {t}")} })}
                }
            }}
        </span>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum By {
    Loudness,
    Frequency,
}
impl By {
    fn key(self) -> &'static str {
        if self == By::Loudness { "db" } else { "hz" }
    }
    fn value(self, s: &State) -> f64 {
        if self == By::Loudness { s.norm_db } else { s.norm_hz }
    }
    fn set(self, s: &mut State, v: f64) {
        match self {
            By::Loudness => s.norm_db = (js::round(v * 10.0) / 10.0).clamp(10.0, 120.0),
            By::Frequency => s.norm_hz = js::round(v).clamp(50.0, 15000.0),
        }
        s.norm_mode = self.key().into();
    }
    fn step(self, now: f64, up: bool) -> f64 {
        let by = match self {
            By::Loudness => 1.0,
            By::Frequency if now < 200.0 => 10.0,
            By::Frequency if now < 1000.0 => 50.0,
            By::Frequency => 100.0,
        };
        if up { now + by } else { now - by }
    }
}

/// One of the two normalise controls: its unit switches it on; the field, the arrows and the wheel set its value.
#[component]
fn Normalise(by: By, id: &'static str, input_id: &'static str, unit: &'static str, label: &'static str, title: &'static str) -> impl IntoView {
    let session = Session::get();
    let on = Memo::new(move |_| session.state.with(|s| (s.norm_mode == "db") == (by == By::Loudness)));
    let value = Memo::new(move |_| session.state.with(|s| by.value(s)));
    let step = move |up: bool| session.change(|s| by.set(s, by.step(by.value(s), up)));
    let field = NodeRef::<html::Input>::new();
    let show = move || {
        if let Some(f) = field.get().filter(|f| dom::document().active_element().as_ref() != Some(f)) {
            f.set_value(&value.get().to_string());
        }
    };
    Effect::new(move |_| {
        value.track();
        show();
    });
    let typed = move |e| {
        if let Some(v) = js::parse_num(&event_target_value(&e)) {
            session.change(|s| by.set(s, v));
        }
        untrack(show);
    };
    let keys = move |e: web_sys::KeyboardEvent| {
        e.stop_propagation();
        match e.key().as_str() {
            "Enter" => {
                if let Some(f) = field.get_untracked() {
                    let _ = f.blur();
                }
            }
            "ArrowUp" | "ArrowDown" => {
                e.prevent_default();
                step(e.key() == "ArrowUp");
            }
            _ => {}
        }
    };
    view! {
        <div
            class=move || if on.get() { "nz on" } else { "nz" } id=id title=title
            on:wheel=move |e| {
                e.prevent_default();
                step(e.delta_y() < 0.0);
            }
        >
            <button class="m" on:click=move |_| session.change(|s| s.norm_mode = by.key().into())>{unit}</button>
            <div class="spin">
                <input
                    type="text" id=input_id aria-label=label node_ref=field on:change=typed on:keydown=keys
                    on:focus=move |_| if let Some(f) = field.get_untracked() { f.select() }
                />
                <span class="ar">
                    <button data-d="1" aria-label="Up" on:click=move |_| step(true)><Icon name="caret"/></button>
                    <button data-d="-1" aria-label="Down" on:click=move |_| step(false)><Icon name="caret"/></button>
                </span>
            </div>
        </div>
    }
}

#[component]
fn Zoom(id: &'static str, name: &'static str, hz: [f64; 2]) -> impl IntoView {
    let session = Session::get();
    let on = Memo::new(move |_| session.state.with(|s| s.x_range == hz));
    view! { <button id=id class:on=on on:click=move |_| session.change(|s| s.x_range = hz)>{name}</button> }
}

/// An On/Off key. `text` replaces its usual text.
#[component]
fn Toggle(
    id: &'static str,
    #[prop(into)] on: Signal<bool>,
    press: impl Fn() + 'static,
    #[prop(optional)] title: Option<&'static str>,
    #[prop(optional, into)] disabled: Signal<bool>,
    #[prop(optional, into)] text: Option<Signal<&'static str>>,
) -> impl IntoView {
    let own = move || if on.get() { "On" } else { "Off" };
    view! {
        <button
            class=move || if on.get() { "key on" } else { "key" } id=id title=title aria-pressed=move || on.get().to_string()
            disabled=move || disabled.get() on:click=move |_| press()
        >
            {move || text.map_or_else(own, |t| t.get())}
        </button>
    }
}

#[component]
fn ViewMenu(session: Session, overlay: Overlay) -> impl IntoView {
    let squig = Squig::get();
    let of = move |f: fn(&State) -> bool| Memo::new(move |_| session.state.with(f));
    let bounds = of(|s| s.fitting_bounds().is_some());
    let has_target = of(|s| s.target.is_some());
    let smooth = Memo::new(move |_| session.state.with(|s| s.smooth.to_string()));
    let span = Memo::new(move |_| session.state.with(|s| js::round(s.range * 2.0)));
    let next_span = move |_| {
        const SPANS: [f64; 4] = [20.0, 30.0, 40.0, 50.0];
        session.change(|s| s.range = SPANS[SPANS.iter().position(|v| *v == s.range * 2.0).map_or(0, |i| (i + 1) % SPANS.len())] / 2.0);
    };
    let light = Theme::get().light;
    let recolour = move |e: web_sys::MouseEvent| {
        let mut items: Vec<_> = colours::SCHEMES
            .iter()
            .map(|c| {
                let current = session.state.with_untracked(|s| s.uses_scheme(c.key));
                item(format!("{}{}", c.name, if current { " (current)" } else { "" }), c.hint, move || session.change(|s| s.apply_scheme(c.key)))
            })
            .collect();
        items.push(item("Custom colours…", "Choose each curve's colour yourself", move || custom_colours(session, overlay, light)));
        overlay.pop_menu(&event_target(&e), items);
    };
    view! {
        <div class="menu" id="viewMenu" hidden=move || !overlay.menu_open("view") on:click=|e| e.stop_propagation()>
            <label class="mrow">
                <span>"Smoothing"</span>
                <select
                    id="smoothSel" prop:value=move || smooth.get()
                    on:change=move |e| session.change(|s| s.smooth = event_target_value(&e).parse().unwrap_or(0.0))
                >
                    <option value="0">"Raw"</option>
                    <option value="24">"1/24 octave"</option>
                    <option value="12">"1/12 octave"</option>
                    <option value="6">"1/6 octave"</option>
                    <option value="3">"1/3 octave"</option>
                </select>
            </label>
            <div class="mrow">
                <span>"Vertical scale"</span>
                <button class="btn" id="yScale" title="The total number of dB shown (Ctrl+wheel on the graph also works)" on:click=next_span>
                    {move || format!("{} dB", span.get())}
                </button>
            </div>
            <div class="mrow">
                <span>"Compensate for the target"</span>
                <Toggle
                    id="flatBtn" title="Flatten the target and show measurements relative to it" on=of(|s| s.flat && s.target.is_some())
                    disabled=Signal::derive(move || !has_target.get()) press=move || session.change(|s| s.flat = !s.flat)
                />
            </div>
            <div class="mrow">
                <span>"Curve labels"</span>
                <Toggle id="lblBtn" on=of(|s| s.labels) press=move || session.change(|s| s.labels = !s.labels)/>
            </div>
            <div class="mrow">
                <span>"Preference bounds"</span>
                <Toggle
                    id="tolBtn" title="The site's preference bounds around its diffuse-field curve. Needs a squig.link site that publishes them."
                    on=of(|s| s.show_bounds && s.fitting_bounds().is_some())
                    text=Signal::derive(move || match (bounds.get(), session.state.with(|s| s.show_bounds)) {
                        (false, _) => "Load",
                        (_, true) => "On",
                        _ => "Off",
                    })
                    press=move || {
                        if bounds.get_untracked() {
                            session.change(|s| s.show_bounds = !s.show_bounds);
                        } else {
                            squig.load_bounds();
                        }
                    }
                />
            </div>
            <div class="mrow">
                <button class="btn" id="recolor" title="Step every measurement to the next colour" on:click=recolour>"Recolour curves"</button>
                <button class="btn" id="shot" title="Copy the graph to the clipboard as an image" on:click=move |_| copy_graph(overlay)>
                    "Copy graph image"
                </button>
            </div>
        </div>
    }
}

/// Pick a colour for each curve, with a warning beside the ones that would be hard to read.
fn custom_colours(session: Session, overlay: Overlay, light: Memo<bool>) {
    let groups = session.state.with_untracked(|s| s.colour_groups());
    if groups.is_empty() {
        return overlay.toast("Load a headphone first");
    }
    let body = move || {
        let rows = groups.clone().into_iter().enumerate().map(|(i, (name, members))| {
            let colour = RwSignal::new(session.state.with_untracked(|s| s.meas.get(members[0]).map(|m| m.color.clone()).unwrap_or_default()));
            let warning = move || colours::clash(&colour.get(), &Css::now().var("--red"), light.get()).unwrap_or("");
            let pick = move |e| {
                colour.set(event_target_value(&e));
                session.change(|s| s.set_custom_colour(&members, &colour.get_untracked()));
            };
            view! {
                <div class="crow2">
                    <input type="color" data-i=i prop:value=move || colour.get() on:input=pick/>
                    <span class="nm">{name}</span>
                    <span class="warnc" id=format!("cw{i}")>{warning}</span>
                </div>
            }
        });
        view! {
            <p class="note">"Pick a colour for each curve. Colours are adjusted for the light theme automatically."</p>
            {rows.collect_view()}
        }
    };
    let dialog = Dialog { title: "Custom curve colours".into(), body: body.into(), buttons: vec![primary("Done", "")], ..Dialog::default() };
    spawn_local(async move {
        overlay.ask(dialog).await;
    });
}

fn copy_graph(overlay: Overlay) {
    spawn_local(async move {
        let done = to_clipboard().await.is_ok();
        overlay.toast(if done { "Graph copied to the clipboard" } else { "Could not copy the graph" });
    });
}
async fn to_clipboard() -> Result<(), JsValue> {
    let failed = || JsValue::from("no picture");
    let cv: HtmlCanvasElement = dom::document().get_element_by_id("cv").ok_or_else(failed)?.dyn_into()?;
    let image = copy_image(&cv).ok_or_else(failed)?;
    let blob = JsFuture::from(js_sys::Promise::new(&mut |give, _| {
        let _ = image.to_blob(&give);
    }));
    let blob: Blob = blob.await?.dyn_into()?;
    let kinds = js_sys::Object::new();
    js_sys::Reflect::set(&kinds, &"image/png".into(), &blob)?;
    let item = web_sys::ClipboardItem::new_with_record_from_str_to_blob_promise(&kinds)?;
    JsFuture::from(dom::window().navigator().clipboard().write(&js_sys::Array::of1(&item))).await?;
    Ok(())
}
