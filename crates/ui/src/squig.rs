//! Browsing squig.link databases and downloading from them. The dialog is `components/squig_browser.rs`.

use crate::model::config::{self, Paths, Phone};
use crate::model::import::Origin;
use crate::model::js::text_of;
use crate::model::site::{find_site, known_sites, BoundsFiles, KnownSite, SiteTarget};
use crate::model::state::{Adjust, Bounds, State};
use crate::overlay::{cancel, choice, primary, Dialog, Overlay};
use crate::{components::squig_browser::SquigBrowser, dom, session::Session, store, tauri};
use futures::future::{join, join_all};
use indexmap::IndexSet;
use leptos::prelude::*;
use sculpt_dsp::grid;
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use wasm_bindgen_futures::spawn_local;
use web_sys::Url;

const FIRST_SITE: &str = "https://kr0mka.squig.link/";
const ALL_SITES: &str = "https://squig.link/squigsites.json";
/// Folders databases are usually in.
const USUAL_FOLDERS: [&str; 4] = ["iems/", "iem/", "headphones/", "earbuds/"];
/// Possible databases to try on one site.
const MOST_CANDIDATES: usize = 24;

type Points = Vec<(f64, f64)>;

// ---------------- addresses and downloads ----------------

async fn get(url: &str) -> Result<String, String> {
    let r = tauri::invoke("fetch_text", &json!({ "url": url })).await?;
    match r["ok"] == true {
        true => Ok(text_of(&r["text"])),
        false => Err(Some(text_of(&r["error"])).filter(|e| !e.is_empty()).unwrap_or("request failed".into())),
    }
}
fn resolve(path: &str, base: &str) -> Option<Url> {
    Url::new_with_base(path, base).ok()
}
fn encode(s: &str) -> String {
    js_sys::encode_uri_component(s).into()
}
/// A text file of the database, given without its extension.
fn file_url(path: &str, base: &str) -> Option<String> {
    let path = path.split('/').map(encode).collect::<Vec<_>>().join("/");
    Some(resolve(&(path + ".txt"), base)?.href())
}
/// The folder of whatever address was pasted, always over https.
fn folder_of(address: &str) -> Option<String> {
    let a = address.trim();
    let has_scheme = ["http://", "https://"].iter().any(|s| a.get(..s.len()).is_some_and(|start| start.eq_ignore_ascii_case(s)));
    let url = Url::new(&if has_scheme { a.to_string() } else { format!("https://{a}") }).ok()?;
    let mut path = url.pathname();
    let last = path.rfind('/').map_or(0, |i| i + 1);
    let is_file = path[last..].rsplit_once('.').is_some_and(|(_, end)| !end.is_empty() && end.chars().all(|c| c.is_ascii_alphanumeric()));
    if is_file {
        path.truncate(last);
    }
    if !path.ends_with('/') {
        path.push('/');
    }
    Some(format!("https://{}{path}", url.host()))
}
fn origin(url: &str) -> String {
    Url::new(url).map(|u| u.origin() + "/").unwrap_or_default()
}
/// "/iem/5128/" reads "iem 5128".
pub fn database_name(url: &str) -> String {
    let path = Url::new(url).map(|u| u.pathname()).unwrap_or_default();
    let name = path.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    if name.is_empty() { "main".into() } else { name }
}

/// The first of these files that has a frequency response.
async fn first_curve(urls: impl IntoIterator<Item = Option<String>>) -> Option<Points> {
    for url in urls.into_iter().flatten() {
        if let Ok(text) = get(&url).await {
            let points = grid::parse_fr(&text);
            if points.len() > 10 {
                return Some(points);
            }
        }
    }
    None
}

/// A database's configuration, wherever the site keeps it.
async fn site_config(base: &str) -> Option<String> {
    let try_file = |url: String| async move { get(&url).await.ok().filter(|c| config::is_config(c)) };
    if let Some(c) = try_file(format!("{base}config.js")).await {
        return Some(c);
    }
    if let Ok(html) = get(base).await {
        for script in config::scripts(&html) {
            if let Some(url) = resolve(&script, base) {
                if let Some(c) = try_file(url.href()).await {
                    return Some(c);
                }
            }
        }
    }
    try_file(format!("{base}assets/js/config.js")).await
}

