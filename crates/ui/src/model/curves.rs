//! The curves behind the graph and Auto-EQ, on `sculpt_dsp`'s grid.

use super::eq::Band;
use super::js;
use super::state::{Adjust, Edit, Meas, State, Target};
use serde_json::Value;
use sculpt_dsp::{filters, grid, loudness, Curve};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The level all headphones share at the chosen frequency when normalising by Hz.
const HZ_LEVEL: f64 = 60.0;

/// Curves drawn as one line: a measurement, or both sides of a headphone when several are on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasSet {
    pub members: Vec<usize>,
    pub color: String,
    pub label: String,
}

impl Adjust {
    fn gain(&self, f: &Value) -> f64 {
        f["id"].as_str().and_then(|id| self.v.get(id)?.as_f64()).unwrap_or(0.0)
    }
    /// The filter's frequency: the chosen setting may move it.
    pub fn hz_of(&self, f: &Value) -> f64 {
        let moved = f["id"].as_str().and_then(|id| self.hz.as_ref()?.get(id)?.as_f64()).filter(|v| *v != 0.0);
        moved.or(f["f"].as_f64()).unwrap_or(1000.0)
    }
    /// dB to add at each grid frequency, or nothing when no filter is in use.
    pub fn curve(&self) -> Option<Curve> {
        let on: Vec<&Value> = self.f.iter().filter(|f| self.gain(f) != 0.0).collect();
        if on.is_empty() {
            return None;
        }
        let (tilts, filters): (Vec<&Value>, Vec<&Value>) = on.into_iter().partition(|f| f["t"] == "TILT");
        let tilt: f64 = tilts.into_iter().map(|f| self.gain(f)).sum();
        let bands: Vec<_> = filters.into_iter().map(|f| sculpt_dsp::Band::of(f["t"].as_str().unwrap_or("PK"), self.hz_of(f), self.gain(f), f["q"].as_f64().unwrap_or(1.0))).collect();
        Some(filters::sum_curve(&bands).iter().zip(grid::grid()).map(|(v, f)| v + tilt * (f / 1000.0).log2()).collect())
    }
    /// "tilt -0.8 dB/oct, bass +5 dB"
    pub fn text(&self) -> String {
        let one = |f: &Value| {
            let (v, unit) = (self.gain(f), if f["t"] == "TILT" { "dB/oct" } else { "dB" });
            (v != 0.0).then(|| format!("{} {}{v} {unit}", f["name"].as_str().unwrap_or("").to_lowercase(), if v > 0.0 { "+" } else { "" }))
        };
        self.f.iter().filter_map(one).collect::<Vec<_>>().join(", ")
    }
}
impl Target {
    pub fn label(&self) -> String {
        match self.adj.text() {
            t if t.is_empty() => format!("{} target", self.name),
            t => format!("{} target ({t})", self.name),
        }
    }
}

impl Meas {
    /// One side of a headphone, rather than an average or a single curve.
    pub fn is_side(&self) -> bool {
        matches!(self.ch.as_deref(), Some("L" | "R"))
    }
    fn offset_text(&self) -> String {
        if self.off == 0.0 { String::new() } else { format!(" ({}{} dB)", if self.off > 0.0 { "+" } else { "" }, self.off) }
    }
}

fn average(curves: &[&[f64]]) -> Curve {
    match curves {
        [one] => one.to_vec(),
        all => grid::amp_avg(all),
    }
}
fn add(a: &[f64], b: &[f64]) -> Curve {
    a.iter().zip(b).map(|(a, b)| a + b).collect()
}

thread_local! {
    /// Working out the loudness offset takes long enough to be felt while dragging, and it rarely changes.
    static OFFSETS: RefCell<HashMap<u64, f64>> = RefCell::default();
}

impl State {
    /// dB that bring the curves, averaged, to the chosen level: a loudness in phon (as on squig.link), or 60 dB at a
    /// frequency.
    pub fn norm_offset(&self, curves: &[&[f64]]) -> f64 {
        let mut h = DefaultHasher::new();
        (self.norm_mode.as_str(), self.norm_db.to_bits(), self.norm_hz.to_bits(), curves.len()).hash(&mut h);
        curves.iter().flat_map(|c| c.iter()).for_each(|v| v.to_bits().hash(&mut h));
        let key = h.finish();
        if let Some(v) = OFFSETS.with_borrow(|m| m.get(&key).copied()) {
            return v;
        }
        let avg = average(curves);
        let v = if self.norm_mode == "db" {
            loudness::phon_offset(&avg, self.norm_db)
        } else {
            let at = js::round((self.norm_hz / 20.0).ln() / 1000f64.ln() * (grid::NG - 1) as f64);
            let (a, b) = ((at - 2.0).max(0.0) as usize, (at + 2.0).clamp(0.0, (grid::NG - 1) as f64) as usize);
            let near = avg.get(a..=b).unwrap_or(&[]);
            HZ_LEVEL - near.iter().sum::<f64>() / near.len().max(1) as f64
        };
        OFFSETS.with_borrow_mut(|m| {
            if m.len() > 300 {
                m.clear();
            }
            m.insert(key, v);
        });
        v
    }

