//! The text Equalizer APO reads (`sculpt-eq.txt`) and the exports.

use super::eq::Eq;
use super::js::{short, to_fixed};
use super::state::{Slot, State};
use sculpt_dsp::loudness::{weighted_level, Programme, Weighting};

const MUTED: f64 = -120.0;

/// The blind test: A is the EQ switched off, B the EQ, X one of them, all at the same loudness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlindTest {
    pub playing: Heard,
    pub x_is_eq: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    A,
    B,
    X,
}
pub struct FileText {
    pub text: String,
    /// The blind test's flat side would have needed more than 0 dB to be as loud as the EQ.
    pub clamped: bool,
}

impl State {
    fn loudness(&self, eq: &Eq) -> f64 {
        let weighting = match self.cmp.weight.as_str() {
            "none" => Weighting::None,
            "A" => Weighting::A,
            _ => Weighting::K,
        };
        let programme = if self.cmp.prog == "pink" { Programme::Pink } else { Programme::Iec };
        weighted_level(&eq.curve(), weighting, programme)
    }
    /// Gain added while slot B plays, so that it is as loud as slot A.
    pub fn compare_gain(&self) -> f64 {
        let (Slot::B, Some(a)) = (self.live.slot, &self.live.slots[0]) else { return 0.0 };
        self.cmp.offset + if self.cmp.matched { self.loudness(a) - self.loudness(&self.eq) } else { 0.0 }
    }

    /// What `sculpt-eq.txt` should hold right now.
    pub fn file_text(&self) -> FileText {
        let plain = |text: String| FileText { text, clamped: false };
        if let Some(t) = &self.live.blind_test {
            return self.blind_test_text(t);
        }
        if self.live.connection_test {
            return plain("# Sculpt EQ: connection test\nPreamp: -30 dB\n".into());
        }
        if self.live.eq_by_ear {
            let pre = to_fixed(if self.mute { MUTED } else { self.vol }, 1);
            return plain(format!("# Sculpt EQ: EQ by ear (EQ off while matching)\nPreamp: {pre} dB\n"));
        }
        if self.bypass {
            return plain("# Sculpt EQ: bypassed\n".into());
        }
        // inspect: only the band's own frequency region
        if let Some((i, b)) = self.live.inspect.and_then(|i| Some((i, self.bands().get(i)?))) {
            return plain(format!(
                "# Sculpt EQ: inspecting band {}\nPreamp: {} dB\nFilter: ON BP Fc {} Hz Q {}\n",
                i + 1, to_fixed(self.vol + self.eq.trim.min(0.0), 1), short(b.f, 1), short(b.q.max(0.5), 3)
            ));
        }
        plain(self.config(&self.eq, if self.mute { MUTED } else { self.levels().total }, true))
    }

    fn blind_test_text(&self, t: &BlindTest) -> FileText {
        let with_eq = t.playing == Heard::B || (t.playing == Heard::X && t.x_is_eq);
        let pre = self.levels().preamp + self.vol;
        let (text, clamped) = if with_eq {
            (self.config(&self.eq, pre, true), false)
        } else {
            let want = pre + self.loudness(&self.eq);
            let flat = Eq { ms: self.eq.ms, ..self.eq.cleared() };
            (self.config(&flat, want.min(0.0), true), want > 0.05)
        };
        FileText { text: format!("# Sculpt EQ: blind test ({})\n{text}", if with_eq { "eq" } else { "flat" }), clamped }
    }

    /// The parametric export: the EQ alone, without volume, routing or convolution.
    pub fn export_text(&self) -> String {
        let pre = match (self.auto_pre, self.ahr_export) {
            (true, false) => 0.0,
            _ => self.levels().preamp,
        };
        self.config(&self.eq, pre, false)
    }
    /// The left channel's curve as one GraphicEQ line.
    pub fn graphic_eq_text(&self) -> String {
        let curve = self.eq.curve();
        let peak = curve.iter().copied().fold(0.0, f64::max);
        sculpt_dsp::apo::graphic_eq(&curve, if self.auto_pre { -peak } else { self.eq.trim })
    }

    fn config(&self, eq: &Eq, pre: f64, routing: bool) -> String {
        let mut out = vec!["# Sculpt EQ".to_string(), format!("Preamp: {} dB", to_fixed(pre, 1))];
        let mut add = |s: &str| out.push(s.into());
        if routing {
            if !self.conv.path.is_empty() && self.conv.on {
                add(&format!("Convolution: {}", self.conv.path));
                if self.conv.swap {
                    add("Copy: L=R R=L");
                }
            }
            if self.polarity {
                add("Copy: L=-1*L R=-1*R");
            }
            if self.mono {
                add("Copy: L=0.5*L+0.5*R R=0.5*L+0.5*R");
            }
        }
        let c = eq.channels();
        let lines = sculpt_dsp::apo::filter_lines;
        if c.mid_side {
            add("Copy: L=0.5*L+0.5*R R=0.5*L+-0.5*R");
        }
        // sides that differ only in a band's name are still written per channel, as in the JavaScript interface
        if !c.mid_side && eq.sides_match() {
            out.extend(lines(&c.a));
        } else {
            out.push("Channel: L".into());
            out.extend(lines(&c.a));
            out.push("Channel: R".into());
            out.extend(lines(&c.b));
            out.push("Channel: all".into());
        }
        if c.mid_side {
            out.push("Copy: L=L+R R=L+-1*R".into());
        }
        out.join("\n") + "\n"
    }
}