/// Where one database keeps its measurements. Also what a preset remembers of it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Database {
    base: String,
    /// As shown to the user, such as "Earphones Archive (/headphones)".
    name: Option<String>,
    dir: String,
    sides: Vec<String>,
    samples: u32,
}
impl Database {
    /// From a preset or a measurement: `base`, `name`, `dir`, `sides` and `nSamples`.
    fn saved(v: &Value) -> Self {
        let texts = |v: &Value| v.as_array().into_iter().flatten().map(text_of).collect::<Vec<_>>();
        Database {
            base: text_of(&v["base"]),
            name: v["name"].as_str().map(String::from),
            dir: Some(text_of(&v["dir"])).filter(|d| !d.is_empty()).unwrap_or("data/".into()),
            sides: Some(texts(&v["sides"])).filter(|s| !s.is_empty()).unwrap_or_else(|| vec!["L".into(), "R".into()]),
            samples: v["nSamples"].as_u64().unwrap_or(0) as u32,
        }
    }
    /// The headphone as a preset remembers it.
    fn preset_curve(&self, p: &Phone) -> Value {
        json!({
            "site": { "base": self.base, "name": self.name, "dir": self.dir, "sides": self.sides, "nSamples": self.samples },
            "item": { "file": p.file, "name": p.name, "title": p.title, "variant": p.variant },
        })
    }
    fn origin_of(&self, p: &Phone) -> Origin {
        Origin {
            base: self.base.clone(),
            name: self.name.clone(),
            site: json!({ "dir": self.dir, "sides": self.sides, "nSamples": self.samples }),
            item: json!({ "file": p.file, "name": p.name, "title": p.title, "variant": p.variant }),
        }
    }
}

struct Curve {
    name: String,
    channel: String,
    points: Points,
}
#[derive(Default)]
struct Download {
    curves: Vec<Curve>,
    /// The most samples averaged into one curve.
    samples: usize,
    /// Files that weren't there.
    missing: Vec<String>,
}
/// Every channel of a headphone. Several samples of a channel are averaged.
async fn download(db: &Database, p: &Phone) -> Download {
    let mut out = Download::default();
    let several = db.sides.len() > 1;
    let url = |file: String| resolve(&format!("{}{}", db.dir, file), &db.base).map(|u| u.href());
    let title = p.full_title();
    for side in &db.sides {
        let mut found = Vec::new();
        // the numbered samples, or without any the file without a number
        for n in (1..=db.samples).map(Some).chain([None]) {
            if n.is_none() && !found.is_empty() {
                break;
            }
            let end = format!("{side}{}", n.map(|n| n.to_string()).unwrap_or_default());
            let files = [format!("{} {end}.txt", p.file), format!("{}_{end}.txt", p.file), format!("{}{end}.txt", p.file), format!("{} {end}.txt", p.name)];
            let urls = files.map(|f| url(encode(&f)));
            match first_curve(urls.clone()).await.filter(|c| c.len() >= 20) {
                Some(c) => found.push(c),
                None => out.missing.extend(urls.into_iter().flatten().next()),
            }
        }
        out.samples = out.samples.max(found.len());
        let points = match found.len() {
            0 => continue,
            1 => found.remove(0),
            _ => {
                let curves: Vec<_> = found.iter().map(|c| grid::grid_raw(c)).collect();
                let average = grid::amp_avg(&curves.iter().map(Vec::as_slice).collect::<Vec<_>>());
                grid::grid().iter().copied().zip(average).collect()
            }
        };
        let (name, channel) = if several { (format!("{title} {side}"), side.clone()) } else { (title.clone(), "both".into()) };
        out.curves.push(Curve { name, channel, points });
    }
    if out.curves.is_empty() {
        // some headphones have a single file without a channel
        if let Some(points) = first_curve([url(encode(&p.file) + ".txt")]).await.filter(|c| c.len() > 20) {
            out.curves.push(Curve { name: p.title.clone(), channel: "both".into(), points });
        }
    }
    out
}

