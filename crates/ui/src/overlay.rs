//! What appears over the page: dialogs, the toast, and drop-down menus. Get it with `Overlay::get()`.

use crate::dom;
use futures::channel::oneshot;
use leptos::leptos_dom::helpers::TimeoutHandle;
use leptos::{ev, html, prelude::*};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, HtmlElement, HtmlInputElement, KeyboardEvent};

#[derive(Default)]
pub struct Dialog {
    pub title: String,
    pub body: ViewFn,
    pub buttons: Vec<Button>,
    /// A text field with this content. Enter in it, or the primary button, answers with the text.
    pub input: Option<String>,
    pub wide: bool,
    /// Work in progress: clicking beside it doesn't close it.
    pub sticky: bool,
    /// A question to ask before cancelling, if something would be lost.
    pub before_cancel: Option<Arc<dyn Fn() -> Option<Dialog> + Send + Sync>>,
}
#[derive(Clone)]
pub struct Button {
    pub label: String,
    /// What the dialog answers; `None` cancels.
    pub answer: Option<&'static str>,
    pub primary: bool,
}
pub fn cancel(label: &str) -> Button {
    Button { label: label.into(), answer: None, primary: false }
}
pub fn choice(label: impl Into<String>, answer: &'static str) -> Button {
    Button { label: label.into(), answer: Some(answer), primary: false }
}
pub fn primary(label: impl Into<String>, answer: &'static str) -> Button {
    Button { primary: true, ..choice(label, answer) }
}

#[derive(Clone)]
struct Open {
    id: usize,
    dialog: Arc<Dialog>,
    answer: Arc<Mutex<Option<oneshot::Sender<Option<String>>>>>,
}

#[derive(Clone, Copy)]
pub struct Overlay {
    dialogs: RwSignal<Vec<Open>>,
    count: StoredValue<usize>,
    message: RwSignal<String>,
    showing: RwSignal<bool>,
    toast_timer: StoredValue<Option<TimeoutHandle>>,
    menu: RwSignal<Option<&'static str>>,
    pop: RwSignal<Option<Pop>>,
}

impl Overlay {
    /// Call once, inside the app's root component.
    pub fn start() -> Self {
        let o = Overlay {
            dialogs: RwSignal::new(Vec::new()),
            count: StoredValue::new(0),
            message: RwSignal::new(String::new()),
            showing: RwSignal::new(false),
            toast_timer: StoredValue::new(None),
            menu: RwSignal::new(None),
            pop: RwSignal::new(None),
        };
        provide_context(o);
        // Escape cancels the top dialog and goes no further; without a dialog it closes the menu
        dom::on_keydown_first(move |e| {
            if e.key() != "Escape" {
                return;
            }
            o.pop.set(None);
            if let Some(id) = o.dialogs.with_untracked(|d| d.last().map(|d| d.id)) {
                e.prevent_default();
                e.stop_immediate_propagation();
                o.cancel(id);
            } else {
                o.close_menu();
            }
        });
        let _ = window_event_listener(ev::click, move |_| o.close_menu());
        o
    }
    pub fn get() -> Self {
        expect_context()
    }

