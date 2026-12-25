//! The session: everything the interface remembers, and how it is saved and read back.

use super::eq::{Band, Eq};
use super::output::BlindTest;
use super::{colours, js, saved_fields};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Which channel the graph and the list edit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    /// Left and right together.
    #[default]
    #[serde(rename = "linked")]
    Linked,
    L,
    R,
    M,
    S,
}

/// Comparing slot B with slot A.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compare {
    /// B is the EQ switched off instead of a second EQ.
    pub flat: bool,
    #[serde(rename = "match")]
    pub matched: bool,
    /// `K`, `A` or `none`.
    pub weight: String,
    /// `iec` (music, IEC 60268-1) or `pink`.
    pub prog: String,
    #[serde(with = "js::number")]
    pub offset: f64,
}
impl Default for Compare {
    fn default() -> Self {
        Compare { flat: false, matched: true, weight: "K".into(), prog: "iec".into(), offset: 0.0 }
    }
}

/// Auto-EQ's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatchOptions {
    #[serde(with = "js::number")]
    pub lo: f64,
    #[serde(with = "js::number")]
    pub hi: f64,
    #[serde(with = "js::number")]
    pub n: f64,
    pub shelf: bool,
    pub preserve: bool,
    pub indep: bool,
    /// Percent; all of it when missing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strength: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl Default for MatchOptions {
    fn default() -> Self {
        MatchOptions { lo: 20.0, hi: 20000.0, n: 8.0, shelf: true, preserve: false, indep: false, strength: None, extra: Map::new() }
    }
}

/// An impulse response played before the EQ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Convolution {
    pub path: String,
    pub name: String,
    pub on: bool,
    pub swap: bool,
}
impl Default for Convolution {
    fn default() -> Self {
        Convolution { path: String::new(), name: String::new(), on: true, swap: false }
    }
}

/// A measurement: 480 dB values on `sculpt_dsp`'s grid.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Meas {
    pub name: String,
    pub data: Vec<f64>,
    /// `L`, `R` or `both`.
    pub ch: Option<String>,
    pub on: bool,
    /// The colour on the dark theme, as `#rrggbb`.
    pub color: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub custom_color: bool,
    /// Shown with the EQ applied.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub res: bool,
    #[serde(with = "js::number")]
    pub off: f64,
    /// The squig.link site it came from.
    pub src: Option<String>,
    pub src_name: Option<String>,
    /// Everything else, such as `site` and `item`.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl Meas {
    /// The headphone's name without the channel.
    pub fn base_name(&self) -> &str {
        match self.name.strip_suffix(['L', 'R']) {
            Some(n) if n.ends_with(char::is_whitespace) => &n[..n.len() - n.chars().next_back().map_or(0, char::len_utf8)],
            _ => &self.name,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    #[serde(default, with = "js::number")]
    pub off: f64,
    pub name: String,
    pub data: Vec<f64>,
    #[serde(default)]
    pub adj: Adjust,
    /// Set when the target is another headphone: where it can be downloaded again, as in a preset's `for.curves`. An
    /// empty object if that isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<Value>,
}
/// What is applied to a target before anything uses it, the same as on squig.link: a tilt and a few filters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Adjust {
    /// The filters on offer: `id`, `name`, `t` (`TILT` or a band type), `f` and `q`.
    pub f: Vec<Value>,
    /// Gain by filter id, without the zeros.
    pub v: Map<String, Value>,
    /// Frequencies by filter id, where the chosen setting moves a filter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hz: Option<Map<String, Value>>,
    /// The site's own setting for this target, and its named ones (`def` and `presets`).
    #[serde(flatten)]
    pub site: Map<String, Value>,
}
impl Default for Adjust {
    fn default() -> Self {
        let f = |id: &str, name: &str, t: &str, f: f64, q: f64| json!({ "id": id, "name": name, "t": t, "f": f, "q": q });
        Adjust {
            f: vec![
                json!({ "id": "tilt", "name": "Tilt", "t": "TILT" }),
                f("bass", "Bass", "LSC", 105.0, 0.707),
                f("treble", "Treble", "HSC", 2500.0, 0.42),
                f("ear", "Ear gain", "PK", 2750.0, 1.0),
            ],
            v: Map::new(), hz: None, site: Map::new(),
        }
    }
}
impl Adjust {
    /// Use a setting `{ v, hz }`, such as a preset's.
    pub fn set(&mut self, setting: &Value) {
        self.v = setting["v"].as_object().cloned().unwrap_or_default();
        self.hz = setting["hz"].as_object().cloned();
    }
    pub fn is(&self, setting: &Value) -> bool {
        let part = |k: &str| Value::Object(setting[k].as_object().cloned().unwrap_or_default());
        js::same_value(&json!(self.v), &part("v")) && js::same_value(&json!(self.hz.clone().unwrap_or_default()), &part("hz"))
    }
}
/// A site's preference bounds around its diffuse-field curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub up: Vec<f64>,
    pub lo: Vec<f64>,
    pub df: Vec<f64>,
    pub src: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Slot {
    #[default]
    A,
    B,
}

