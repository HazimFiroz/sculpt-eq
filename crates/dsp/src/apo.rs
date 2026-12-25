//! Equalizer APO text: writing filter lines and reading Equalizer APO / Peace / AutoEQ / squig.link files.

use crate::filters::{has_gain, Band, TYPES};
use crate::grid::{index_of, NG};
use serde::Serialize;

/// Fixed decimals with trailing zeros (and a bare point) removed, like `1000`, `0.707`.
pub fn num(n: f64, d: usize) -> String {
    let s = fixed(n, d);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s.is_empty() || s == "-0" { "0".into() } else { s }
}

/// `d` decimals, ties rounded away from zero (as JavaScript's `toFixed` does) rather than to even.
pub fn fixed(n: f64, d: usize) -> String {
    let p = 10f64.powi(d as i32);
    format!("{:.d$}", (n * p).round() / p)
}

/// Exact tilt: a straight dB/octave line through 633 Hz as an Equalizer APO GraphicEQ (FIR) filter.
pub fn tilt_line(slope: f64) -> String {
    format!(
        "GraphicEQ: 20 {:.2}; 633 0; 20000 {:.2}",
        slope * (20f64 / 633.0).log2(),
        slope * (20000f64 / 633.0).log2()
    )
}

pub fn filter_line(b: &Band) -> String {
    if b.t == "TILT" {
        return tilt_line(b.slope.unwrap_or(0.0));
    }
    let mut s = format!("Filter: {} {} Fc {} Hz", if b.on { "ON" } else { "OFF" }, b.t, num(b.f, 1));
    if has_gain(&b.t) {
        let g = fixed(b.g, 2);
        s += &format!(" Gain {} dB", g.strip_suffix('0').unwrap_or(&g));
    }
    s + &format!(" Q {}", num(b.q, 3))
}

pub fn filter_lines(bands: &[Band]) -> Vec<String> {
    bands.iter().map(filter_line).collect()
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Parsed {
    #[serde(rename = "L")]
    pub l: Vec<Band>,
    #[serde(rename = "R")]
    pub r: Vec<Band>,
    pub pre: Option<f64>,
    /// The file had channel-specific sections.
    pub split: bool,
}

/// `key : rest` with `key` matched case-insensitively (spaces allowed before the colon).
fn after_key<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let l = line.trim_start();
    if l.len() < key.len() || !l[..key.len()].eq_ignore_ascii_case(key) {
        return None;
    }
    Some(&l[key.len()..])
}

fn lead_num(s: &str) -> Option<f64> {
    let s = s.trim_start();
    let end = s.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (c == '-' && i == 0) || (c == '+' && i == 0))).map_or(s.len(), |(i, _)| i);
    s[..end].parse().ok()
}

/// Parse filters from Equalizer APO / Peace / AutoEQ / squig.link text.
pub fn parse_config(text: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut ch = "all";
    for line in text.lines() {
        if let Some(rest) = after_key(line, "preamp") {
            if let Some(v) = rest.trim_start().strip_prefix(':').and_then(lead_num) {
                out.pre = Some(v);
            }
            continue;
        }
        if let Some(rest) = after_key(line, "channel") {
            if let Some(v) = rest.trim_start().strip_prefix(':') {
                let v = v.trim().to_ascii_uppercase();
                ch = match v.as_str() {
                    "L" | "FL" | "1" => "L",
                    "R" | "FR" | "2" => "R",
                    _ => "all",
                };
                if ch != "all" {
                    out.split = true;
                }
            }
            continue;
        }
        let Some(rest) = after_key(line, "filter") else { continue };
        // optional filter number, then the colon
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '\t');
        let Some(rest) = rest.strip_prefix(':') else { continue };
        let toks: Vec<&str> = rest.split_whitespace().collect();
        if toks.len() < 2 {
            continue;
        }
        let on = match toks[0].to_ascii_uppercase().as_str() {
            "ON" => true,
            "OFF" => false,
            _ => continue,
        };
        let mut t = toks[1].to_ascii_uppercase();
        t = match t.as_str() {
            "LPQ" => "LP".into(),
            "HPQ" => "HP".into(),
            "LS" | "LSQ" => "LSC".into(),
            "HS" | "HSQ" => "HSC".into(),
            _ => t,
        };
        if !TYPES.contains(&t.as_str()) {
            continue;
        }
        let val = |key: &str| toks.iter().position(|x| x.eq_ignore_ascii_case(key)).and_then(|i| toks.get(i + 1)).and_then(|v| lead_num(v));
        let Some(f) = val("Fc") else { continue };
        let b = Band { on, t, f, g: val("Gain").unwrap_or(0.0), q: val("Q").unwrap_or(0.707), slope: None, lock: false };
        if ch != "R" {
            out.l.push(b.clone());
        }
        if ch != "L" {
            out.r.push(b);
        }
    }
    out
}