/// What `State::site` keeps of a site: its targets, their adjustments and its preference bounds.
fn site_settings(base: &str, cfg: &str) -> Value {
    let Paths { dir, target_dirs, .. } = config::paths(cfg);
    json!({
        "base": base, "dir": dir, "tdirs": target_dirs, "name": config::title(cfg).unwrap_or(base.into()), "targets": config::targets(cfg),
        "adjust": config::adjustments(cfg), "bounds": config::bounds(cfg),
    })
}
fn offers(site: &Value, target: &str) -> bool {
    site["targets"].as_array().is_some_and(|t| t.iter().any(|t| t["name"] == target))
}

async fn download_target(site: &Value, name: &str) -> Option<Points> {
    let base = text_of(&site["base"]);
    let mut dirs: Vec<String> = site["tdirs"].as_array().into_iter().flatten().map(text_of).collect();
    if dirs.is_empty() {
        let dir = text_of(&site["dir"]);
        dirs = vec![format!("{dir}targets/"), dir];
    }
    let paths = dirs.iter().flat_map(|d| [format!("{d}{name} Target"), format!("{d}{name}")]);
    first_curve(paths.map(|p| file_url(&p, &base)).collect::<Vec<_>>()).await
}

/// A folder counts as a database only if its phone book really loads: a site's front page can have a configuration without one.
async fn is_database(url: String) -> Option<String> {
    let cfg = site_config(&url).await?;
    let book: Value = serde_json::from_str(&get(&resolve(&config::paths(&cfg).phone_book, &url)?.href()).await.ok()?).ok()?;
    book.as_array().is_some_and(|b| !b.is_empty()).then_some(url)
}

// ---------------- the browser ----------------

/// The dialog's state. It outlives the dialog, so that a download still finishes after closing it.
#[derive(Clone, Copy)]
pub struct Squig {
    session: Session,
    overlay: Overlay,
    /// What is in the address field.
    pub address: RwSignal<String>,
    pub search: RwSignal<String>,
    pub phones: RwSignal<Arc<Vec<Phone>>>,
    pub targets: RwSignal<Vec<SiteTarget>>,
    /// The databases on this site, and the one that is open.
    pub databases: RwSignal<Vec<String>>,
    pub database: RwSignal<Option<String>>,
    pub status: RwSignal<String>,
    /// The dialog was opened to pick a headphone to match, not to add one.
    pub aiming: RwSignal<bool>,
    pub sites: RwSignal<Arc<Vec<KnownSite>>>,
    open: StoredValue<Database>,
    /// The number of the latest load: a newer one makes older ones give up.
    load: StoredValue<usize>,
    /// Every database found so far, by site, so the buttons don't change while switching between them.
    known: StoredValue<HashMap<String, BTreeSet<String>>>,
    last: StoredValue<String>,
}

impl Squig {
    /// Call once, inside the app's root component.
    pub fn start(session: Session, overlay: Overlay) -> Self {
        let s = Squig {
            session,
            overlay,
            address: RwSignal::default(),
            search: RwSignal::default(),
            phones: RwSignal::default(),
            targets: RwSignal::default(),
            databases: RwSignal::default(),
            database: RwSignal::default(),
            status: RwSignal::default(),
            aiming: RwSignal::default(),
            sites: RwSignal::default(),
            open: StoredValue::default(),
            load: StoredValue::default(),
            known: StoredValue::default(),
            last: StoredValue::new(store::load("squig").unwrap_or(FIRST_SITE.into())),
        };
        provide_context(s);
        s
    }
    pub fn get() -> Self {
        expect_context()
    }

    pub fn open(self) {
        self.show(false);
    }
    /// Pick a headphone to match, on the site the shown one was measured on.
    pub fn open_to_aim(self) {
        let site = self.session.state.with_untracked(|s| s.meas.iter().find(|m| m.on).and_then(|m| m.src.clone()));
        if let Some(site) = site.filter(|s| !s.is_empty()) {
            self.last.set_value(site);
        }
        self.show(true);
    }
    fn show(self, aiming: bool) {
        self.aiming.set(aiming);
        self.address.set(self.last.get_value());
        self.search.set(String::new());
        self.databases.set(Vec::new());
        let dialog = Dialog {
            title: if aiming { "Pick a headphone to match" } else { "squig.link database" }.into(),
            body: (move || view! { <SquigBrowser squig=self/> }).into(),
            buttons: vec![cancel("Close")],
            wide: true,
            ..Dialog::default()
        };
        let overlay = self.overlay;
        spawn_local(async move {
            overlay.ask(dialog).await;
        });
        spawn_local(async move {
            self.all_sites().await;
        });
        self.load(None);
    }
    async fn all_sites(self) -> Arc<Vec<KnownSite>> {
        if self.sites.with_untracked(|s| s.is_empty()) {
            if let Ok(text) = get(ALL_SITES).await {
                self.sites.set(Arc::new(known_sites(&text)));
            }
        }
        self.sites.get_untracked()
    }