/// What the app found in an impulse response's file.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ir {
    pub info: String,
    /// Its response in dB on `sculpt_dsp`'s grid.
    pub resp: Vec<f64>,
}

/// What lasts only until the app closes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// The selected bands in the order they were selected; the last one is shown in the editor.
    pub selected: Vec<usize>,
    pub slot: Slot,
    pub slots: [Option<Eq>; 2],
    /// Nothing on the graph or in the bands can be changed.
    pub locked: bool,
    /// Hear only this band's frequency region.
    pub inspect: Option<usize>,
    pub connection_test: bool,
    pub eq_by_ear: bool,
    pub blind_test: Option<BlindTest>,
    /// The bands (L, R, M, S) as the last Auto-EQ run left them.
    pub fitted: Option<[Vec<Band>; 4]>,
    /// The bands from before that run: moving the strength slider fits again from here.
    pub fit_base: Option<[Vec<Band>; 4]>,
    /// The loaded impulse response.
    pub ir: Option<Ir>,
    /// The resonance marks (start and end, in Hz) from the Tests tab, and which of them the next click on the graph sets.
    pub marks: [Option<f64>; 2],
    pub placing: Option<usize>,
    /// The tone generator's frequency while it plays.
    pub tone: Option<f64>,
    /// On the Tests tab, dragging on the graph sweeps the tone instead of selecting and moving bands.
    pub sweep: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub eq: Eq,
    pub edit: Edit,
    pub vol: f64,
    pub auto_pre: bool,
    /// Exports include Auto's preamp.
    pub ahr_export: bool,
    pub mute: bool,
    pub bypass: bool,
    pub polarity: bool,
    pub mono: bool,
    pub conv: Convolution,
    pub cmp: Compare,

    pub meas: Vec<Meas>,
    pub target: Option<Target>,
    pub bounds: Option<Bounds>,
    pub site: Value,
    pub match_opt: MatchOptions,

    /// Compensate: show everything relative to the target.
    pub flat: bool,
    pub norm_mode: String,
    pub norm_db: f64,
    pub norm_hz: f64,
    pub range: f64,
    pub x_range: [f64; 2],
    pub smooth: f64,
    pub show_bounds: bool,
    pub show_eq: bool,
    pub show_eq_over: bool,
    pub show_result: bool,
    pub show_target: bool,
    pub labels: bool,
    pub line_width: f64,
    pub colour_scheme: Option<String>,

    pub theme: String,
    pub accent: String,
    pub zoom: f64,
    /// `dial` or `slider`.
    pub controls: String,
    pub tab: String,
    pub panel_width: f64,
    pub panel_hidden: bool,
    pub setup_hidden: bool,
    pub close_to_tray: bool,
    pub tray_notice_shown: bool,

    pub preset: String,
    /// The EQ as it was when the preset was saved or loaded (`Eq::fingerprint`).
    pub preset_hash: String,

    pub live: Live,
    /// Saved fields this version doesn't know, written back unchanged.
    pub(super) other: Map<String, Value>,
}
impl Default for State {
    fn default() -> Self {
        State {
            eq: Eq::default(), edit: Edit::Linked, vol: 0.0, auto_pre: true, ahr_export: false, mute: false, bypass: false,
            polarity: false, mono: false, conv: Convolution::default(), cmp: Compare::default(),
            meas: Vec::new(), target: None, bounds: None, site: Value::Null, match_opt: MatchOptions::default(),
            flat: false, norm_mode: "db".into(), norm_db: 40.0, norm_hz: 500.0, range: 20.0, x_range: [20.0, 20000.0], smooth: 12.0,
            show_bounds: true, show_eq: true, show_eq_over: false, show_result: true, show_target: true, labels: true, line_width: 1.0,
            colour_scheme: None, theme: "dark".into(), accent: "signal".into(), zoom: 1.0, controls: "dial".into(), tab: "bands".into(),
            panel_width: 404.0, panel_hidden: false, setup_hidden: false, close_to_tray: true, tray_notice_shown: false,
            preset: String::new(), preset_hash: String::new(), live: Live::default(), other: Map::new(),
        }
    }
}
saved_fields!(State {
    "edit" => edit, "vol" => vol, "autoPre" => auto_pre, "ahrExport" => ahr_export, "mute" => mute, "bypass" => bypass,
    "polarity" => polarity, "mono" => mono, "conv" => conv, "cmp" => cmp,
    "meas" => meas, "target" => target, "bounds" => bounds, "site" => site, "matchOpt" => match_opt,
    "flat" => flat, "normMode" => norm_mode, "normDb" => norm_db, "normHz" => norm_hz, "range" => range, "xr" => x_range, "smooth" => smooth,
    "tol" => show_bounds, "showEQ" => show_eq, "showEQover" => show_eq_over, "showResult" => show_result, "tgtOn" => show_target,
    "labels" => labels, "lineW" => line_width, "cscheme" => colour_scheme,
    "theme" => theme, "accent" => accent, "zoom" => zoom, "ctl" => controls, "tab" => tab,
    "panelW" => panel_width, "panelHidden" => panel_hidden, "setupHidden" => setup_hidden,
    "closeToTray" => close_to_tray, "trayNoticeShown" => tray_notice_shown, "preset" => preset, "presetHash" => preset_hash,
});