    /// Both sides of a headphone share one offset, so the difference between them stays visible.
    fn sides_of<'a>(&'a self, m: &'a Meas) -> Vec<&'a Meas> {
        let mut all = vec![m];
        if m.is_side() {
            all.extend(self.meas.iter().filter(|x| x.is_side() && x.ch != m.ch && x.base_name() == m.base_name()));
        }
        all
    }
    /// A measurement at its level on the graph.
    pub fn meas_curve(&self, m: &Meas) -> Curve {
        let sides: Vec<&[f64]> = self.sides_of(m).iter().map(|x| x.data.as_slice()).collect();
        let off = self.norm_offset(&sides) + m.off;
        m.data.iter().map(|v| v + off).collect()
    }
    /// The target with its adjustments, then normalised so the level is right for the adjusted curve.
    pub fn target_curve(&self) -> Option<Curve> {
        let t = self.target.as_ref()?;
        let data = t.adj.curve().map_or_else(|| t.data.clone(), |c| add(&t.data, &c));
        let off = self.norm_offset(&[&data]) + t.off;
        Some(data.iter().map(|v| v + off).collect())
    }
    /// The EQ on the channel being edited.
    pub fn edited_curve(&self) -> Curve {
        filters::sum_curve(&self.eq.effective(self.bands()))
    }
    /// The EQ heard on a measurement's channel.
    pub fn eq_curve_for(&self, ch: Option<&str>) -> Curve {
        match ch {
            Some("L") if self.shows_both_sides() => filters::sum_curve(&self.eq.effective(&self.eq.l)),
            Some("R") if self.shows_both_sides() => filters::sum_curve(&self.eq.effective(&self.eq.r)),
            _ => self.edited_curve(),
        }
    }
    /// Left and right have their own EQ.
    pub fn shows_both_sides(&self) -> bool {
        !self.eq.ms && self.edit != Edit::Linked
    }

    /// Tells headphones apart; both sides of one have the same key.
    pub fn headphone_key(&self, i: usize) -> String {
        let m = &self.meas[i];
        if m.is_side() { format!("{}|{}", m.src.as_deref().unwrap_or(""), m.base_name()) } else { format!("solo{i}") }
    }
    /// The measurements grouped by headphone, in order.
    pub fn headphones(&self, visible_only: bool) -> Vec<Vec<usize>> {
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        for i in (0..self.meas.len()).filter(|&i| !visible_only || self.meas[i].on) {
            let key = self.headphone_key(i);
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, g)) => g.push(i),
                None => groups.push((key, vec![i])),
            }
        }
        groups.into_iter().map(|(_, g)| g).collect()
    }
    /// Left and right are drawn apart until a second headphone is on screen.
    pub fn meas_sets(&self) -> Vec<MeasSet> {
        let single = |i: usize| format!("{}{}", self.meas[i].name, self.meas[i].offset_text());
        let set = |members: Vec<usize>| {
            let first = members[0];
            let label = if members.len() > 1 { self.meas[first].base_name().into() } else { single(first) };
            MeasSet { color: self.meas[first].color.clone(), label, members }
        };
        if self.headphones(true).len() > 1 {
            self.headphones(false).into_iter().map(set).collect()
        } else {
            (0..self.meas.len()).map(|i| set(vec![i])).collect()
        }
    }

    /// A new band where it helps most: at the largest gap to the target below 12 kHz if a measurement is shown.
    pub fn suggested_band(&self) -> Band {
        let Some(m) = self.meas.iter().find(|m| m.on) else { return Band::at(1000.0) };
        let now = add(&grid::smooth(&self.meas_curve(m), 6.0), &self.eq_curve_for(m.ch.as_deref()));
        let target = self.target_curve().unwrap_or_else(|| vec![0.0; grid::NG]);
        let (mut at, mut most) = (0, 0.0);
        for i in (0..grid::NG).take_while(|&i| grid::grid()[i] <= 12000.0) {
            let gap = (target[i] - now[i]).abs();
            if gap > most {
                (at, most) = (i, gap);
            }
        }
        Band::at(js::round(grid::grid()[at]))
    }
}

