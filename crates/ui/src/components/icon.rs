use leptos::prelude::*;

/// An icon from the set in `index.html`: `<Icon name="play"/>` shows `#i-play`.
#[component]
pub fn Icon(#[prop(into)] name: Signal<&'static str>, #[prop(optional)] class: &'static str) -> impl IntoView {
    view! {
        <svg class=format!("ic {class}").trim_end().to_string() aria-hidden="true">
            <use_ href=move || format!("#i-{}", name.get())></use_>
        </svg>
    }
}