    /// Open a database: this address, or what is in the address field.
    pub fn load(self, url: Option<String>) {
        self.load.update_value(|n| *n += 1);
        let load = self.load.get_value();
        // forget the previous site at once: its list and targets must not stay clickable
        self.open.set_value(Database::default());
        self.phones.set(Arc::default());
        self.targets.set(Vec::new());
        self.database.set(None);
        self.status.set("Loading…".into());
        spawn_local(async move {
            if let Err(Some(why)) = self.load_site(url, load).await {
                self.status.set(format!("Could not load that address: {why}"));
            }
        });
    }
    /// `Err(None)`: a newer load has taken over, or the status already says what is wrong.
    async fn load_site(self, url: Option<String>, load: usize) -> Result<(), Option<String>> {
        let current = || if self.load.get_value() == load { Ok(()) } else { Err(None) };
        let base = match url {
            Some(u) => folder_of(&u),
            None => self.typed_address().await,
        };
        current()?;
        let Some(base) = base else {
            self.status.set("Type a site name such as kr0mka, or paste an address.".into());
            return Err(None);
        };
        self.address.set(base.clone());
        let cfg = site_config(&base).await;
        current()?;
        let Some(cfg) = cfg else {
            let offline = !dom::window().navigator().on_line();
            return Err(Some(if offline {
                "you seem to be offline. Check your connection and try again".into()
            } else {
                "couldn't find this site's configuration. It may not be a standard squig.link graph tool, or its pages have changed".into()
            }));
        };
        let Paths { dir, phone_book, .. } = config::paths(&cfg);
        let book = match resolve(&phone_book, &base) {
            Some(u) => get(&u.href()).await,
            None => Err("the phone book's address is not valid".into()),
        };
        let book = match book {
            Ok(b) => b,
            Err(e) => {
                // a site's front page may have no phone book: offer its databases instead of failing
                let found = self.find_databases(&base, &cfg).await;
                current()?;
                if found.is_empty() {
                    return Err(Some(e));
                }
                self.databases.set(found);
                self.status.set("This is the site's front page, not a database. Pick one of its databases above.".into());
                return Err(None);
            }
        };
        current()?;
        let book: Value = serde_json::from_str(&book).map_err(|e| Some(format!("its phone book can't be read ({e})")))?;

        // everything has arrived, so this site becomes the current one
        let (phones, own_title) = (config::phones(&book), config::title(&cfg));
        let title = own_title.clone().unwrap_or(base.clone());
        let place = Url::new(&base).map(|u| (u.host(), u.pathname())).unwrap_or_default();
        let folder = place.1.strip_suffix('/').unwrap_or(&place.1);
        let label = own_title.unwrap_or(place.0) + &if folder.is_empty() { String::new() } else { format!(" ({folder})") };
        self.open.set_value(Database { base: base.clone(), name: Some(label), dir: dir.clone(), sides: config::channels(&cfg), samples: config::samples(&cfg) });
        self.last.set_value(base.clone());
        store::save("squig", &json!(base));
        self.status.set(format!("{title}: {} measurements. Click one to add it (left and right are added separately).", phones.len()));
        self.phones.set(Arc::new(phones));
        self.targets.set(config::targets(&cfg));
        let site = site_settings(&base, &cfg);
        self.session.change(|s| s.site = site);

        self.known.update_value(|k| {
            k.entry(origin(&base)).or_default().insert(base.clone());
        });
        let found = self.find_databases(&base, &cfg).await;
        current()?;
        let alone = found.len() < 2 && found.first() == Some(&base);
        self.databases.set(if alone { Vec::new() } else { found });
        self.database.set(Some(base));
        Ok(())
    }
    async fn typed_address(self) -> Option<String> {
        let typed = self.address.get_untracked().trim().to_string();
        if typed.contains(['/', '.', ':']) {
            return folder_of(&typed);
        }
        if typed.is_empty() {
            return None;
        }
        folder_of(&find_site(&typed, &self.all_sites().await)?)
    }
    /// Every database on the site: folders its pages and its configuration link to, and the usual ones.
    async fn find_databases(self, base: &str, cfg: &str) -> Vec<String> {
        let site = origin(base);
        let mut possible: IndexSet<String> = IndexSet::new();
        for folder in USUAL_FOLDERS {
            possible.insert(format!("{site}{folder}"));
            possible.extend(resolve(&format!("../{folder}"), base).map(|u| u.href()));
        }
        possible.extend(config::links(cfg).iter().filter_map(|l| Some(resolve(l, base)?.href())));
        let pages: IndexSet<&str> = [site.as_str(), base].into_iter().collect();
        for page in pages {
            let Ok(html) = get(page).await else { continue };
            for link in config::hrefs(&html) {
                let Some(u) = resolve(&link, page) else { continue };
                let path = u.pathname();
                if u.origin() + "/" == site && !config::is_file(&path) {
                    possible.insert(u.origin() + &path + if path.ends_with('/') { "" } else { "/" });
                }
            }
        }
        let known = |url: &String| self.known.with_value(|k| k.get(&site).is_some_and(|k| k.contains(url)));
        let possible = possible.into_iter().filter(|u| *u != site && !known(u)).take(MOST_CANDIDATES);
        let found = join_all(possible.map(is_database)).await;
        self.known.try_update_value(|k| {
            let all = k.entry(site).or_default();
            all.extend(found.into_iter().flatten());
            all.iter().cloned().collect()
        }).unwrap_or_default()
    }

