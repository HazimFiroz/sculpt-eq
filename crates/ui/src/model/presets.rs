//! Saved EQs by name. A preset remembers which headphones it was fitted for, so it isn't applied to a different one
//! without asking. Its data stays as JSON: fields this version doesn't know are kept.

use super::state::{Edit, Meas, State};
use indexmap::IndexMap;
use serde_json::{json, Map, Value};

/// In the order they are listed.
pub type Presets = IndexMap<String, Value>;

/// `p` was made for other headphones than the ones shown.
#[derive(Debug, PartialEq)]
pub struct Mismatch {
    pub made_for: Vec<String>,
    pub shown: Vec<String>,
}

fn unique(all: impl Iterator<Item = String>) -> Vec<String> {
    let mut out = Vec::new();
    for x in all {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

impl Meas {
    /// Where it can be downloaded again: its `site` and `item` there.
    pub fn download(&self) -> Option<Value> {
        let (base, item) = (self.src.as_ref().filter(|s| !s.is_empty())?, self.extra.get("item").filter(|i| i.is_object())?);
        let mut site = Map::from_iter([("base".into(), json!(base)), ("name".into(), json!(self.src_name))]);
        for k in ["dir", "sides", "nSamples"] {
            if let Some(v) = self.extra.get("site").and_then(|s| s.get(k)) {
                site.insert(k.into(), v.clone());
            }
        }
        Some(json!({ "site": site, "item": item }))
    }
}

impl State {
    fn shown(&self) -> impl Iterator<Item = &Meas> {
        self.meas.iter().filter(|m| m.on)
    }
    pub fn headphones_shown(&self) -> Vec<String> {
        unique(self.shown().map(|m| m.base_name().to_string()))
    }
    /// The headphones on screen and where their curves can be downloaded again, for a preset's `for`.
    pub fn made_for(&self) -> Value {
        let names = self.headphones_shown();
        if names.is_empty() {
            return Value::Null;
        }
        let known = |s: &Option<String>| s.clone().filter(|s| !s.is_empty());
        let src = unique(self.shown().filter_map(|m| known(&m.src_name).or_else(|| known(&m.src))));
        let (mut seen, mut curves) = (Vec::new(), Vec::new());
        for m in self.shown() {
            let Some(curve) = m.download() else { continue };
            let key = (curve["site"]["base"].clone(), curve["item"]["file"].clone());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            curves.push(curve);
        }
        json!({ "names": names, "src": src, "curves": curves })
    }

    /// Save the EQ as the preset `name` and make it the current one.
    pub fn save_preset(&mut self, all: &mut Presets, name: &str) {
        let mut p = Map::new();
        self.eq.write(&mut p);
        p.insert("for".into(), self.made_for());
        if let Some(t) = &self.target {
            let mut aim = json!({ "name": t.name, "v": t.adj.v });
            if let Some(hz) = &t.adj.hz {
                aim["hz"] = json!(hz);
            }
            if let Some(phone) = t.phone.as_ref().filter(|p| p["item"].is_object()) {
                aim["phone"] = phone.clone();
            }
            p.insert("target".into(), aim);
        }
        all.insert(name.into(), Value::Object(p));
        self.preset = name.into();
        self.preset_hash = self.eq.fingerprint();
    }
    /// Make `name` the current EQ. Call `History::push` first. True if left and right differed: like any other start,
    /// a preset begins linked, with the left channel's EQ on both sides.
    pub fn load_preset(&mut self, all: &Presets, name: &str) -> bool {
        let Some(p) = all.get(name).and_then(Value::as_object) else { return false };
        self.preset = name.into();
        self.eq.read(p);
        // the target's adjustments come back while the same target is loaded
        if let (Some(t), Some(aim)) = (&mut self.target, p.get("target")) {
            if aim["name"] == t.name.as_str() {
                t.adj.set(aim);
            }
        }
        let split = !self.eq.ms && !self.eq.sides_match();
        if split {
            self.eq.r = self.eq.l.clone();
        }
        self.edit = if self.eq.ms { Edit::M } else { Edit::Linked };
        self.select(None);
        self.preset_hash = self.eq.fingerprint();
        split
    }
    /// "Unsaved EQ" in the list: no preset and no EQ. Call `History::push` first.
    pub fn clear_preset(&mut self) {
        // the preamp stays, so what is left of the old EQ is only its level
        self.eq = self.eq.cleared();
        self.edit = Edit::Linked;
        self.select(None);
        self.preset.clear();
        self.preset_hash.clear();
    }
    /// The current preset has unsaved changes.
    pub fn preset_changed(&self, all: &Presets) -> bool {
        let aim = all.get(&self.preset).map(|p| &p["target"]);
        let target_changed = || match (&self.target, aim) {
            (Some(t), Some(aim)) => aim["name"] == t.name.as_str() && !t.adj.is(aim),
            _ => false,
        };
        !self.preset.is_empty() && (!self.eq.matches_fingerprint(&self.preset_hash) || target_changed())
    }
    pub fn preset_mismatch(&self, p: &Value) -> Option<Mismatch> {
        let made_for: Vec<String> = p["for"]["names"].as_array()?.iter().filter_map(|n| n.as_str().map(String::from)).collect();
        let shown = self.headphones_shown();
        let differs = !made_for.is_empty() && !shown.is_empty() && !shown.iter().any(|n| made_for.contains(n));
        differs.then_some(Mismatch { made_for, shown })
    }
    /// Whether each loaded curve is of a headphone `p` was made for, measured on the same site if `p` knows it.
    fn suits(&self, p: &Value) -> Vec<bool> {
        let names: Vec<&str> = p["for"]["names"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let sites: Vec<&str> = p["for"]["curves"].as_array().into_iter().flatten().filter_map(|c| c["site"]["base"].as_str()).collect();
        let same_site = |m: &Meas| sites.is_empty() || m.src.as_deref().is_some_and(|s| sites.contains(&s));
        self.meas.iter().map(|m| names.contains(&m.base_name()) && same_site(m)).collect()
    }
    /// A headphone `p` was made for is loaded, shown or hidden.
    pub fn has_headphone_of(&self, p: &Value) -> bool {
        self.suits(p).contains(&true)
    }
    /// Show the loaded headphones `p` was made for and hide the others. Returns the names of those it hid.
    pub fn show_headphone_of(&mut self, p: &Value) -> Vec<String> {
        let suits = self.suits(p);
        if !suits.contains(&true) {
            return Vec::new();
        }
        // one side may be hidden on purpose
        let already = self.meas.iter().zip(&suits).any(|(m, ok)| *ok && m.on);
        let hidden = unique(self.meas.iter().zip(&suits).filter(|(m, ok)| !**ok && m.on).map(|(m, _)| m.base_name().to_string()));
        for (m, ok) in self.meas.iter_mut().zip(suits) {
            m.on = ok && (m.on || !already);
        }
        hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The desktop app stores objects with sorted keys. That alone must not mark the preset as changed.
    #[test]
    fn a_restart_does_not_mark_the_preset_as_changed() {
        let (mut s, mut all) = (State::first_run(), Presets::new());
        s.eq.l[0].f = 210.123_456_789;
        s.save_preset(&mut all, "A");
        let sorted: Value = serde_json::from_str(&s.to_saved().to_string()).unwrap();
        let mut again = State::from_saved(sorted.as_object());
        assert!(!again.preset_changed(&all));
        again.eq.l[0].g = 0.1;
        assert!(again.preset_changed(&all));
    }

    #[test]
    fn only_the_presets_headphone_stays_shown() {
        let m = |name: &str, src: &str, on| Meas { name: name.into(), src: Some(src.into()), on, ..Meas::default() };
        let p = json!({ "for": { "names": ["Alpha"], "curves": [{ "site": { "base": "x" } }] } });
        let on = |s: &State| s.meas.iter().map(|m| m.on).collect::<Vec<_>>();
        let mut s = State::first_run();
        s.meas = vec![m("Alpha L", "x", true), m("Alpha R", "x", false), m("Beta L", "x", true), m("Beta R", "x", true)];
        assert_eq!(s.show_headphone_of(&p), ["Beta"]);
        assert_eq!(on(&s), [true, false, false, false]);
        // hidden before: both sides come back
        s.meas = vec![m("Alpha L", "x", false), m("Alpha R", "x", false), m("Beta L", "x", true)];
        assert_eq!(s.show_headphone_of(&p), ["Beta"]);
        assert_eq!(on(&s), [true, true, false]);
        // the same name from another site is another measurement
        s.meas = vec![m("Alpha L", "y", true), m("Beta L", "x", true)];
        assert!(!s.has_headphone_of(&p));
        assert!(s.show_headphone_of(&p).is_empty());
        assert_eq!(on(&s), [true, true]);
    }

    #[test]
    fn another_headphone_as_the_target() {
        let m = |name: &str, level: f64| Meas {
            name: name.into(), src: Some("x".into()), on: true, data: vec![level; sculpt_dsp::grid::NG],
            extra: Map::from_iter([("item".into(), json!({ "file": name }))]), ..Meas::default()
        };
        let mut s = State::first_run();
        s.meas = vec![m("Alpha L", 0.0), m("Beta L", 3.0), m("Beta R", 3.0)];
        let (data, from) = (s.meas[1].data.clone(), s.meas[1].download().unwrap());
        s.aim_for_headphone("Beta", &[&data, &data], from.clone());
        assert_eq!(s.meas.iter().map(|m| m.on).collect::<Vec<_>>(), [true, false, false]);
        assert!((s.target.as_ref().unwrap().data[0] - 3.0).abs() < 1e-9);
        // it is kept with the preset and the session
        let mut all = Presets::new();
        s.save_preset(&mut all, "P");
        assert_eq!(all["P"]["target"]["phone"], from);
        assert_eq!(all["P"]["for"]["names"], json!(["Alpha"]));
        assert_eq!(State::from_saved(s.to_saved().as_object()).target.unwrap().phone, Some(from));
    }

    #[test]
    fn mismatch_only_when_both_are_known() {
        let mut s = State::first_run();
        let p = json!({ "for": { "names": ["Alpha"] } });
        assert_eq!(s.preset_mismatch(&p), None);
        s.meas.push(Meas { name: "Beta L".into(), on: true, ch: Some("L".into()), ..Meas::default() });
        assert_eq!(s.preset_mismatch(&p), Some(Mismatch { made_for: vec!["Alpha".into()], shown: vec!["Beta".into()] }));
        assert_eq!(s.preset_mismatch(&json!({ "for": null })), None);
        s.meas[0].name = "Alpha R".into();
        assert_eq!(s.preset_mismatch(&p), None);
    }
}