/// Marks in the saved data: which one-time changes to old sessions have been made.
const MARKS: [&str; 4] = ["nz2", "ui2", "ui4", "ui5"];
const TABS: [&str; 5] = ["bands", "tone", "meas", "gen", "chain"];
const ACCENTS: [&str; 6] = ["signal", "amber", "green", "blue", "white", "system"];

impl State {
    /// Three flat bands, linked.
    pub fn first_run() -> Self {
        let l = [60.0, 1000.0, 8000.0].map(Band::at).to_vec();
        State { eq: Eq { r: l.clone(), l, ..Eq::default() }, ..State::default() }
    }

    /// Read a saved session, bringing old ones up to date.
    pub fn from_saved(saved: Option<&Map<String, Value>>) -> Self {
        let Some(o) = saved else { return State::first_run() };
        let marked = |k: &str| o.get(k).is_some_and(|v| v.as_f64() != Some(0.0) && !v.is_null() && v != &json!(false));
        let mut s = State::default();
        s.eq.read(o);
        s.read_fields(o);

        for (i, m) in s.meas.iter_mut().enumerate() {
            if !m.custom_color && !colours::in_a_scheme(&m.color) {
                m.color = colours::SCHEMES[0].colours[i % 6].0.into(); // the greys of early versions
            }
        }
        if !marked("ui4") && !s.eq.ms && !s.eq.sides_match() {
            s.eq.r = s.eq.l.clone();
            s.edit = Edit::Linked;
        }
        if !marked("ui2") {
            s.match_opt.indep = false;
            if !s.eq.ms && s.eq.sides_match() {
                s.edit = Edit::Linked;
            }
        }
        if !marked("nz2") {
            (s.norm_mode, s.norm_db, s.norm_hz) = ("db".into(), 40.0, 500.0);
        }
        // older sessions had only a tilt, saved beside the target
        let had_adjust = o.get("target").is_some_and(|t| !t["adj"].is_null());
        if let (Some(t), Some(tilt), false) = (&mut s.target, o.get("ttilt").filter(|v| v.as_f64().is_some_and(|v| v != 0.0)), had_adjust) {
            t.adj.v.insert("tilt".into(), tilt.clone());
        }
        if !TABS.contains(&s.tab.as_str()) {
            s.tab = "bands".into();
        }
        // white was the default accent once
        if !ACCENTS.contains(&s.accent.as_str()) || (s.accent == "white" && !marked("ui5")) {
            s.accent = "signal".into();
        }

        let known = s.to_saved();
        s.other = o.iter().filter(|(k, _)| known.get(k.as_str()).is_none() && !["cscheme", "ttilt"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        s
    }

    pub fn to_saved(&self) -> Value {
        let mut o = self.other.clone();
        self.eq.write(&mut o);
        self.write_fields(&mut o);
        if self.colour_scheme.is_none() {
            o.remove("cscheme");
        }
        // two decimals are plenty for curves, and keep the file small
        let round = |v: &mut Value, k: &str| {
            for x in v.get_mut(k).and_then(Value::as_array_mut).into_iter().flatten() {
                *x = json!(js::round_to(x.as_f64().unwrap_or(0.0), 2));
            }
        };
        for m in o.get_mut("meas").and_then(Value::as_array_mut).into_iter().flatten() {
            round(m, "data");
        }
        for (key, curves) in [("target", &["data"][..]), ("bounds", &["up", "lo", "df"])] {
            for k in curves {
                round(&mut o[key], k);
            }
        }
        for k in MARKS {
            o.insert(k.into(), json!(1));
        }
        Value::Object(o)
    }

    /// The bands being edited.
    pub fn bands(&self) -> &Vec<Band> {
        match (self.eq.ms, self.edit) {
            (true, Edit::S) => &self.eq.s,
            (true, _) => &self.eq.m,
            (false, Edit::R) => &self.eq.r,
            (false, _) => &self.eq.l,
        }
    }
    pub fn bands_mut(&mut self) -> &mut Vec<Band> {
        match (self.eq.ms, self.edit) {
            (true, Edit::S) => &mut self.eq.s,
            (true, _) => &mut self.eq.m,
            (false, Edit::R) => &mut self.eq.r,
            (false, _) => &mut self.eq.l,
        }
    }
    /// The band shown in the editor.
    pub fn current(&self) -> Option<usize> {
        self.live.selected.last().copied()
    }
    pub fn select(&mut self, band: Option<usize>) {
        self.live.selected = band.into_iter().collect();
    }

    /// Keep the edit target valid after undo or redo, which can switch mid/side on or off.
    pub fn fix_edit(&mut self) {
        let same = self.eq.sides_match();
        self.edit = match self.edit {
            e @ (Edit::M | Edit::S) if self.eq.ms => e,
            _ if self.eq.ms => Edit::M,
            Edit::M | Edit::S if same => Edit::Linked,
            Edit::M | Edit::S => Edit::L,
            Edit::Linked if !same => Edit::L,
            e => e,
        };
    }
    /// Call after every change: the right channel follows when linked, and the selection only holds existing bands.
    pub fn settle(&mut self) {
        if !self.eq.ms && self.edit == Edit::Linked && !self.eq.sides_match() {
            self.eq.r = self.eq.l.clone();
        }
        let n = self.bands().len();
        self.live.selected.retain(|&i| i < n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_fields_survive() {
        let mut o = State::first_run().to_saved().as_object().unwrap().clone();
        o.insert("fromTheFuture".into(), json!({ "a": [1, 2] }));
        o["L"][0]["note"] = json!("keep me");
        let again = State::from_saved(Some(&o)).to_saved();
        assert_eq!(again["fromTheFuture"], json!({ "a": [1, 2] }));
        assert_eq!(again["L"][0]["note"], "keep me");
        assert!(again.get("cscheme").is_none());
    }

    #[test]
    fn one_bad_value_does_not_lose_the_session() {
        let mut o = State::first_run().to_saved().as_object().unwrap().clone();
        o.insert("vol".into(), json!("loud"));
        o.insert("range".into(), Value::Null);
        o.insert("trim".into(), json!(-4));
        o["L"][1]["g"] = Value::Null;
        let s = State::from_saved(Some(&o));
        assert_eq!((s.vol, s.range, s.eq.trim), (0.0, 20.0, -4.0));
        assert_eq!((s.eq.l.len(), s.eq.l[1].g), (3, 0.0));
    }

    #[test]
    fn base_name_drops_the_channel() {
        let name = |n: &str| Meas { name: n.into(), ..Meas::default() }.base_name().to_string();
        assert_eq!((name("Zero 2 L"), name("KSC75 R"), name("HD800"), name("L"), name("XL")), ("Zero 2".into(), "KSC75".into(), "HD800".into(), "L".into(), "XL".into()));
    }
}