    /// Download a headphone from the open database and add it to the graph.
    pub fn add_phone(self, p: Phone) {
        let db = self.open.get_value();
        spawn_local(async move {
            // curves from another database were measured on another rig, so they are never mixed silently
            let clash = self.session.state.with_untracked(|s| s.meas.iter().find(|m| m.src.as_ref() != Some(&db.base)).map(|m| (m.src.clone(), m.src_name.clone())));
            if let Some(clash) = clash {
                match self.ask_about_rigs(&p, &db, clash).await.as_deref() {
                    None => return self.status.set("Cancelled.".into()),
                    Some("replace") => self.session.change(|s| s.meas.retain(|m| m.src.as_ref() == Some(&db.base))),
                    _ => {}
                }
            }
            self.status.set(format!("Loading {}…", p.title));
            let got = download(&db, &p).await;
            let n = got.curves.len();
            self.status.set(if n > 0 {
                let averaged = if got.samples > 1 { format!(" (average of {} samples)", got.samples) } else { String::new() };
                format!("Added {n} measurement{}: {}{averaged}", if n > 1 { "s" } else { "" }, p.title)
            } else {
                format!("Could not download that measurement. Tried: {}", got.missing.first().map_or("", String::as_str))
            });
            self.session.change(|s| add_curves(s, &got.curves, db.origin_of(&p)));
        });
    }
    /// Download a headphone from the open database and make it the target.
    pub fn aim_for_phone(self, p: Phone) {
        let (db, aiming) = (self.open.get_value(), self.aiming.get_untracked());
        spawn_local(async move {
            let from = db.preset_curve(&p);
            if !self.same_rig(&p.full_title(), &from).await {
                return;
            }
            // picking was all the dialog was opened for
            if aiming {
                self.overlay.answer("");
            }
            let say = move |t: String| if aiming { self.overlay.toast(t) } else { self.status.set(t) };
            say(format!("Loading {}…", p.title));
            say(match self.download_aim(&db, &p, from).await {
                Some(next) => next,
                None => format!("Could not download {}", p.title),
            });
        });
    }
    /// Returns what to do next.
    async fn download_aim(self, db: &Database, p: &Phone, from: Value) -> Option<String> {
        let sides: Vec<_> = download(db, p).await.curves.iter().map(|c| grid::grid_from_pts(&c.points)).collect();
        (!sides.is_empty()).then(|| self.aim(&p.full_title(), &sides, from))
    }
    fn aim(self, name: &str, sides: &[Vec<f64>], from: Value) -> String {
        self.session.change(|s| s.aim_for_headphone(name, &sides.iter().map(Vec::as_slice).collect::<Vec<_>>(), from));
        let ready = self.session.state.with_untracked(|s| s.meas.iter().any(|m| m.on));
        format!("The target is now {name}. {}", if ready { "Press Auto-EQ to match it." } else { "Now add the headphone you use." })
    }
    /// Make a headphone on the graph the target.
    pub fn aim_for_loaded(self, i: usize) {
        let Some((name, sides, from)) = self.session.state.with_untracked(|s| {
            let members = s.headphones(false).into_iter().find(|g| g.contains(&i))?;
            let m = &s.meas[i];
            let empty = json!({ "site": { "base": m.src.clone().unwrap_or_default() } });
            Some((m.base_name().to_string(), members.iter().map(|&i| s.meas[i].data.clone()).collect::<Vec<_>>(), m.download().unwrap_or(empty)))
        }) else {
            return;
        };
        spawn_local(async move {
            if self.same_rig(&name, &from).await {
                self.overlay.toast(self.aim(&name, &sides, from));
            }
        });
    }
    /// Asks before matching a headphone measured on another rig than the shown one. `false` if the user cancels.
    async fn same_rig(self, name: &str, from: &Value) -> bool {
        let base = text_of(&from["site"]["base"]);
        let own = self.session.state.with_untracked(|s| {
            s.meas.iter().find(|m| m.on && m.base_name() != name && m.src.as_deref().unwrap_or("") != base).map(|m| m.base_name().to_string())
        });
        let Some(own) = own else { return true };
        let name = name.to_string();
        let body = move || view! {
            <p>
                <b>{name.clone()}</b>" and "<b>{own.clone()}</b>
                " come from different databases, so they may have been measured on different rigs. The EQ would also correct the difference between the rigs, which you don't hear."
            </p>
            <p>"For a good match, pick both from the same database."</p>
        };
        let buttons = vec![cancel("Cancel"), choice("Use it anyway", "use")];
        self.overlay.ask(Dialog { title: "Different measurement rig".into(), body: body.into(), buttons, ..Dialog::default() }).await.is_some()
    }
    async fn ask_about_rigs(self, p: &Phone, db: &Database, (src, name): (Option<String>, Option<String>)) -> Option<String> {
        let (title, here) = (p.title.clone(), db.name.clone().unwrap_or_default());
        let there = src.filter(|s| !s.is_empty()).map(|s| name.filter(|n| !n.is_empty()).unwrap_or(s));
        let body = move || {
            let have = match there.clone() {
                Some(t) => view! { "You already have curves from " <b>{t}</b> ". " }.into_any(),
                None => view! { "You already have curves of " <b>"unknown origin"</b> " (imported from a file, or loaded by an older version of the app). " }.into_any(),
            };
            let different = if there.is_some() { ", a different database (for example the IEM and headphone databases on one site use different rigs)" } else { "" };
            view! {
                <p>
                    {have}
                    <b>{title.clone()}</b>
                    " is from "
                    <b>{here.clone()}</b>
                    {format!("{different}, so it may have been measured on a different rig, with a different ear or coupler.")}
                </p>
                <p>"Overlaying them is misleading, and Auto-EQ would average them together."</p>
            }
        };
        let buttons = vec![cancel("Cancel"), choice("Keep both anyway", "keep"), primary("Replace the current curves", "replace")];
        self.overlay.ask(Dialog { title: "Different measurement rig".into(), body: body.into(), buttons, ..Dialog::default() }).await
    }

