//! Auto-EQ: fit filters that bring the visible headphone closer to the target.

use super::eq::Band;
use super::js::to_fixed;
use super::state::{Edit, MatchOptions, State};
use sculpt_dsp::fit::{fit_bands, FitOptions};
use sculpt_dsp::grid::NG;

impl MatchOptions {
    /// In percent.
    pub fn strength(&self) -> f64 {
        self.strength.unwrap_or(100.0)
    }
    fn for_fit(&self) -> FitOptions {
        let or = |v: f64, d: f64| if v == 0.0 { d } else { v };
        FitOptions { n: self.n as usize, shelf: self.shelf, lo: or(self.lo, 20.0), hi: or(self.hi, 20000.0), strength: self.strength() / 100.0 }
    }
}

/// `kept` stays as it is, and the new filters are added to it. Returns all of them by frequency, and the average gap
/// before and after.
fn fit(curve: &[f64], target: &[f64], kept: Vec<Band>, o: &FitOptions) -> (Vec<Band>, f64, f64) {
    let existing: Vec<sculpt_dsp::Band> = kept.iter().map(Into::into).collect();
    let r = fit_bands(curve, target, &existing, o);
    let mut bands = kept;
    bands.extend(r.bands.iter().map(Band::from));
    bands.sort_by(|a, b| a.f.total_cmp(&b.f));
    (bands, r.before, r.after)
}

impl State {
    /// All four channels' bands.
    pub fn all_bands(&self) -> [Vec<Band>; 4] {
        [&self.eq.l, &self.eq.r, &self.eq.m, &self.eq.s].map(Clone::clone)
    }
    pub fn set_all_bands(&mut self, [l, r, m, s]: [Vec<Band>; 4]) {
        (self.eq.l, self.eq.r, self.eq.m, self.eq.s) = (l, r, m, s);
    }

    /// Returns what it achieved, or why it can't run (then nothing has changed).
    pub fn auto_eq(&mut self) -> Result<String, &'static str> {
        if self.live.locked {
            return Err("Editing is locked");
        }
        let visible: Vec<_> = self.meas.iter().filter(|m| m.on).collect();
        if visible.is_empty() {
            return Err("Import a measurement first");
        }
        if self.headphones(true).len() > 1 {
            return Err("Several headphones are visible. Hide all but the one you want to correct, then run Auto-EQ.");
        }
        if self.mixes_rigs() {
            return Err("The visible curves come from different databases (different rigs). Hide or remove one set before running Auto-EQ.");
        }
        let o = self.match_opt.for_fit();
        let target = self.target_curve().unwrap_or_else(|| vec![0.0; NG]);
        let keep = |b: &[Band]| if self.match_opt.preserve { b.to_vec() } else { Vec::new() };
        let side = |ch: &str| visible.iter().find(|m| m.ch.as_deref() == Some(ch)).map(|m| self.meas_curve(m));
        let info = match (side("L"), side("R")) {
            (Some(l), Some(r)) if self.match_opt.indep && !self.eq.ms => {
                let (l, l0, l1) = fit(&l, &target, keep(&self.eq.l), &o);
                let (r, r0, r1) = fit(&r, &target, keep(&self.eq.r), &o);
                (self.eq.l, self.eq.r) = (l, r);
                if self.edit == Edit::Linked {
                    self.edit = Edit::L;
                }
                let [l0, l1, r0, r1] = [l0, l1, r0, r1].map(|v| to_fixed(v, 1));
                format!("average gap L {l0} → {l1} dB, R {r0} → {r1} dB")
            }
            _ => {
                // an L+R curve is already the average
                let both: Vec<_> = visible.iter().filter(|m| m.ch.as_deref() == Some("both")).copied().collect();
                let pool: Vec<_> = if both.is_empty() { visible } else { both }.into_iter().map(|m| self.meas_curve(m)).collect();
                let average: Vec<f64> = (0..NG).map(|i| pool.iter().map(|c| c[i]).sum::<f64>() / pool.len() as f64).collect();
                let (bands, before, after) = fit(&average, &target, keep(self.bands()), &o);
                *self.bands_mut() = bands;
                let little = if after > before * 0.8 { " (a small improvement: the target may have sharp steps this EQ can't follow)" } else { "" };
                format!("average gap {} → {} dB{little}", to_fixed(before, 1), to_fixed(after, 1))
            }
        };
        self.meas.iter_mut().for_each(|m| m.res = true);
        self.select(None);
        self.settle();
        self.live.fitted = Some(self.all_bands());
        let what = self.target.as_ref().map_or("Flatter (no target loaded)".into(), |t| format!("Closer to {}", t.name));
        Ok(format!("{what}: {info}. Fine-tune the strength in the Curves tab."))
    }

    /// Remove every filter on every channel, plus tilt and contrast.
    pub fn clear_eq(&mut self) {
        self.set_all_bands(Default::default());
        self.eq.tilt.amt = 0.0;
        self.eq.contrast = 0.0;
        self.select(None);
    }

    /// Write tilt and contrast into the bands. Says why if it can't.
    pub fn bake(&mut self) -> Result<(), &'static str> {
        let e = &self.eq;
        if e.tilt.amt == 0.0 && e.contrast == 0.0 {
            return Err("Nothing to bake");
        }
        if e.tilt.exact == Some(true) && e.tilt.amt != 0.0 {
            return Err("An exact tilt is a GraphicEQ filter and cannot be baked into bands");
        }
        let baked = |bands: &[Band]| -> Vec<Band> {
            // the user's bands keep their names; the tilt's shelves come after them
            let all = e.effective(bands);
            all.iter().enumerate().map(|(i, b)| bands.get(i).map_or_else(|| Band::from(b), |was| Band { g: b.g, ..was.clone() })).collect()
        };
        if e.ms {
            let (m, s) = (baked(&e.m), baked(&e.s));
            (self.eq.m, self.eq.s) = (m, s);
        } else {
            let (l, r) = (baked(&e.l), baked(&e.r));
            (self.eq.l, self.eq.r) = (l, r);
        }
        self.eq.tilt.amt = 0.0;
        self.eq.contrast = 0.0;
        self.select(None);
        Ok(())
    }
}
