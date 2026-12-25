//! The sums behind the Tests tab: a filter for a resonance between two marks, EQ by ear, and the blind test.

use super::eq::Band;
use super::js::round_to;
use sculpt_dsp::fit::{fit_bands, FitOptions};
use sculpt_dsp::grid::{grid_raw, smooth, NG};
use sculpt_dsp::loudness::equal_loudness_spl;

/// The filter over a range: in its middle on a logarithmic scale, and as wide as the range. Returns its frequency and Q.
pub fn filter_between(a: f64, b: f64) -> (f64, f64) {
    let f = (a * b).sqrt();
    (f, round_to(f / (a - b).abs().max(1.0), 2).clamp(0.3, 30.0))
}

// ---------------- EQ by ear ----------------

/// The bands to match, in Hz, against noise at `REFERENCE`.
pub const EAR_BANDS: [f64; 10] = [63.0, 125.0, 250.0, 500.0, 2000.0, 3150.0, 4000.0, 6300.0, 8000.0, 10000.0];
const REFERENCE: f64 = 1000.0;
/// The loudness level whose ISO 226 contour the result aims for.
pub const PHON: f64 = 70.0;

/// The level that made each band as loud as the reference, for the bands that were matched. Per band the result says how
/// much quieter (positive) the headphone is than equal loudness predicts, sorted by frequency.
pub fn ear_correction(matched: &[Option<f64>]) -> Vec<(f64, f64)> {
    let extra = |f| equal_loudness_spl(f, PHON) - equal_loudness_spl(REFERENCE, PHON);
    let mut all: Vec<_> = EAR_BANDS.iter().zip(matched).filter_map(|(&f, m)| Some((f, (*m)? - extra(f)))).collect();
    all.push((REFERENCE, 0.0));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}
/// Filters that even the correction out, by 0 to 1.
pub fn ear_bands(correction: &[(f64, f64)], strength: f64) -> Vec<Band> {
    let points: Vec<_> = correction.iter().map(|&(f, c)| (f, c.clamp(-10.0, 10.0))).collect();
    let curve: Vec<f64> = smooth(&grid_raw(&points), 3.0).iter().map(|v| -v).collect();
    let options = FitOptions { n: 6, shelf: true, lo: 40.0, hi: 12000.0, strength };
    fit_bands(&curve, &vec![0.0; NG], &[], &options).bands.iter().map(Band::from).collect()
}

// ---------------- blind test ----------------

/// The chance of at least `hits` right answers in `trials` by guessing.
pub fn chance_of_guessing(hits: u32, trials: u32) -> f64 {
    let ways = |k: u32| (1..=k).fold(1.0, |c, j| c * f64::from(trials - k + j) / f64::from(j));
    (hits..=trials).map(ways).sum::<f64>() / 2f64.powi(trials as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resonance() {
        assert_eq!(filter_between(4000.0, 1000.0), (2000.0, 0.67));
        assert_eq!(filter_between(1000.0, 1000.0).1, 30.0);
        assert_eq!(filter_between(20.0, 20000.0).1, 0.3);
    }

    #[test]
    fn guessing() {
        assert_eq!(chance_of_guessing(0, 10), 1.0);
        assert_eq!(chance_of_guessing(10, 10), 1.0 / 1024.0);
        assert_eq!(chance_of_guessing(9, 10), 11.0 / 1024.0);
    }

    #[test]
    fn a_headphone_that_already_sounds_even() {
        let even: Vec<_> = EAR_BANDS.iter().map(|&f| Some(equal_loudness_spl(f, PHON) - equal_loudness_spl(REFERENCE, PHON))).collect();
        assert!(ear_correction(&even).iter().all(|c| c.1.abs() < 1e-9));
        let one = ear_correction(&[Some(0.0)]);
        assert_eq!((one.len(), one[1]), (2, (1000.0, 0.0)));
    }
}