    /// Use one of the open database's targets.
    pub fn use_target(self, name: String) {
        self.status.set("Loading target…".into());
        let site = self.session.state.with_untracked(|s| s.site.clone());
        spawn_local(async move {
            let Some(points) = download_target(&site, &name).await else {
                return self.status.set(format!("Could not download target {name}"));
            };
            self.set_target(&name, &points);
            let adjusted = self.session.state.with_untracked(|s| s.target.as_ref().map(|t| t.adj.text()).unwrap_or_default());
            let note = if adjusted.is_empty() { String::new() } else { format!(", with this site's default adjustments: {adjusted}. You can change them in the Curves tab.") };
            self.status.set(format!("Target set: {name}{note}"));
        });
    }
    fn set_target(self, name: &str, points: &Points) {
        self.session.change(|s| {
            let adj = Adjust::for_target(s.site_adjust().as_ref(), name);
            s.set_target(name, points, adj);
        });
    }

    // ---------------- without the dialog ----------------

    /// Aim for a target of the last site, or stop aiming for it.
    pub fn pick_target(self, name: String) {
        if self.session.state.with_untracked(|s| s.target.as_ref().is_some_and(|t| t.name == name)) {
            return self.session.change(|s| s.target = None);
        }
        let site = self.session.state.with_untracked(|s| s.site.clone());
        spawn_local(async move {
            let base = text_of(&site["base"]);
            // an older version may not have read or found the site's adjustments
            let unknown = site["adjust"].is_null();
            let cfg = async { if unknown { site_config(&base).await } else { None } };
            let (points, cfg) = join(download_target(&site, &name), cfg).await;
            if let Some(cfg) = cfg {
                self.session.change(|s| {
                    if s.site["base"] == site["base"] {
                        s.site["adjust"] = json!(config::adjustments(&cfg));
                    }
                });
            }
            match points {
                Some(points) => self.set_target(&name, &points),
                None => self.overlay.toast(format!("Could not download target {name}")),
            }
        });
    }