/// One `GraphicEQ:` line (127 log-spaced points, 20 Hz–20 kHz) of a curve plus a preamp.
pub fn graphic_eq(curve: &[f64], pre: f64) -> String {
    let at = |f: f64| {
        let i = index_of(f);
        let a = i.floor().max(0.0) as usize;
        let b = (a + 1).min(NG - 1);
        let t = i - a as f64;
        curve[a.min(NG - 1)] * (1.0 - t) + curve[b] * t
    };
    let mut seen = Vec::new();
    let mut pts = Vec::new();
    for i in 0..127 {
        let f = (20.0 * 1000f64.powf(i as f64 / 126.0)).round();
        if seen.contains(&(f as i64)) {
            continue;
        }
        seen.push(f as i64);
        pts.push(format!("{} {:.1}", f as i64, at(f) + pre));
    }
    format!("GraphicEQ: {}", pts.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_equalizer_apo() {
        assert_eq!(filter_line(&Band::of("PK", 1000.0, -3.5, 0.707)), "Filter: ON PK Fc 1000 Hz Gain -3.5 dB Q 0.707");
        assert_eq!(filter_line(&Band::of("PK", 105.25, 2.0, 1.0)), "Filter: ON PK Fc 105.3 Hz Gain 2.0 dB Q 1");
        assert_eq!(filter_line(&Band::of("HP", 30.0, 0.0, 0.5)), "Filter: ON HP Fc 30 Hz Q 0.5");
        assert_eq!(num(-0.0001, 1), "0");
    }

    #[test]
    fn parses_round_trip_and_variants() {
        let text = "Preamp: -6.2 dB\nFilter 1: ON PK Fc 100 Hz Gain -3 dB Q 0.7\nfilter: off ls fc 80 hz gain 4 db q 0.7\nFilter 3: ON LPQ Fc 15000 Hz Q 0.71\nFilter: ON XYZ Fc 1 Hz\n";
        let p = parse_config(text);
        assert_eq!(p.pre, Some(-6.2));
        assert_eq!(p.l.len(), 3);
        assert_eq!(p.l[1].t, "LSC");
        assert!(!p.l[1].on);
        assert_eq!(p.l[2].t, "LP");
        assert_eq!(p.l, p.r);
        let again = parse_config(&filter_lines(&p.l).join("\n"));
        assert_eq!(again.l, p.l);
    }

    #[test]
    fn channel_sections() {
        let p = parse_config("Channel: R\nFilter: ON PK Fc 100 Hz Gain 1 dB Q 1\nChannel: all\nFilter: ON PK Fc 200 Hz Gain 1 dB Q 1");
        assert!(p.split);
        assert_eq!((p.l.len(), p.r.len()), (1, 2));
    }

    #[test]
    fn graphic_eq_has_127_unique_points() {
        let s = graphic_eq(&vec![1.0; NG], -1.0);
        assert!(s.starts_with("GraphicEQ: 20 0.0; "));
        assert!(s.ends_with("20000 0.0"));
    }
}
