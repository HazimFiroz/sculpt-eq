use crate::dom;
use leptos::{html, prelude::*};

/// A field that follows `text`, except while the user is typing in it; Enter or leaving the field hands what was typed
/// to `commit`, and then the field shows what the app made of it. Keys typed here don't reach the app's shortcuts.
#[component]
pub fn Field(
    #[prop(into)] text: Signal<String>,
    commit: impl Fn(String) + 'static,
    #[prop(optional)] class: Option<&'static str>,
    #[prop(optional)] id: Option<&'static str>,
    #[prop(optional, into)] label: Option<String>,
    #[prop(optional)] title: Option<&'static str>,
    #[prop(optional)] placeholder: Option<&'static str>,
    /// The input's `type`, and for numbers its smallest and largest value.
    #[prop(optional)]
    kind: Option<&'static str>,
    #[prop(optional)] range: Option<(&'static str, &'static str)>,
    #[prop(optional, into)] disabled: Signal<bool>,
    /// Focusing the field selects its text.
    #[prop(optional)]
    select: bool,
) -> impl IntoView {
    let field = NodeRef::<html::Input>::new();
    let show = move |t: &str| {
        if let Some(f) = field.get_untracked().filter(|f| dom::document().active_element().as_ref() != Some(f)) {
            f.set_value(t);
        }
    };
    Effect::new(move |_| {
        field.track();
        text.with(|t| show(t));
    });
    view! {
        <input
            type=kind min=range.map(|r| r.0) max=range.map(|r| r.1) class=class id=id aria-label=label title=title placeholder=placeholder node_ref=field disabled=move || disabled.get()
            on:focus=move |_| {
                if let Some(f) = field.get_untracked().filter(|_| select) {
                    f.select();
                }
            }
            on:change=move |e| {
                commit(event_target_value(&e));
                text.with_untracked(|t| show(t));
            }
            on:blur=move |_| {
                // the field no longer has the focus, so whatever was refused goes away
                if let Some(f) = field.get_untracked() {
                    text.with_untracked(|t| f.set_value(t));
                }
            }
            on:keydown=move |e| {
                e.stop_propagation();
                if e.key() == "Enter" {
                    if let Some(f) = field.get_untracked() {
                        let _ = f.blur();
                    }
                }
            }
        />
    }
}

/// A number with its unit beside it.
#[component]
pub fn NumField(
    id: &'static str,
    label: &'static str,
    unit: &'static str,
    #[prop(into)] text: Signal<String>,
    commit: impl Fn(String) + 'static,
) -> impl IntoView {
    view! {
        <span class="fld">
            <Field class="num" id label text commit/>
            <span class="u">{unit}</span>
        </span>
    }
}