    /// Show the last site's preference bounds.
    pub fn load_bounds(self) {
        let (site, fits) = self.session.state.with_untracked(|s| {
            let mut from = s.meas.iter().filter(|m| m.on).filter_map(|m| m.src.as_ref()).peekable();
            (s.site.clone(), from.peek().is_none() || from.any(|b| s.site["base"] == *b))
        });
        let Ok(files) = serde_json::from_value::<BoundsFiles>(site["bounds"].clone()) else {
            return self.overlay.toast(if site.is_object() {
                "This site does not publish preference bounds"
            } else {
                "Load a squig.link site that publishes preference bounds first (e.g. kr0mka.squig.link)"
            });
        };
        if !fits {
            return self.overlay.toast("Your curves are from a different database than the one you last browsed, so its preference bounds would not apply. Open the curves' own database in the squig.link browser first.");
        }
        self.overlay.toast("Loading preference bounds…");
        spawn_local(async move {
            match download_bounds(&site, &files).await {
                Ok(bounds) => self.session.change(|s| {
                    s.bounds = Some(bounds);
                    s.show_bounds = true;
                }),
                Err(e) => self.overlay.toast(format!("Could not load preference bounds: {e}")),
            }
        });
    }

    /// Switch to the site the preset's headphone was measured on, and aim for the preset's target again.
    pub async fn follow_preset(self, name: &str, preset: &Value) {
        let base = text_of(&preset["for"]["curves"][0]["site"]["base"]);
        if base.is_empty() {
            return;
        }
        let (before, now) = self.session.state.with_untracked(|s| (s.site.clone(), s.target.as_ref().map(|t| t.name.clone())));
        let moved = before["base"] != base.as_str();
        let site = if moved || before["adjust"].is_null() {
            match site_config(&base).await {
                Some(cfg) => site_settings(&base, &cfg),
                None if moved => return self.overlay.toast("Could not load the targets of this headphone's site"),
                None => before.clone(),
            }
        } else {
            before.clone()
        };
        // the preset's own target, or else the current one if this site has it too; an imported target stays
        let own = preset["target"]["name"].as_str().filter(|t| offers(&site, t));
        let phone = &preset["target"]["phone"];
        let other_rig = self.session.state.with_untracked(|s| s.target.as_ref().and_then(|t| t.phone.as_ref()).is_some_and(|p| p["site"]["base"] != base.as_str()));
        let from_before = now.as_deref().filter(|t| moved && offers(&before, t) || other_rig);
        let wanted = own.or(from_before.filter(|t| offers(&site, t)));
        let sides = if phone["item"].is_object() && now.as_deref() != preset["target"]["name"].as_str() {
            download(&Database::saved(&phone["site"]), &saved_phone(&phone["item"])).await.curves
        } else {
            Vec::new()
        };
        let points = match wanted {
            Some(t) if moved || now.as_deref() != Some(t) => download_target(&site, t).await,
            _ => None,
        };
        // something else was chosen in the meantime
        if self.session.state.with_untracked(|s| s.preset != name || s.site["base"] != before["base"]) {
            return;
        }
        let gone = from_before.is_some() && points.is_none() && sides.is_empty() && !phone["item"].is_object();
        self.session.change(|s| {
            s.site = site.clone();
            if !sides.is_empty() {
                let sides: Vec<_> = sides.iter().map(|c| grid::grid_from_pts(&c.points)).collect();
                s.aim_for_headphone(&text_of(&preset["target"]["name"]), &sides.iter().map(Vec::as_slice).collect::<Vec<_>>(), phone.clone());
                s.target.iter_mut().for_each(|t| t.adj.set(&preset["target"]));
                return;
            }
            if let (Some(t), Some(points)) = (wanted, &points) {
                let mut adj = Adjust::for_target(s.site_adjust().as_ref(), t);
                if own.is_some() {
                    adj.set(&preset["target"]);
                }
                s.set_target(t, points, adj);
            } else if gone {
                s.target = None; // it was for the other site's rig
            }
        });
        if gone {
            self.overlay.toast("The old target belongs to another site, so it was removed. Pick one under the graph.");
        }
        self.last.set_value(base.clone());
        store::save("squig", &json!(base));
    }

