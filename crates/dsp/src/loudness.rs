//! Loudness: squig.link-style phon normalisation (ISO 226) and weighted levels for A/B matching.

use crate::filters::mag;
use crate::grid::{grid, NG};
use crate::tables::*;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

struct PhonPar {
    a: f64,
    k: f64,
    c: f64,
    ff: f64,
}

fn phon_params() -> &'static [PhonPar] {
    static P: OnceLock<Vec<PhonPar>> = OnceLock::new();
    P.get_or_init(|| {
        let n = ISO226_F.len();
        let mut i = 0usize;
        grid()
            .iter()
            .map(|&f| {
                if i < n && f >= ISO226_F[i] {
                    i += 1;
                }
                let i0 = i.saturating_sub(1);
                let i1 = i.min(n - 1);
                let g = |t: &[f64; 29]| {
                    if i0 == i1 {
                        t[i0]
                    } else {
                        let l = (f.ln() - ISO226_F[i0].ln()) / (ISO226_F[i1].ln() - ISO226_F[i0].ln());
                        t[i0] + l * (t[i1] - t[i0])
                    }
                };
                let a = g(&ISO226_AF);
                let m = a * (4f64.log10() - 10.0 + g(&ISO226_LU) / 10.0);
                let k = 0.005076 / 10f64.powf(m) - 10f64.powf(a * g(&ISO226_TF) / 10.0);
                let c = 10f64.powf(9.4 + 4.0 * m) / NG as f64;
                let ffi = (0.5 + 48.0 * (f / 19.4806).log2()).floor().clamp(0.0, 479.0) as usize;
                PhonPar { a, k, c, ff: FREE_FIELD[ffi] }
            })
            .collect()
    })
}

/// Offset (dB) to add to a curve so its total loudness equals `target` phon: a port of
/// squig.link's `find_offset()` (Newton iteration on the ISO 226 loudness model).
pub fn phon_offset(fr: &[f64], target: f64) -> f64 {
    let par = phon_params();
    let l10 = 10f64.ln() / 10.0;
    let step = |o: f64| {
        let (mut v, mut d) = (0.0, 0.0);
        for (p, &x) in par.iter().zip(fr) {
            let v0 = (l10 * (x + o - p.ff)).exp();
            let v1 = p.k + v0.powf(p.a);
            v += p.c * v1.powi(4);
            d += l10 * v0 * p.a * v0.powf(p.a - 1.0) * p.c * 4.0 * v1.powi(3);
        }
        (v.ln() - target * l10) * (v / d)
    };
    let mut x = 0.0;
    for _ in 0..80 {
        let dx = step(x);
        x -= dx;
        if dx.abs() <= 0.01 || !dx.is_finite() {
            break;
        }
    }
    x
}

/// ISO 226:2003 equal-loudness contour: the sound pressure level (dB SPL) of a tone at `f` that sounds
/// as loud as a 1 kHz tone at `phon` dB. Parameters are interpolated on log frequency between table points.
pub fn equal_loudness_spl(f: f64, phon: f64) -> f64 {
    let f = f.clamp(ISO226_F[0], ISO226_F[ISO226_F.len() - 1]);
    let i = ISO226_F.iter().position(|&x| x >= f).unwrap_or(ISO226_F.len() - 1).max(1);
    let l = (f.ln() - ISO226_F[i - 1].ln()) / (ISO226_F[i].ln() - ISO226_F[i - 1].ln());
    let lerp = |t: &[f64; 29]| t[i - 1] + l * (t[i] - t[i - 1]);
    // the 2003 parameters (squig.link's normalisation above uses its own older set)
    let (af, lu, tf) = (lerp(&ISO226_2003_AF), lerp(&ISO226_2003_LU), lerp(&ISO226_2003_TF));
    let a = 4.47e-3 * (10f64.powf(0.025 * phon) - 1.15) + (0.4 * 10f64.powf((tf + lu) / 10.0 - 9.0)).powf(af);
    10.0 / af * a.log10() - lu + 94.0
}

/// Frequency weighting applied to the EQ's response before comparing loudness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weighting {
    #[serde(rename = "none")]
    None,
    A,
    /// ITU-R BS.1770 K-weighting (the pre-filter and RLB high-pass, at 48 kHz).
    K,
}

impl Weighting {
    pub fn parse(s: &str) -> Self {
        match s {
            "A" => Weighting::A,
            "none" => Weighting::None,
            _ => Weighting::K,
        }
    }
    pub fn db(self, f: f64) -> f64 {
        match self {
            Weighting::None => 0.0,
            Weighting::A => {
                let f2 = f * f;
                let ra = (12194f64.powi(2) * f2 * f2)
                    / ((f2 + 20.6f64.powi(2)) * ((f2 + 107.7f64.powi(2)) * (f2 + 737.9f64.powi(2))).sqrt() * (f2 + 12194f64.powi(2)));
                20.0 * ra.log10() + 2.0
            }
            Weighting::K => {
                mag(&[1.53512485958697, -2.69169618940638, 1.19839281085285, 1.0, -1.69065929318241, 0.73248077421585], f, 48000.0)
                    + mag(&[1.0, -2.0, 1.0, 1.0, -1.99004745483398, 0.99007225036621], f, 48000.0)
            }
        }
    }
}

/// The assumed spectrum of the music when comparing loudness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Programme {
    /// Equal energy per octave.
    #[serde(rename = "pink")]
    Pink,
    /// IEC 60268-1 simulated programme signal: pink noise shaped like typical music.
    #[serde(rename = "iec")]
    Iec,
}

