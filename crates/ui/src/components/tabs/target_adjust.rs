use crate::components::num_field::Field;
use crate::model::js::{parse_num, round, short, to_fixed};
use crate::model::state::Adjust;
use crate::session::Session;
use leptos::prelude::*;
use serde_json::{json, Value};

/// The target's adjustments: one slider per filter, the site's presets, and a way back to its defaults.
#[component]
pub fn TargetAdjust() -> impl IntoView {
    let session = Session::get();
    let adj = Memo::new(move |_| session.state.with(|s| s.target.as_ref().map(|t| t.adj.clone()).unwrap_or_default()));
    let change = move |f: &dyn Fn(&mut Adjust)| session.change(|s| s.target.iter_mut().for_each(|t| f(&mut t.adj)));
    // the settings on offer and the filters only change with the target
    let settings = Memo::new(move |_| adj.with(Adjust::settings));
    let filters = Memo::new(move |_| adj.with(|a| a.f.clone()));
    let default = Memo::new(move |_| adj.with(Adjust::site_default));
    let current = Memo::new(move |_| adj.with(|a| settings.with(|all| all.iter().position(|(_, s)| a.is(s)))));
    let choose = move |e| {
        if let Some((_, to)) = event_target_value(&e).parse::<usize>().ok().and_then(|i| settings.with_untracked(|s| s.get(i).cloned())) {
            change(&|a| a.set(&to));
        }
    };
    view! {
        <div class="frow tadj">
            <label>"Adjust"</label>
            {move || view! {
                <select id="tSet" aria-label="Target adjustments" prop:value=move || current.get().map_or(String::new(), |i| i.to_string()) on:change=choose>
                    {settings.get().into_iter().enumerate().map(|(i, (name, _))| view! { <option value=i>{name}</option> }).collect_view()}
                    <option value="" hidden=move || current.get().is_some()>"Custom"</option>
                </select>
            }}
            <button
                id="tReset" disabled=move || adj.with(|a| default.with(|d| a.is(d))) on:click=move |_| change(&|a| a.set(&default.get_untracked()))
                title=move || if default.with(Value::is_null) { "Set every adjustment to 0" } else { "Go back to the adjustments this site uses for the target" }
            >"Reset"</button>
        </div>
        {move || filters.get().into_iter().enumerate().map(|(i, f)| view! { <Row i f adj/> }).collect_view()}
        <p class="note">
            "Changes the target curve and what Auto-EQ aims for, like the same settings on squig.link. To tilt the sound itself, use "
            <button class="lnk2" id="goTilt" on:click=move |_| session.change(|s| s.tab = "tone".into())>"Tilt EQ on the Tone tab"</button>
        </p>
    }
}

#[component]
fn Row(i: usize, f: Value, adj: Memo<Adjust>) -> impl IntoView {
    let session = Session::get();
    let (id, name) = (f["id"].as_str().unwrap_or_default().to_string(), f["name"].as_str().unwrap_or_default().to_string());
    let tilt = f["t"] == "TILT";
    // the slider's end, the field's limit, steps per dB and decimals
    let (end, limit, steps, decimals) = if tilt { ("3", 3.0, 100.0, 2) } else { ("15", 20.0, 10.0, 1) };
    let id = StoredValue::new(id);
    let gain = Memo::new(move |_| adj.with(|a| id.with_value(|id| a.v.get(id).and_then(Value::as_f64)).unwrap_or(0.0)));
    let put = move |v: f64| {
        let v = (round(v * steps) / steps).clamp(-limit, limit);
        session.change(|s| {
            if let Some(t) = &mut s.target {
                let id = id.get_value();
                if v == 0.0 { t.adj.v.remove(&id) } else { t.adj.v.insert(id, json!(v)) };
            }
        });
    };
    let home = Memo::new(move |_| adj.with(|a| id.with_value(|id| a.site_default()["v"][id].as_f64())).unwrap_or(0.0));
    let default = move || home.get_untracked();
    let hz = (!tilt).then(|| {
        let text = move || match adj.with(|a| a.hz_of(&f)) {
            h if h >= 1000.0 => format!("{} kHz", short(h / 1000.0, 2)),
            h => format!("{} Hz", round(h)),
        };
        view! { " "<small>{text}</small> }
    });
    view! {
        <div class="frow tadj" data-i=i>
            <label>{name.clone()}{hz}</label>
            <input
                type="range" aria-label=name.clone() min=format!("-{end}") max=end step=if tilt { "0.05" } else { "0.1" } prop:value=move || gain.get().to_string()
                on:input=move |e| put(event_target_value(&e).parse().unwrap_or(0.0)) on:dblclick=move |_| put(default())
                class:home=move || gain.get() == home.get() title="Right-click to reset" on:contextmenu=crate::dom::instead(move || put(default()))
            />
            <span class="fld">
                <Field
                    class="num" label=name.clone() text=Signal::derive(move || to_fixed(gain.get(), decimals))
                    commit=move |t: String| if let Some(v) = parse_num(&t) { put(v) }
                />
                <span class="u">{if tilt { "dB/oct" } else { "dB" }}</span>
            </span>
        </div>
    }
}

impl Adjust {
    /// The site's own setting for this target; null when it has none.
    fn site_default(&self) -> Value {
        self.site.get("def").cloned().unwrap_or_default()
    }
    /// Every named setting: the site's default, nothing at all, and the site's presets.
    fn settings(&self) -> Vec<(String, Value)> {
        let default = Some(self.site_default()).filter(|d| !d.is_null()).map(|d| ("Site default".to_string(), d));
        let presets = self.site.get("presets").and_then(Value::as_array).into_iter().flatten();
        let named = presets.map(|p| (p["name"].as_str().unwrap_or_default().to_string(), p.clone()));
        default.into_iter().chain([("No adjustments".into(), Value::Null)]).chain(named).collect()
    }
}
