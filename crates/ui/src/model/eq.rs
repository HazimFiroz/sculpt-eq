//! The EQ itself: what undo, the A/B slots and presets keep, and the filters it turns into.

use super::{js, saved_fields};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One band. `extra` keeps fields this version doesn't know.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Band {
    pub on: bool,
    /// Equalizer APO's filter type: PK, LSC, HSC, LP, HP, BP, NO, AP.
    pub t: String,
    #[serde(with = "js::number")]
    pub f: f64,
    #[serde(with = "js::number")]
    pub g: f64,
    #[serde(with = "js::number")]
    pub q: f64,
    pub lock: bool,
    /// The user's own name for it; without one, the interface describes the band.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl Default for Band {
    fn default() -> Self {
        Band { on: true, t: "PK".into(), f: 1000.0, g: 0.0, q: 1.0, lock: false, name: None, extra: Map::new() }
    }
}
impl Band {
    pub fn at(f: f64) -> Self {
        Band { f, ..Band::default() }
    }
}

impl From<&Band> for sculpt_dsp::Band {
    fn from(b: &Band) -> Self {
        sculpt_dsp::Band { on: b.on, lock: b.lock, ..sculpt_dsp::Band::of(&b.t, b.f, b.g, b.q) }
    }
}

/// A tilt over the whole range (`full`), bass against treble (`bt`) or around the midrange (`mid`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tilt {
    pub mode: String,
    #[serde(with = "js::number")]
    pub amt: f64,
    /// A straight line in dB per octave instead of two shelves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
}
impl Default for Tilt {
    fn default() -> Self {
        Tilt { mode: "full".into(), amt: 0.0, exact: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crossfeed {
    pub on: bool,
    pub preset: String,
    #[serde(with = "js::number")]
    pub fc: f64,
    #[serde(with = "js::number")]
    pub feed: f64,
}
impl Default for Crossfeed {
    fn default() -> Self {
        Crossfeed { on: false, preset: "chumoy".into(), fc: 700.0, feed: 6.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eq {
    pub l: Vec<Band>,
    pub r: Vec<Band>,
    pub m: Vec<Band>,
    pub s: Vec<Band>,
    /// The user's own preamp, used when Auto is off.
    pub trim: f64,
    pub tilt: Tilt,
    /// Percent: scales the gain of every peak.
    pub contrast: f64,
    /// Mid/side instead of left/right.
    pub ms: bool,
    pub xf: Crossfeed,
}
saved_fields!(Eq {
    "L" => l, "R" => r, "M" => m, "S" => s, "trim" => trim, "tilt" => tilt, "contrast" => contrast, "ms" => ms, "xf" => xf,
});

/// What goes to one channel (left or mid, and right or side).
pub struct Channels {
    pub mid_side: bool,
    pub a: Vec<sculpt_dsp::Band>,
    pub b: Vec<sculpt_dsp::Band>,
}

impl Eq {
    /// Take over the parts that `saved` has and keep the rest.
    pub fn read(&mut self, saved: &Map<String, Value>) {
        self.read_fields(saved);
    }
    pub fn write(&self, out: &mut Map<String, Value>) {
        self.write_fields(out);
    }
    /// The EQ switched off: no filters, tone shaping or crossfeed. The preamp and the crossfeed's settings are kept.
    pub fn cleared(&self) -> Eq {
        Eq { trim: self.trim, xf: Crossfeed { on: false, ..self.xf.clone() }, ..Eq::default() }
    }
    pub fn sides_match(&self) -> bool {
        self.l == self.r
    }

    /// The text saved as `presetHash`, exactly as the JavaScript interface writes it.
    pub fn fingerprint(&self) -> String {
        #[derive(Serialize)]
        struct Num(#[serde(with = "js::number")] f64);
        serde_json::to_string(&(&self.l, &self.r, &self.m, &self.s, Num(self.trim), &self.tilt, Num(self.contrast), self.ms, &self.xf)).unwrap_or_default()
    }
    pub fn matches_fingerprint(&self, saved: &str) -> bool {
        let now = self.fingerprint();
        now == saved || matches!((serde_json::from_str(&now), serde_json::from_str(saved)), (Ok(a), Ok(b)) if js::same_value(&a, &b))
    }

    /// The bands with contrast and tilt applied.
    pub fn effective(&self, bands: &[Band]) -> Vec<sculpt_dsp::Band> {
        let scale = if self.contrast == 0.0 { 1.0 } else { 1.0 + self.contrast / 100.0 };
        let filter = |b: &Band| {
            let mut out = sculpt_dsp::Band::from(b);
            if b.t == "PK" {
                out.g *= scale;
            }
            out
        };
        bands.iter().map(filter).chain(self.tilt.filters()).collect()
    }
    pub fn channels(&self) -> Channels {
        if !self.ms && !self.xf.on {
            return Channels { mid_side: false, a: self.effective(&self.l), b: self.effective(&self.r) };
        }
        // crossfeed works on mid and side, so without mid/side editing both get the left channel's EQ
        let (mid, side) = if self.ms { (&self.m, &self.s) } else { (&self.l, &self.l) };
        let mut c = Channels { mid_side: true, a: self.effective(mid), b: self.effective(side) };
        if self.xf.on {
            let feed = 10f64.powf(-self.xf.feed / 20.0);
            let shelf = |g: f64| sculpt_dsp::Band::of("LSC", self.xf.fc, js::round_to(20.0 * g.log10(), 2), 0.5);
            c.a.push(shelf(1.0 + feed));
            c.b.push(shelf(1.0 - feed));
        }
        c
    }
    /// The largest boost on either channel, in dB, never below 0.
    pub fn peak_boost(&self) -> f64 {
        let c = self.channels();
        sculpt_dsp::filters::max_boost(&c.a).max(sculpt_dsp::filters::max_boost(&c.b))
    }
    /// It changes the sound, if only a little.
    pub fn is_audible(&self) -> bool {
        let c = self.channels();
        [c.a, c.b].iter().any(|b| sculpt_dsp::filters::sum_curve(b).iter().any(|v| v.abs() > 0.005))
    }
    /// The response of the left (or mid) channel, used to compare loudness.
    pub fn curve(&self) -> sculpt_dsp::Curve {
        sculpt_dsp::filters::sum_curve(&self.channels().a)
    }
}

impl Tilt {
    fn filters(&self) -> Vec<sculpt_dsp::Band> {
        if self.amt == 0.0 {
            return Vec::new();
        }
        if self.exact == Some(true) {
            return vec![sculpt_dsp::Band { slope: Some(self.amt), ..sculpt_dsp::Band::of("TILT", 1000.0, 0.0, 1.0) }];
        }
        // every pair pivots around 633 Hz
        let (lo, hi, q) = match self.mode.as_str() {
            "bt" => (60.0, 6700.0, 0.7),
            "mid" => (316.0, 1266.0, 0.7),
            _ => (120.0, 3300.0, 0.35),
        };
        let g = js::round_to(self.amt / 2.0, 3);
        vec![sculpt_dsp::Band::of("LSC", lo, g, q), sculpt_dsp::Band::of("HSC", hi, -g, q)]
    }
}
