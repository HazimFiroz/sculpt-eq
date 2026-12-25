use crate::model::config::Phone;
use crate::squig::{database_name, Squig};
use leptos::prelude::*;

/// Longer lists take too long to draw; searching narrows them down.
const MOST_ROWS: usize = 300;

/// The inside of the squig.link dialog: address, databases, headphones and targets.
#[component]
pub fn SquigBrowser(squig: Squig) -> impl IntoView {
    let suggestions = move || {
        let all = squig.sites.get();
        all.iter().flat_map(|s| s.suggestions()).map(|(value, label)| view! { <option value=value label=label></option> }).collect_view()
    };
    let databases = move || {
        let all = squig.databases.get();
        let button = |url: String| {
            let (name, own) = (database_name(&url), url.clone());
            let class = move || if squig.database.with(|d| d.as_ref() == Some(&own)) { "pri" } else { "" };
            view! { <button class=class on:click=move |_| squig.load(Some(url.clone()))>{name}</button> }
        };
        (!all.is_empty()).then(|| view! { <label>"DATABASES ON THIS SITE"</label> {all.into_iter().map(button).collect_view()} })
    };
    let phones = move || {
        let (all, search) = (squig.phones.get(), squig.search.get().to_lowercase());
        let words: Vec<&str> = search.split_whitespace().collect();
        let hits: Vec<_> = all.iter().filter(|p| words.iter().all(|w| p.search.contains(w))).collect();
        let note = match hits.len() {
            0 if !all.is_empty() => Some("No matches in this database. Check the other databases above.".to_string()),
            n if n > MOST_ROWS => Some(format!("Showing {MOST_ROWS} of {n} — type to narrow it down")),
            _ => None,
        };
        let row = |p: &Phone| {
            let (p, title) = (p.clone(), p.title.clone());
            let variant = Some(p.variant.clone()).filter(|v| !v.is_empty()).map(|v| view! { " " <span>{v}</span> });
            let (own, add) = (p.clone(), p);
            let pick = move |_| if squig.aiming.get_untracked() { squig.aim_for_phone(add.clone()) } else { squig.add_phone(add.clone()) };
            let aim = move || (!squig.aiming.get()).then(|| {
                let p = own.clone();
                view! {
                    <button
                        class="aim" title="Make this headphone the target, to EQ yours to sound like it"
                        on:click=move |e| {
                            e.stop_propagation();
                            squig.aim_for_phone(p.clone());
                        }
                    >"Use as target"</button>
                }
            });
            view! { <div class="sqrow" on:click=pick><b>{title}</b>{variant}{aim}</div> }
        };
        view! {
            {hits.into_iter().take(MOST_ROWS).map(row).collect_view()}
            {note.map(|n| view! { <div class="sqmore">{n}</div> })}
        }
    };
    let targets = move || {
        let all = squig.targets.get();
        let button = |name: String| {
            let label = name.clone();
            view! { <button on:click=move |_| squig.use_target(name.clone())>{label}</button> }
        };
        (!all.is_empty()).then(|| view! { <label>"TARGETS"</label> {all.into_iter().map(|t| button(t.name)).collect_view()} })
    };
    view! {
        <Show when=move || squig.aiming.get()>
            <p>"Auto-EQ will make your headphone sound like the one you pick. Both should be from the same database, so stay on this one."</p>
        </Show>
        <p>
            "Type a site's name (for example " <code>"kr0mka"</code> ", or " <code>"aden headphones"</code>
            " for a specific database), or paste its address."
        </p>
        <div class="row">
            <input
                type="text" id="sqUrl" list="sqSites" placeholder="kr0mka" autocomplete="off" prop:value=move || squig.address.get()
                on:input=move |e| squig.address.set(event_target_value(&e))
                on:keydown=move |e| {
                    e.stop_propagation();
                    if e.key() == "Enter" {
                        squig.load(None);
                    }
                }
            />
            <button class="pri" id="sqLoad" on:click=move |_| squig.load(None)>"Load"</button>
        </div>
        <datalist id="sqSites">{suggestions}</datalist>
        <div class="sqdbs" id="sqDbs">{databases}</div>
        <div class="row">
            <input
                type="text" id="sqSearch" placeholder="Search models (e.g. sennheiser 580)…" prop:value=move || squig.search.get()
                on:input=move |e| squig.search.set(event_target_value(&e)) on:keydown=|e| e.stop_propagation()
            />
        </div>
        <div class="sqlist" id="sqList">{phones}</div>
        <div class="sqtg" id="sqTargets">{targets}</div>
        <div class="sqtg" id="sqComp"></div>
        <p id="sqStatus">{move || squig.status.get()}</p>
    }
}
