use crate::{model::state::State, session::Session, squig::Squig};
use leptos::prelude::*;

/// The targets of the last squig.link site, by group, under the graph.
#[component]
pub fn TargetStrip() -> impl IntoView {
    let (session, squig) = (Session::get(), Squig::get());
    let targets = Memo::new(move |_| session.state.with(State::site_targets));
    let chosen = Memo::new(move |_| session.state.with(|s| s.target.as_ref().map(|t| t.name.clone())));
    let groups = move || {
        let all = targets.get();
        let mut names: Vec<String> = Vec::new();
        for t in &all {
            if !names.contains(&t.group) {
                names.push(t.group.clone());
            }
        }
        let button = move |name: String| {
            let (own, to) = (name.clone(), name.clone());
            let class = move || if chosen.with(|c| c.as_ref() == Some(&own)) { "on" } else { "" };
            view! { <button class=class on:click=move |_| squig.pick_target(to.clone())>{name}</button> }
        };
        let group = |g: String| {
            let title = if g.is_empty() { "Targets" } else { &g }.to_uppercase();
            let buttons = all.iter().filter(|t| t.group == g).map(|t| button(t.name.clone())).collect_view();
            view! { <div class="tg"><label>{format!("{title} TARGETS:")}</label>{buttons}</div> }
        };
        names.into_iter().map(group).collect_view()
    };
    view! { <div class="tgtstrip" id="tgtStrip" style:display=move || if targets.with(Vec::is_empty) { "none" } else { "" }>{groups}</div> }
}
