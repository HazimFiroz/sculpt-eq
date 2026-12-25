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
            let (Some(base), Some(item)) = (known(&m.src), m.extra.get("item").filter(|i| i.is_object())) else { continue };
            let key = (base.clone(), item["file"].clone());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let mut site = Map::from_iter([("base".into(), json!(base)), ("name".into(), json!(m.src_name))]);
            for k in ["dir", "sides", "nSamples"] {
                if let Some(v) = m.extra.get("site").and_then(|s| s.get(k)) {
                    site.insert(k.into(), v.clone());
                }
            }
            curves.push(json!({ "site": site, "item": item }));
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