impl State {
    /// The level in the middle of the y axis: the normalise level, or 0 while the target is subtracted.
    pub fn y_centre(&self) -> f64 {
        match self.norm_mode.as_str() {
            _ if self.flat && self.target.is_some() && self.show_target => 0.0,
            "db" => self.norm_db,
            _ => HZ_LEVEL,
        }
    }
    /// The preference bounds, if they belong to the visible curves' database (or, without such curves, to the current site).
    pub fn fitting_bounds(&self) -> Option<&super::state::Bounds> {
        let some = |s: &&str| !s.is_empty();
        let b = self.bounds.as_ref()?;
        let from = b.src.as_deref().filter(some)?;
        let mut shown = self.meas.iter().filter(|m| m.on).filter_map(|m| m.src.as_deref().filter(some)).peekable();
        let fits = if shown.peek().is_some() { shown.any(|s| s == from) } else { self.site.is_null() || self.site["base"] == from };
        fits.then_some(b)
    }
    /// The visible curves come from different databases, so they were measured on different rigs.
    pub fn mixes_rigs(&self) -> bool {
        let mut from = self.meas.iter().filter(|m| m.on).map(|m| m.src.as_deref().unwrap_or(""));
        from.next().is_some_and(|first| from.any(|s| s != first))
    }
    /// A headphone's curve as it sounds with the EQ, or nothing if none of its sides shows it or the EQ is flat.
    pub fn result_curve(&self, members: &[usize]) -> Option<Curve> {
        let one = |i: &usize| {
            let m = &self.meas[*i];
            let eq = Some(self.eq_curve_for(m.ch.as_deref())).filter(|e| m.res && !is_flat(e))?;
            Some(add(&self.smoothed(m), &eq))
        };
        let sides: Vec<Curve> = members.iter().filter_map(one).collect();
        (!sides.is_empty()).then(|| average_of(&sides))
    }
    /// The visible members' average, smoothed as chosen.
    pub fn visible_curve(&self, members: &[usize]) -> Option<Curve> {
        let shown: Vec<Curve> = members.iter().map(|i| &self.meas[*i]).filter(|m| m.on).map(|m| self.smoothed(m)).collect();
        (!shown.is_empty()).then(|| average_of(&shown))
    }
    fn smoothed(&self, m: &Meas) -> Curve {
        grid::smooth(&self.meas_curve(m), self.smooth)
    }
    /// The bounds as (upper, lower) curves at their level on the graph.
    pub fn bounds_curves(&self) -> Option<(Curve, Curve)> {
        let b = self.fitting_bounds()?;
        let (up, lo) = (add(&b.df, &b.up), add(&b.df, &b.lo));
        let off = self.norm_offset(&[&up, &lo]);
        Some((up.iter().map(|v| v + off).collect(), lo.iter().map(|v| v + off).collect()))
    }
}
fn average_of(curves: &[Curve]) -> Curve {
    average(&curves.iter().map(Vec::as_slice).collect::<Vec<_>>())
}
/// Too little EQ to show.
pub fn is_flat(eq: &[f64]) -> bool {
    !eq.iter().any(|v| v.abs() > 0.005)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meas(name: &str, ch: &str, src: Option<&str>) -> Meas {
        Meas { name: name.into(), ch: Some(ch.into()), on: true, src: src.map(String::from), data: vec![0.0; grid::NG], ..Meas::default() }
    }

    #[test]
    fn one_headphone_is_drawn_apart_and_several_together() {
        let mut s = State { meas: vec![meas("A L", "L", None), meas("A R", "R", None)], ..State::default() };
        s.meas[1].off = -2.0;
        let labels = |s: &State| s.meas_sets().into_iter().map(|m| m.label).collect::<Vec<_>>();
        assert_eq!(labels(&s), ["A L", "A R (-2 dB)"]);
        s.meas.push(meas("B", "both", Some("x")));
        assert_eq!((labels(&s), s.mixes_rigs()), (vec!["A".to_string(), "B".into()], true));
        s.meas[2].on = false;
        assert_eq!((labels(&s).len(), s.mixes_rigs()), (3, false));
    }

    #[test]
    fn bounds_belong_to_their_database() {
        let mut s = State { bounds: Some(super::super::state::Bounds { up: vec![], lo: vec![], df: vec![], src: Some("x".into()) }), ..State::default() };
        assert!(s.fitting_bounds().is_some());
        s.site = serde_json::json!({ "base": "y" });
        assert!(s.fitting_bounds().is_none());
        s.meas = vec![meas("A", "both", Some("x")), meas("B", "both", Some("y"))];
        assert!(s.fitting_bounds().is_some());
    }
}
