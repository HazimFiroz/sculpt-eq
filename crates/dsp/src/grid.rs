//! The log-frequency grid everything is drawn and fitted on, plus curve helpers.

use std::sync::OnceLock;

/// Number of grid points from 20 Hz to 20 kHz (log spaced, about 48 per octave).
pub const NG: usize = 480;
pub type Curve = Vec<f64>;

pub fn grid() -> &'static [f64] {
    static G: OnceLock<Vec<f64>> = OnceLock::new();
    G.get_or_init(|| (0..NG).map(|i| 20.0 * 1000f64.powf(i as f64 / (NG - 1) as f64)).collect())
}

/// Grid points per octave.
pub fn ppo() -> f64 {
    (NG - 1) as f64 / 1000f64.log2()
}

/// Fractional grid index of a frequency.
pub fn index_of(f: f64) -> f64 {
    (f / 20.0).ln() / 1000f64.ln() * (NG - 1) as f64
}

/// Log-frequency interpolation in sorted `(freq, dB)` points; flat beyond the ends.
pub fn interp(pts: &[(f64, f64)], f: f64) -> f64 {
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    if f <= first.0 {
        return first.1;
    }
    if f >= last.0 {
        return last.1;
    }
    let (mut lo, mut hi) = (0, pts.len() - 1);
    while hi - lo > 1 {
        let m = (lo + hi) / 2;
        if pts[m].0 <= f {
            lo = m;
        } else {
            hi = m;
        }
    }
    let t = (f / pts[lo].0).ln() / (pts[hi].0 / pts[lo].0).ln();
    pts[lo].1 + t * (pts[hi].1 - pts[lo].1)
}

/// Fractional-octave smoothing (`n` = 1/n octave; 0 = none), a boxcar on the log grid.
pub fn smooth(arr: &[f64], n: f64) -> Curve {
    if n <= 0.0 {
        return arr.to_vec();
    }
    let h = (ppo() / n / 2.0).round().max(0.0) as usize;
    let mut pre = vec![0.0; arr.len() + 1];
    for (i, v) in arr.iter().enumerate() {
        pre[i + 1] = pre[i] + v;
    }
    (0..arr.len())
        .map(|i| {
            let a = i.saturating_sub(h);
            let b = (i + h).min(arr.len() - 1);
            (pre[b + 1] - pre[a]) / (b - a + 1) as f64
        })
        .collect()
}

/// Shift a curve so its average between 900 and 1100 Hz is 0 dB.
pub fn normalize_1k(arr: &[f64]) -> Curve {
    let (mut s, mut n) = (0.0, 0.0);
    for (v, &f) in arr.iter().zip(grid()) {
        if f > 900.0 && f < 1100.0 {
            s += v;
            n += 1.0;
        }
    }
    let o = s / n;
    arr.iter().map(|v| v - o).collect()
}

/// Read `frequency, dB` pairs from a text/CSV export (squig.link, REW, AutoEQ…), sorted by frequency.
/// Header lines and anything unparsable are skipped.
pub fn parse_fr(text: &str) -> Vec<(f64, f64)> {
    let mut pts: Vec<(f64, f64)> = text
        .lines()
        .filter_map(|l| {
            let mut it = l.trim().split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|s| !s.is_empty());
            let f: f64 = it.next()?.parse().ok()?;
            let v: f64 = it.next()?.parse().ok()?;
            (f > 0.0 && f.is_finite() && v.is_finite()).then_some((f, v))
        })
        .collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    pts.dedup_by(|a, b| a.0 == b.0);
    pts
}

/// Resample points onto the grid without normalising.
pub fn grid_raw(pts: &[(f64, f64)]) -> Curve {
    grid().iter().map(|&f| interp(pts, f)).collect()
}

/// Resample points onto the grid and normalise to 0 dB at 1 kHz (how measurements are stored).
pub fn grid_from_pts(pts: &[(f64, f64)]) -> Curve {
    normalize_1k(&grid_raw(pts))
}

/// Roughness above 1 kHz after removing a 1/6-octave trend: tiny values mean the file is already smoothed.
pub fn roughness(arr: &[f64]) -> f64 {
    let sm = smooth(arr, 6.0);
    let (mut s, mut n) = (0.0, 0.0);
    for i in 0..arr.len() {
        let f = grid()[i];
        if f > 1000.0 && f < 10000.0 {
            s += (arr[i] - sm[i]).powi(2);
            n += 1.0;
        }
    }
    (s / n).sqrt()
}

/// Average several dB curves in the amplitude domain (how squig.link averages L/R and samples).
pub fn amp_avg(curves: &[&[f64]]) -> Curve {
    if curves.len() == 1 {
        return curves[0].to_vec();
    }
    (0..NG)
        .map(|i| 20.0 * (curves.iter().map(|c| 10f64.powf(c[i] / 20.0)).sum::<f64>() / curves.len() as f64).log10())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_spans_the_audible_band() {
        let g = grid();
        assert_eq!(g.len(), NG);
        assert!((g[0] - 20.0).abs() < 1e-9 && (g[NG - 1] - 20000.0).abs() < 1e-6);
        assert!((index_of(20000.0) - (NG - 1) as f64).abs() < 1e-9);
    }

    #[test]
    fn parses_exports_with_headers_and_indent() {
        let pts = parse_fr("Frequency,Raw\n  20, 1\n1000;0\n20000\t-3\n500 2\n500 9\njunk");
        assert_eq!(pts, vec![(20.0, 1.0), (500.0, 2.0), (1000.0, 0.0), (20000.0, -3.0)]);
    }

    #[test]
    fn interp_is_log_linear_and_flat_outside() {
        let pts = [(100.0, 0.0), (400.0, 6.0)];
        assert!((interp(&pts, 200.0) - 3.0).abs() < 1e-12);
        assert_eq!(interp(&pts, 10.0), 0.0);
        assert_eq!(interp(&pts, 1e5), 6.0);
    }

    #[test]
    fn normalises_and_smooths() {
        let c = grid_from_pts(&[(20.0, 10.0), (20000.0, 10.0)]);
        assert!(c.iter().all(|v| v.abs() < 1e-9));
        let s = smooth(&vec![1.0; NG], 12.0);
        assert!(s.iter().all(|v| (v - 1.0).abs() < 1e-12));
    }
}