    /// Put the headphone a preset was made for on the graph, in place of what is there. `false` if none of it loads.
    pub async fn load_headphone(self, preset: &Value) -> bool {
        let made_for = &preset["for"];
        let curves = made_for["curves"].as_array().cloned().unwrap_or_default();
        if curves.is_empty() {
            return false;
        }
        self.overlay.toast(format!("Loading {}…", text_of(&made_for["names"][0])));
        let mut all = Vec::new();
        for c in &curves {
            let p = saved_phone(&c["item"]);
            let db = Database::saved(&c["site"]);
            // as saved, so that saving the preset again gives the same
            let known = |v: &Value, keys: &[&str]| keys.iter().filter_map(|k| Some((k.to_string(), v.get(k)?.clone()))).collect::<Map<_, _>>();
            let site = if text_of(&c["site"]["dir"]).is_empty() { Value::Null } else { known(&c["site"], &["dir", "sides", "nSamples"]).into() };
            let item = known(&c["item"], &["file", "name", "title", "variant"]).into();
            let got = download(&db, &p).await;
            all.push((got.curves, Origin { base: db.base, name: db.name, site, item }));
        }
        if all.iter().all(|(c, _)| c.is_empty()) {
            return false;
        }
        self.session.change(|s| {
            s.meas.clear();
            all.into_iter().for_each(|(curves, from)| add_curves(s, &curves, from));
        });
        true
    }
}

fn saved_phone(item: &Value) -> Phone {
    let text = |k: &str| text_of(&item[k]);
    Phone { file: text("file"), name: text("name"), title: text("title"), variant: text("variant"), search: String::new() }
}
fn add_curves(s: &mut State, curves: &[Curve], from: Origin) {
    for c in curves {
        s.add_meas(&c.name, &c.points, &c.channel, Some(from.clone()));
    }
}

async fn download_bounds(site: &Value, files: &BoundsFiles) -> Result<Bounds, String> {
    let base = text_of(&site["base"]);
    let one = |side: &str| {
        let url = file_url(&format!("{}{} {side}", files.dir, files.name), &base);
        async move { Ok::<_, String>(grid::grid_raw(&grid::parse_fr(&get(&url.ok_or("its address is not valid")?).await?))) }
    };
    let (up, lo) = join(one("L"), one("R")).await;
    let (up, lo) = (up?, lo?);
    let df = download_target(site, &files.df).await.ok_or_else(|| format!("base curve \"{}\" not found", files.df))?;
    Ok(Bounds { up, lo, df: grid::grid_from_pts(&df), src: Some(base) })
}