impl Programme {
    pub fn parse(s: &str) -> Self {
        if s == "pink" {
            Programme::Pink
        } else {
            Programme::Iec
        }
    }
    /// Level (dB) of the programme spectrum relative to pink noise at frequency `f`.
    pub fn db(self, f: f64) -> f64 {
        match self {
            Programme::Pink => 0.0,
            Programme::Iec => iec_programme_db(f),
        }
    }
}

/// IEC 60268-1:1985 Clause 7, Table II: one-third-octave band levels of the simulated programme
/// signal relative to pink noise (dB). The standard defines the signal by this table; its RC filter
/// (Figure 2) is only one way of meeting it.
pub const IEC_60268_1: [(f64, f64); 31] = [
    (20.0, -13.5), (25.0, -10.2), (31.5, -7.4), (40.0, -5.2), (50.0, -3.5), (63.0, -2.3), (80.0, -1.4),
    (100.0, -0.9), (125.0, -0.5), (160.0, -0.2), (200.0, -0.1), (250.0, 0.0), (315.0, 0.0), (400.0, 0.0),
    (500.0, 0.0), (630.0, 0.0), (800.0, 0.0), (1000.0, -0.1), (1250.0, -0.3), (1600.0, -0.6), (2000.0, -1.0),
    (2500.0, -1.6), (3150.0, -2.5), (4000.0, -3.7), (5000.0, -5.1), (6300.0, -7.0), (8000.0, -9.4),
    (10000.0, -11.9), (12500.0, -14.8), (16000.0, -18.2), (20000.0, -21.6),
];

/// IEC 60268-1 programme-simulation noise relative to pink noise (dB), interpolated on log frequency.
pub fn iec_programme_db(f: f64) -> f64 {
    crate::grid::interp(&IEC_60268_1, f)
}

/// Level (dB) of a response curve heard through `w`, for programme material with spectrum `p`.
/// Grid points are log spaced, so each one carries an equal share of a pink spectrum.
pub fn weighted_level(curve: &[f64], w: Weighting, p: Programme) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    for (&f, &c) in grid().iter().zip(curve) {
        let e = 10f64.powf((w.db(f) + p.db(f)) / 10.0);
        num += e * 10f64.powf(c / 10.0);
        den += e;
    }
    10.0 * (num / den).log10()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filters::{sum_curve, Band};

    #[test]
    fn flat_eq_has_zero_level_under_any_weighting() {
        let flat = vec![0.0; NG];
        for w in [Weighting::None, Weighting::A, Weighting::K] {
            for p in [Programme::Pink, Programme::Iec] {
                assert!(weighted_level(&flat, w, p).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn a_weighting_is_zero_at_1k() {
        assert!(Weighting::A.db(1000.0).abs() < 0.05);
        assert!(Weighting::A.db(100.0) < -18.0);
    }

    #[test]
    fn gain_shifts_level_one_for_one() {
        let c = vec![3.0; NG];
        assert!((weighted_level(&c, Weighting::K, Programme::Iec) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn bass_boost_counts_for_less_under_k_than_unweighted() {
        let c = sum_curve(&[Band::of("LSC", 105.0, 6.0, 0.7)]);
        assert!(weighted_level(&c, Weighting::K, Programme::Pink) < weighted_level(&c, Weighting::None, Programme::Pink));
    }

    #[test]
    fn equal_loudness_contours() {
        // by definition a 1 kHz tone at N phon is N dB SPL
        for p in [40.0, 60.0, 80.0] {
            assert!((equal_loudness_spl(1000.0, p) - p).abs() < 0.3, "{p}");
        }
        // published ISO 226:2003 values (60 phon): about 79 dB at 100 Hz, about 56 dB at 3.15 kHz
        assert!((equal_loudness_spl(100.0, 60.0) - 79.0).abs() < 1.5);
        assert!((equal_loudness_spl(3150.0, 60.0) - 56.0).abs() < 1.5);
        // the bass needs relatively less boost at higher levels (contours flatten)
        let rise = |p: f64| equal_loudness_spl(63.0, p) - equal_loudness_spl(1000.0, p);
        assert!(rise(80.0) < rise(40.0));
    }

    #[test]
    fn iec_table_shape_and_total_power() {
        assert_eq!(iec_programme_db(400.0), 0.0);
        assert!((iec_programme_db(5000.0) + 5.1).abs() < 1e-9);
        // the clause's note: the whole signal is ~12.5 dB above one 0 dB third-octave band
        let total: f64 = IEC_60268_1.iter().map(|&(_, l)| 10f64.powf(l / 10.0)).sum();
        assert!((10.0 * total.log10() - 12.56).abs() < 0.02);
    }

    #[test]
    fn iec_counts_treble_boosts_for_less_than_pink() {
        let c = sum_curve(&[Band::of("HSC", 6000.0, 6.0, 0.7)]);
        assert!(weighted_level(&c, Weighting::K, Programme::Iec) < weighted_level(&c, Weighting::K, Programme::Pink) - 0.5);
    }

    #[test]
    fn phon_offset_hits_the_target() {
        let flat = vec![0.0; NG];
        let o40 = phon_offset(&flat, 40.0);
        let o60 = phon_offset(&flat, 60.0);
        assert!(o40.is_finite() && o60 > o40);
        // shifting the curve by the offset makes a second solve return ~0
        let shifted: Vec<f64> = flat.iter().map(|v| v + o40).collect();
        assert!(phon_offset(&shifted, 40.0).abs() < 0.05);
    }
}
