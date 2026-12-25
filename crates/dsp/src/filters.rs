//! Biquad filters (RBJ cookbook, as Equalizer APO implements them) and their magnitude responses.

use crate::grid::{grid, Curve, NG};
use crate::FS;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// One EQ band, in the same shape the interface stores it (`t` is the Equalizer APO type code).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Band {
    #[serde(default = "yes")]
    pub on: bool,
    pub t: String,
    #[serde(default = "default_f")]
    pub f: f64,
    #[serde(default)]
    pub g: f64,
    #[serde(default = "default_q")]
    pub q: f64,
    /// dB per octave, only for the exact-tilt pseudo band (`t == "TILT"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope: Option<f64>,
    #[serde(default)]
    pub lock: bool,
}
fn yes() -> bool {
    true
}
fn default_f() -> f64 {
    1000.0
}
fn default_q() -> f64 {
    1.0
}

impl Band {
    pub fn peak(f: f64, g: f64, q: f64) -> Self {
        Band { on: true, t: "PK".into(), f, g, q, slope: None, lock: false }
    }
    pub fn of(t: &str, f: f64, g: f64, q: f64) -> Self {
        Band { t: t.into(), ..Band::peak(f, g, q) }
    }
}

pub const TYPES: [&str; 8] = ["PK", "LSC", "HSC", "LP", "HP", "BP", "NO", "AP"];
pub fn has_gain(t: &str) -> bool {
    matches!(t, "PK" | "LSC" | "HSC")
}

/// Biquad coefficients `[b0, b1, b2, a0, a1, a2]` at sample rate `fs`.
pub fn coefs(b: &Band, fs: f64) -> [f64; 6] {
    let w = 2.0 * PI * b.f / fs;
    let (s, c) = w.sin_cos();
    let q = b.q.max(0.05);
    let al = s / (2.0 * q);
    let a = 10f64.powf(if has_gain(&b.t) { b.g } else { 0.0 } / 40.0);
    let sq = 2.0 * a.sqrt() * al;
    match b.t.as_str() {
        "PK" => [1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a],
        "LSC" => [
            a * ((a + 1.0) - (a - 1.0) * c + sq),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - sq),
            (a + 1.0) + (a - 1.0) * c + sq,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - sq,
        ],
        "HSC" => [
            a * ((a + 1.0) + (a - 1.0) * c + sq),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sq),
            (a + 1.0) - (a - 1.0) * c + sq,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sq,
        ],
        "LP" => [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al],
        "HP" => [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al],
        "BP" => [al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al],
        "NO" => [1.0, -2.0 * c, 1.0, 1.0 + al, -2.0 * c, 1.0 - al],
        "AP" => [1.0 - al, -2.0 * c, 1.0 + al, 1.0 + al, -2.0 * c, 1.0 - al],
        _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    }
}

/// Magnitude (dB) of a biquad at frequency `f`.
pub fn mag(co: &[f64; 6], f: f64, fs: f64) -> f64 {
    let w = 2.0 * PI * f / fs;
    let (c1, c2) = (w.cos(), (2.0 * w).cos());
    let [b0, b1, b2, a0, a1, a2] = *co;
    let n = b0 * b0 + b1 * b1 + b2 * b2 + 2.0 * (b0 * b1 + b1 * b2) * c1 + 2.0 * b0 * b2 * c2;
    let d = a0 * a0 + a1 * a1 + a2 * a2 + 2.0 * (a0 * a1 + a1 * a2) * c1 + 2.0 * a0 * a2 * c2;
    10.0 * (n / d).max(1e-20).log10()
}

/// One band's response on the grid (ignores `on`, like the graph's selected-band shading).
pub fn band_curve(b: &Band) -> Curve {
    let co = coefs(b, FS);
    grid().iter().map(|&f| mag(&co, f, FS)).collect()
}

/// Summed response of the enabled bands. `TILT` is an exact dB/octave line through 633 Hz.
pub fn sum_curve(bands: &[Band]) -> Curve {
    let g = grid();
    let mut out = vec![0.0; NG];
    for b in bands.iter().filter(|b| b.on) {
        if b.t == "TILT" {
            let s = b.slope.unwrap_or(0.0);
            for (o, &f) in out.iter_mut().zip(g) {
                *o += s * (f / 633.0).log2();
            }
            continue;
        }
        let co = coefs(b, FS);
        for (o, &f) in out.iter_mut().zip(g) {
            *o += mag(&co, f, FS);
        }
    }
    out
}

/// Largest boost (dB, never below 0) of a set of bands: what automatic headroom removes.
pub fn max_boost(bands: &[Band]) -> f64 {
    sum_curve(bands).into_iter().fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(c: &Curve, f: f64) -> f64 {
        let i = grid().iter().position(|&x| x >= f).unwrap();
        c[i]
    }

    #[test]
    fn peak_has_its_gain_at_centre() {
        let c = band_curve(&Band::peak(1000.0, 6.0, 1.0));
        assert!((at(&c, 1000.0) - 6.0).abs() < 0.05);
        assert!(at(&c, 20.0).abs() < 0.05);
    }

    #[test]
    fn shelves_reach_their_gain() {
        let lo = band_curve(&Band::of("LSC", 105.0, 5.0, 0.7));
        assert!((lo[0] - 5.0).abs() < 0.2);
        let hi = band_curve(&Band::of("HSC", 3000.0, -4.0, 0.7));
        assert!((hi[NG - 1] + 4.0).abs() < 0.2);
    }

    #[test]
    fn off_bands_and_tilt() {
        let mut b = Band::peak(1000.0, 6.0, 1.0);
        b.on = false;
        assert!(sum_curve(&[b]).iter().all(|v| v.abs() < 1e-12));
        let t = Band { t: "TILT".into(), slope: Some(1.0), ..Band::peak(0.0, 0.0, 1.0) };
        let c = sum_curve(&[t]);
        assert!((at(&c, 1266.0) - 1.0).abs() < 0.02); // one octave above the 633 Hz pivot
    }

    #[test]
    fn band_json_matches_the_interface() {
        let b: Band = serde_json::from_str(r#"{"on":true,"t":"PK","f":100,"g":-3,"q":0.7,"lock":false}"#).unwrap();
        assert_eq!(b, Band::of("PK", 100.0, -3.0, 0.7));
        let t: Band = serde_json::from_str(r#"{"on":true,"t":"TILT","slope":0.5}"#).unwrap();
        assert_eq!(t.slope, Some(0.5));
    }
}