    /// Show a dialog and wait for its answer. Cancel, Escape and a click beside it give `None`.
    pub async fn ask(self, dialog: Dialog) -> Option<String> {
        let back = dom::document().active_element().and_then(|e| e.dyn_into::<HtmlElement>().ok());
        let (tx, rx) = oneshot::channel();
        self.count.update_value(|n| *n += 1);
        let open = Open { id: self.count.get_value(), dialog: Arc::new(dialog), answer: Arc::new(Mutex::new(Some(tx))) };
        self.dialogs.update(|d| d.push(open));
        let answer = rx.await.ok().flatten();
        if let Some(b) = back.filter(|b| b.is_connected()) {
            let _ = b.focus();
        }
        answer
    }
    fn close(self, id: usize, answer: Option<String>) {
        let mut open = None;
        self.dialogs.update(|d| open = d.iter().position(|x| x.id == id).map(|i| d.remove(i)));
        if let Some(tx) = open.and_then(|o| o.answer.lock().ok()?.take()) {
            let _ = tx.send(answer);
        }
    }
    /// Close without an answer, unless there is something to lose and the user stays.
    fn cancel(self, id: usize) {
        let dialog = self.dialogs.with_untracked(|d| d.iter().find(|d| d.id == id).map(|d| d.dialog.clone()));
        let Some(question) = dialog.and_then(|d| d.before_cancel.as_ref()?()) else { return self.close(id, None) };
        spawn_local(async move {
            if self.ask(question).await.is_some() {
                self.close(id, None);
            }
        });
    }
    /// Close the top dialog with this answer.
    pub fn answer(self, answer: &str) {
        if let Some(id) = self.dialogs.with_untracked(|d| d.last().map(|d| d.id)) {
            self.close(id, Some(answer.into()));
        }
    }
    /// There is a dialog on top of another one.
    pub fn nested(self) -> bool {
        self.dialogs.with_untracked(|d| d.len() > 1)
    }
    pub fn dialog_open(self) -> bool {
        self.dialogs.with_untracked(|d| !d.is_empty())
    }

    /// A short message near the top, for 2.6 seconds.
    pub fn toast(self, text: impl Into<String>) {
        self.message.set(text.into());
        self.showing.set(true);
        if let Some(t) = self.toast_timer.get_value() {
            t.clear();
        }
        self.toast_timer.set_value(set_timeout_with_handle(move || self.showing.set(false), Duration::from_millis(2600)).ok());
    }

    /// Open a small menu under a button.
    pub fn pop_menu(self, under: &Element, items: Vec<Item>) {
        let r = under.get_bounding_client_rect();
        self.pop.set(Some(Pop { left: r.left(), top: r.bottom() + 4.0, items }));
    }

    /// Open a menu, or close it if it is the open one. Only one is open at a time.
    pub fn toggle_menu(self, name: &'static str) {
        self.menu.update(|m| *m = if *m == Some(name) { None } else { Some(name) });
    }
    pub fn menu_open(self, name: &'static str) -> bool {
        self.menu.get() == Some(name)
    }
    fn close_menu(self) {
        if self.menu.get_untracked().is_some() {
            self.menu.set(None);
        }
    }
}

/// A choice in a menu opened with `Overlay::pop_menu`.
#[derive(Clone)]
pub struct Item {
    pub label: String,
    pub hint: &'static str,
    pub act: Arc<dyn Fn() + Send + Sync>,
}
pub fn item(label: impl Into<String>, hint: &'static str, act: impl Fn() + Send + Sync + 'static) -> Item {
    Item { label: label.into(), hint, act: Arc::new(act) }
}
#[derive(Clone)]
struct Pop {
    left: f64,
    top: f64,
    items: Vec<Item>,
}

/// The open menu. Pressing anywhere else closes it.
#[component]
fn PopMenu(pop: Pop) -> impl IntoView {
    let o = Overlay::get();
    let shell = NodeRef::<html::Div>::new();
    let away = window_event_listener(ev::pointerdown, move |e| {
        let inside = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()).is_some_and(|t| shell.get_untracked().is_some_and(|s| s.contains(Some(&t))));
        if !inside {
            o.pop.set(None);
        }
    });
    on_cleanup(move || away.remove());
    let items = pop.items.into_iter().map(|i| {
        let act = i.act;
        let choose = move |_| {
            o.pop.set(None);
            act();
        };
        view! { <button on:click=choose><b>{i.label}</b><span>{i.hint}</span></button> }
    });
    view! {
        <div class="pmenu" node_ref=shell style:left=format!("{}px", pop.left) style:top=format!("{}px", pop.top)>
            {items.collect_view()}
        </div>
    }
}

