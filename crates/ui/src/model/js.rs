//! JavaScript's number formatting, which the saved data and the Equalizer APO file depend on.

use serde::{Deserialize, Deserializer, Serializer};
use serde_json::Value;

/// `Number.prototype.toFixed`: rounds the exact value of the double, and exact ties away from zero.
/// (`sculpt_dsp::apo::fixed` multiplies first, so it writes -0.15 as "-0.2" where JavaScript writes "-0.1".)
pub fn to_fixed(x: f64, d: usize) -> String {
    let a = x.abs();
    // a tie has nothing but zeros after its 5; doubles that are merely close to one differ well within 30 digits
    let exact = format!("{a:.*}", d + 30);
    let tie = exact.ends_with(&format!("5{}", "0".repeat(29)));
    let p = 10f64.powi(d as i32);
    let s = if tie { format!("{:.d$}", (a * p + 0.5).floor() / p) } else { format!("{a:.d$}") };
    if x < 0.0 {
        format!("-{s}")
    } else {
        s
    }
}

/// `+x.toFixed(d)`
pub fn round_to(x: f64, d: usize) -> f64 {
    to_fixed(x, d).parse().unwrap_or(x)
}

/// `Math.round`: halves go up.
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Fixed decimals without trailing zeros: `1000`, `0.707`.
pub fn short(x: f64, d: usize) -> String {
    let s = to_fixed(x, d);
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}

/// A number typed by the user, like the interface has always read them: units are ignored, `1.5k` is 1500, and anything
/// after the number too.
pub fn parse_num(text: &str) -> Option<f64> {
    let s = text.trim().to_lowercase().replace("hz", "").replace("db", "").replace('%', "");
    let s = s.trim();
    let (s, scale) = s.strip_suffix('k').map_or((s, 1.0), |s| (s, 1000.0));
    let s = s.trim_start();
    // the longest beginning that is a number, as `parseFloat` does; words such as "nan" and "infinity" are not
    let digits = s.find(|c: char| !(c.is_ascii_digit() || "+-.e".contains(c))).unwrap_or(s.len());
    (1..=digits).rev().find_map(|n| s[..n].parse::<f64>().ok()).filter(|v| v.is_finite()).map(|v| v * scale)
}

/// `#[serde(with = "js::number")]`: whole numbers are written without `.0`, as `JSON.stringify` does. Reading accepts
/// `null` (what JavaScript saves for NaN) as 0.
pub mod number {
    use super::*;

    pub fn serialize<S: Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
        if x.fract() == 0.0 && x.abs() < 9e15 {
            s.serialize_i64(*x as i64)
        } else {
            s.serialize_f64(*x)
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        Ok(match Value::deserialize(d)? {
            Value::Number(n) => n.as_f64().unwrap_or(0.0),
            Value::String(s) => s.trim().parse().unwrap_or(0.0),
            _ => 0.0,
        })
    }
}

/// Equal as data: the order of keys doesn't matter, and numbers may differ by the last digit, because the desktop app
/// sorts the keys and re-reads the numbers when it stores them.
pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap_or(0.0), b.as_f64().unwrap_or(0.0));
            (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_value(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same_value(v, w))),
        _ => a == b,
    }
}

/// `String(v || '')` for a value read from a file: texts and numbers, anything else is empty.
pub fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or(String::new(), |n| n.to_string()),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_fixed_like_javascript() {
        // expected values from Node
        for (x, d, want) in [
            (-0.15, 1, "-0.1"), (0.25, 1, "0.3"), (-0.25, 1, "-0.3"), (0.35, 1, "0.3"), (2.5, 0, "3"), (-0.04, 1, "-0.0"), (-0.0, 1, "0.0"),
            (1.005, 2, "1.00"), (0.125, 2, "0.13"), (9.95, 1, "9.9"), (99.95, 1, "100.0"), (1000.0, 1, "1000.0"), (1234.5678, 3, "1234.568"),
        ] {
            assert_eq!(to_fixed(x, d), want, "({x}).toFixed({d})");
        }
        for (t, want) in [("-3.5 dB", Some(-3.5)), ("1.5k", Some(1500.0)), ("2 kHz", Some(2000.0)), ("1,5", Some(1.0)), ("12abc", Some(12.0)), ("1e3", Some(1000.0)), ("3e", Some(3.0)), ("", None), ("abc", None), ("-", None)] {
            assert_eq!(parse_num(t), want, "{t}");
        }
        assert_eq!((short(1000.0, 1), short(0.5, 3), short(0.0, 1)), ("1000".into(), "0.5".into(), "0".into()));
    }
}
