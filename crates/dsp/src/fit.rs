//! Auto-EQ: greedy peak placement on the largest error, then coordinate-descent refinement.

use crate::filters::{band_curve, sum_curve, Band};
use crate::grid::{grid, ppo, smooth, NG};
use crate::clamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FitOptions {
    /// Number of filters to place (shelf included).
    pub n: usize,
    #[serde(default = "yes")]
    pub shelf: bool,
    #[serde(default = "lo")]
    pub lo: f64,
    #[serde(default = "hi")]
    pub hi: f64,
    /// 0..1: how much of the gap to the target to correct.
    #[serde(default = "one")]
    pub strength: f64,
}
fn yes() -> bool {
    true
}
fn lo() -> f64 {
    20.0
}
fn hi() -> f64 {
    20000.0
}
fn one() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FitResult {
    pub bands: Vec<Band>,
    /// Weighted RMS error (dB) before and after.
    pub before: f64,
    pub after: f64,
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}
fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}
fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Fit filters so `meas + existing + result` approaches `target` (all curves on the grid).
pub fn fit_bands(meas: &[f64], target: &[f64], existing: &[Band], o: &FitOptions) -> FitResult {
    let g = grid();
    let (rlo, rhi) = (if o.lo > 0.0 { o.lo } else { 20.0 }, if o.hi > 0.0 { o.hi } else { 20000.0 });
    let in_r = |f: f64| f >= rlo && f <= rhi;
    let w: Vec<f64> = g
        .iter()
        .map(|&f| if !in_r(f) { 1.0 } else if f < 40.0 { 0.5 } else if f < 6000.0 { 1.0 } else if f < 10000.0 { 0.5 } else { 0.15 })
        .collect();
    let base = sum_curve(existing);
    let m = smooth(meas, 6.0);
    // outside the range the EQ should stay flat
    let err0: Vec<f64> = (0..NG).map(|i| if in_r(g[i]) { o.strength * (target[i] - m[i]) - base[i] } else { 0.0 }).collect();
    let cost = |t: &[f64]| (0..NG).map(|i| w[i] * (err0[i] - t[i]).powi(2)).sum::<f64>();

    let mut bands: Vec<Band> = Vec::new();
    let mut curves: Vec<Vec<f64>> = Vec::new();
    let total = |curves: &Vec<Vec<f64>>| {
        let mut t = vec![0.0; NG];
        for c in curves {
            for i in 0..NG {
                t[i] += c[i];
            }
        }
        t
    };
    let start_cost = cost(&vec![0.0; NG]);

    if o.shelf && o.n > 1 {
        let (mut s, mut n) = (0.0, 0.0);
        for i in 0..NG {
            if g[i] < 150.0 && in_r(g[i]) {
                s += err0[i];
                n += 1.0;
            }
        }
        let mm = if n > 0.0 { s / n } else { 0.0 };
        if n > 0.0 && mm.abs() > 1.5 {
            let b = Band::of("LSC", 105.0, clamp(r1(mm), -12.0, 12.0), 0.7);
            curves.push(band_curve(&b));
            bands.push(b);
        }
    }

    let pk_lo = 30f64.max(rlo);
    while bands.len() < o.n {
        let t = total(&curves);
        let (mut bi, mut bv) = (None, 0.0f64);
        for i in 0..NG {
            if g[i] < pk_lo {
                continue;
            }
            if g[i] > 12000f64.min(rhi) {
                break;
            }
            let e = (err0[i] - t[i]) * w[i];
            if e.abs() > bv.abs() {
                bv = e;
                bi = Some(i);
            }
        }
        let Some(bi) = bi else { break };
        if bv.abs() < 0.4 {
            break;
        }
        let e0 = err0[bi] - t[bi];
        let same = |i: usize| sign(err0[i] - t[i]) == sign(e0) && (err0[i] - t[i]).abs() > e0.abs() / 2.0;
        let (mut lo, mut hi) = (bi, bi);
        while lo > 0 && same(lo) {
            lo -= 1;
        }
        while hi < NG - 1 && same(hi) {
            hi += 1;
        }
        let oct = ((hi - lo) as f64 / ppo()).max(0.15);
        let q = clamp(1.0 / (2.0 * (std::f64::consts::LN_2 / 2.0 * oct).sinh()), 0.5, 4.0);
        let b = Band::peak(g[bi], clamp(r1(e0 * 0.9), -12.0, 12.0), r2(q));
        curves.push(band_curve(&b));
        bands.push(b);
    }

    let mut sum = total(&curves);
    let mut cur = cost(&sum);
    let lim = |b: &Band| if b.t == "PK" { (0.5, 4.0) } else { (0.3, 1.2) };
    for pass in 0..40 {
        let sc = 1.0 - pass as f64 / 50.0;
        let mut improved = false;
        for k in 0..bands.len() {
            let moves: [(char, f64, bool); 6] = [
                ('f', 1.0 + 0.08 * sc, false),
                ('f', 1.0 / (1.0 + 0.08 * sc), false),
                ('g', 0.4 * sc, true),
                ('g', -0.4 * sc, true),
                ('q', 1.0 + 0.15 * sc, false),
                ('q', 1.0 / (1.0 + 0.15 * sc), false),
            ];
            for (p, v, plus) in moves {
                let b = &bands[k];
                let mut nb = b.clone();
                match p {
                    'f' => nb.f = clamp(b.f * v, if b.t == "PK" { pk_lo } else { 20.0 }, 16000f64.min(rhi)),
                    'g' => nb.g = clamp(if plus { b.g + v } else { b.g * v }, -12.0, 12.0),
                    _ => {
                        let (a, z) = lim(b);
                        nb.q = clamp(b.q * v, a, z);
                    }
                }
                let c = band_curve(&nb);
                let t2: Vec<f64> = (0..NG).map(|i| sum[i] - curves[k][i] + c[i]).collect();
                let cc = cost(&t2);
                if cc < cur - 1e-6 {
                    cur = cc;
                    sum = t2;
                    curves[k] = c;
                    bands[k] = nb;
                    improved = true;
                }
            }
        }
        if !improved && pass > 10 {
            break;
        }
    }

    let norm: f64 = w.iter().sum();
    FitResult {
        bands: bands.into_iter().map(|b| Band { f: r1(b.f), g: r1(b.g), q: r2(b.q), ..b }).collect(),
        before: (start_cost / norm).sqrt(),
        after: (cur / norm).sqrt(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bump(fc: f64, db: f64) -> Vec<f64> {
        grid().iter().map(|&f| db * (-((f / fc).log2() / 0.3).powi(2)).exp()).collect()
    }

    #[test]
    fn corrects_a_resonance() {
        let r = fit_bands(&bump(3000.0, 6.0), &vec![0.0; NG], &[], &FitOptions { n: 4, shelf: true, lo: 20.0, hi: 20000.0, strength: 1.0 });
        assert!(r.after < r.before * 0.2, "{} -> {}", r.before, r.after);
        let main = &r.bands[0];
        assert!((main.f / 3000.0).log2().abs() < 0.1 && main.g < -4.0);
    }

    #[test]
    fn zero_strength_or_flat_error_adds_nothing() {
        let o = FitOptions { n: 6, shelf: true, lo: 20.0, hi: 20000.0, strength: 0.0 };
        assert!(fit_bands(&bump(3000.0, 6.0), &vec![0.0; NG], &[], &o).bands.is_empty());
    }

    #[test]
    fn range_limit_leaves_treble_alone() {
        let o = FitOptions { n: 4, shelf: false, lo: 20.0, hi: 2000.0, strength: 1.0 };
        let r = fit_bands(&bump(6000.0, 8.0), &vec![0.0; NG], &[], &o);
        assert!(r.bands.iter().all(|b| b.f <= 2000.0));
    }
}