/// `#modalRoot` and `#toast`, over the page.
#[component]
pub fn OverlayRoot() -> impl IntoView {
    let o = Overlay::get();
    view! {
        <div id="modalRoot">
            <For each=move || o.dialogs.get() key=|d| d.id let:open>
                <DialogBox open/>
            </For>
        </div>
        <div id="toast" role="status" aria-live="polite" class=move || if o.showing.get() { "show" } else { "" }>
            {move || o.message.get()}
        </div>
        {move || o.pop.get().map(|pop| view! { <PopMenu pop/> })}
    }
}

#[component]
fn DialogBox(open: Open) -> impl IntoView {
    let o = Overlay::get();
    let Open { id, dialog, .. } = open;
    let heading = format!("mdlh{id}");
    let (shell, field, main) = (NodeRef::<html::Div>::new(), NodeRef::<html::Input>::new(), NodeRef::<html::Div>::new());
    set_timeout(
        move || {
            if let Some(f) = field.get_untracked() {
                let _ = f.focus();
                f.select();
            } else if let Some(m) = main.get_untracked() {
                let first = m.query_selector(".pri").ok().flatten().or_else(|| m.query_selector("button").ok().flatten());
                if let Some(b) = first.and_then(|b| b.dyn_into::<HtmlElement>().ok()) {
                    let _ = b.focus();
                }
            }
        },
        Duration::from_millis(30),
    );
    let text = move || field.get_untracked().map(|f| f.value());
    let sticky = dialog.sticky;
    let has_input = dialog.input.is_some();
    let buttons = dialog.buttons.iter().cloned().map(|b| {
        let press = move |_| match b.answer {
            _ if b.primary && has_input => o.close(id, text()),
            Some(a) => o.close(id, Some(a.into())),
            None => o.cancel(id),
        };
        view! { <button class=if b.primary { "pri" } else { "" } on:click=press>{b.label}</button> }
    });
    view! {
        <div
            class="ovl" node_ref=shell
            on:mousedown=move |e| {
                if !sticky && e.target() == shell.get_untracked().map(|s| s.unchecked_into()) {
                    o.cancel(id);
                }
            }
            on:keydown=move |e| {
                if let Some(s) = shell.get_untracked() {
                    keep_tab_inside(&s, &e);
                }
            }
        >
            <div class=if dialog.wide { "mdl wide" } else { "mdl" } role="dialog" aria-modal="true" aria-labelledby=heading.clone()>
                <h3 id=heading.clone()>{dialog.title.clone()}</h3>
                <div class="body">{dialog.body.run()}</div>
                {dialog.input.clone().map(|t| {
                    view! {
                        <input
                            type="text" node_ref=field prop:value=t
                            on:keydown=move |e| if e.key() == "Enter" { o.close(id, text()) }
                        />
                    }
                })}
                <div class="btns" node_ref=main>{buttons.collect_view()}</div>
            </div>
        </div>
    }
}

fn keep_tab_inside(dialog: &Element, e: &KeyboardEvent) {
    if e.key() != "Tab" {
        return;
    }
    let Ok(all) = dialog.query_selector_all("button,input,select,textarea,[tabindex]:not([tabindex=\"-1\"])") else { return };
    let usable: Vec<HtmlElement> = (0..all.length())
        .filter_map(|i| all.get(i)?.dyn_into::<HtmlElement>().ok())
        .filter(|x| !x.has_attribute("disabled") && x.offset_parent().is_some())
        .collect();
    let (Some(first), Some(last)) = (usable.first(), usable.last()) else { return };
    let now = dom::document().active_element();
    let at = |x: &HtmlElement| now.as_ref() == Some(x.unchecked_ref::<Element>());
    let to = match e.shift_key() {
        true if at(first) => last,
        false if at(last) => first,
        _ => return,
    };
    e.prevent_default();
    let _ = to.focus();
}

/// True while the user is typing in a field or choosing from a list, where shortcuts must not act.
pub fn in_a_field(e: &web_sys::Event) -> bool {
    e.target().and_then(|t| t.dyn_into::<Element>().ok()).is_some_and(|t| t.is_instance_of::<HtmlInputElement>() || t.tag_name() == "SELECT")
}
