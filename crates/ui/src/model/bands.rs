//! What the band list and the band editor do to the bands.

use super::eq::Band;
use super::js;
use super::state::{Edit, State};
use sculpt_dsp::filters;

/// Below each frequency, the name of the region.
const REGIONS: [(f64, &str); 6] = [(60.0, "Sub-bass"), (250.0, "Bass"), (500.0, "Low mids"), (2000.0, "Mids"), (4000.0, "Upper mids"), (8000.0, "Presence")];
/// The types with their own button; the others are under "More types".
pub const COMMON_TYPES: [&str; 3] = ["PK", "LSC", "HSC"];

pub fn type_name(t: &str) -> &str {
    match t {
        "PK" => "Peak",
        "LSC" => "Low shelf",
        "HSC" => "High shelf",
        "LP" => "Low-pass",
        "HP" => "High-pass",
        "BP" => "Band-pass",
        "NO" => "Notch",
        "AP" => "All-pass",
        t => t,
    }
}
pub fn type_icon(t: &str) -> &'static str {
    match t {
        "PK" => "pk",
        "LSC" => "lsc",
        "HSC" => "hsc",
        _ => "filter",
    }
}
/// A frequency without its unit: `62.5`, `1000`.
pub fn hz_text(f: f64) -> String {
    if f < 100.0 { js::short(f, 1) } else { js::round(f).to_string() }
}
/// A frequency with its unit: `62.5 Hz`, `1.25 kHz`.
pub fn hz_label(f: f64) -> String {
    if f >= 1000.0 { format!("{} kHz", js::short(f / 1000.0, 2)) } else { format!("{} Hz", hz_text(f)) }
}

impl Band {
    pub fn has_gain(&self) -> bool {
        filters::has_gain(&self.t)
    }
    /// The user's name for the band, or a plain description from its frequency and gain.
    pub fn title(&self) -> String {
        if let Some(n) = self.name.as_ref().filter(|n| !n.is_empty()) {
            return n.clone();
        }
        let region = REGIONS.iter().find(|(f, _)| self.f < *f).map_or("Treble", |(_, r)| r);
        if !self.has_gain() {
            return format!("{} · {}", type_name(&self.t), region.to_lowercase());
        }
        match self.g {
            g if g.abs() < 0.05 => format!("{region} (flat)"),
            g if g > 0.0 => format!("{region} lift"),
            _ => format!("{region} cut"),
        }
    }
    /// An empty name brings the automatic one back.
    pub fn rename(&mut self, name: &str) {
        self.name = Some(name.chars().take(40).collect()).filter(|n: &String| !n.is_empty());
    }
}

/// One of a band's three numbers, as the dials, sliders and fields show and set it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Param {
    Freq,
    Gain,
    Width,
}
impl Param {
    pub fn unit(self) -> &'static str {
        match self {
            Param::Freq => "Hz",
            Param::Gain => "dB",
            Param::Width => "Q",
        }
    }
    pub fn applies(self, b: &Band) -> bool {
        self != Param::Gain || b.has_gain()
    }
    pub fn text(self, b: &Band) -> String {
        match self {
            Param::Freq => hz_text(b.f),
            Param::Gain => js::to_fixed(b.g, 1),
            Param::Width => js::to_fixed(b.q, 2),
        }
    }
    /// Where a dial or slider stands, from 0 to 1: 20 Hz–20 kHz and Q 0.1–20 logarithmic, ±20 dB linear.
    pub fn position(self, b: &Band) -> f64 {
        match self {
            Param::Freq => (b.f / 20.0).ln() / 1000f64.ln(),
            Param::Gain => (b.g.clamp(-20.0, 20.0) + 20.0) / 40.0,
            Param::Width => (b.q.clamp(0.1, 20.0) / 0.1).ln() / 200f64.ln(),
        }
    }
    pub fn move_to(self, b: &mut Band, position: f64) {
        let n = position.clamp(0.0, 1.0);
        match self {
            Param::Freq => b.f = 20.0 * 1000f64.powf(n),
            Param::Gain => b.g = js::round((n * 40.0 - 20.0) * 10.0) / 10.0,
            Param::Width => b.q = js::round(0.1 * 200f64.powf(n) * 100.0) / 100.0,
        }
    }
    /// A typed value may go beyond the dial's scale.
    pub fn set(self, b: &mut Band, v: f64) {
        match self {
            Param::Freq => b.f = v.clamp(10.0, 22000.0),
            Param::Gain => b.g = v.clamp(-30.0, 30.0),
            Param::Width => b.q = v.clamp(0.05, 50.0),
        }
    }
    pub fn reset(self, b: &mut Band) {
        self.set(b, match self {
            Param::Freq => 1000.0,
            Param::Gain => 0.0,
            Param::Width => 1.0,
        });
    }
}

/// A change to every selected band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Batch {
    Scale(f64),
    Invert,
    Shift(f64),
    /// Moves the frequency by octaves.
    Move(f64),
    Power,
}

impl State {
    pub fn is_selected(&self, i: usize) -> bool {
        self.live.selected.contains(&i)
    }
    /// The band shown in the editor.
    pub fn current_band(&self) -> Option<&Band> {
        self.bands().get(self.current()?)
    }
    pub fn current_band_mut(&mut self) -> Option<&mut Band> {
        let i = self.current()?;
        self.bands_mut().get_mut(i)
    }
    pub fn toggle_selected(&mut self, i: usize) {
        let before = self.live.selected.len();
        self.live.selected.retain(|&x| x != i);
        if self.live.selected.len() == before {
            self.live.selected.push(i);
        }
    }
    pub fn delete_band(&mut self, i: usize) {
        if i < self.bands().len() {
            self.bands_mut().remove(i);
        }
        self.select(None);
    }
    pub fn sort_bands(&mut self) {
        self.bands_mut().sort_by(|a, b| a.f.total_cmp(&b.f));
        self.select(None);
    }
    pub fn add_band(&mut self, band: Band) {
        self.bands_mut().push(band);
        self.select(Some(self.bands().len() - 1));
    }

    /// The channel being edited and the one its bands can move to.
    pub fn channel_names(&self) -> (&'static str, &'static str) {
        match (self.eq.ms, self.edit) {
            (true, Edit::S) => ("S", "M"),
            (true, _) => ("M", "S"),
            (false, Edit::R) => ("R", "L"),
            (false, _) => ("L", "R"),
        }
    }
    /// Linked mirrors both channels, so there is no other one to move a band to.
    pub fn can_move_bands(&self) -> bool {
        self.eq.ms || self.edit != Edit::Linked
    }
    /// Move the selected bands to the other channel. Returns how many.
    pub fn move_selected(&mut self) -> usize {
        let mut picked = std::mem::take(&mut self.live.selected);
        picked.sort_unstable_by(|a, b| b.cmp(a));
        let from = self.bands_mut();
        let moved: Vec<Band> = picked.into_iter().map(|i| from.remove(i)).collect();
        let n = moved.len();
        match self.channel_names().1 {
            "L" => &mut self.eq.l,
            "R" => &mut self.eq.r,
            "M" => &mut self.eq.m,
            _ => &mut self.eq.s,
        }
        .extend(moved);
        n
    }

    /// Change every selected band that isn't locked.
    pub fn change_selected(&mut self, change: Batch) {
        let picked = self.live.selected.clone();
        let bands = self.bands_mut();
        for i in picked {
            let Some(b) = bands.get_mut(i).filter(|b| !b.lock) else { continue };
            match change {
                Batch::Power => b.on = !b.on,
                Batch::Move(octaves) => {
                    let ratio = octaves.abs().exp2();
                    b.f = if octaves < 0.0 { b.f / ratio } else { b.f * ratio }.clamp(10.0, 22000.0);
                }
                _ if !b.has_gain() => {}
                Batch::Invert => b.g = -b.g,
                Batch::Scale(k) => b.g = js::round_to(b.g * k, 2).clamp(-30.0, 30.0),
                Batch::Shift(db) => b.g = js::round_to(b.g + db, 2).clamp(-30.0, 30.0),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(t: &str, f: f64, g: f64) -> Band {
        Band { t: t.into(), g, ..Band::at(f) }
    }

    #[test]
    fn automatic_names() {
        let title = |t, f, g| band(t, f, g).title();
        assert_eq!([title("PK", 59.9, 2.0), title("LSC", 60.0, -2.0), title("PK", 1000.0, 0.04), title("NO", 9000.0, 0.0)], ["Sub-bass lift", "Bass cut", "Mids (flat)", "Notch · treble"]);
        let mut b = band("PK", 1000.0, 0.0);
        b.rename(&"x".repeat(50));
        assert_eq!(b.title().len(), 40);
        b.rename("");
        assert_eq!((b.name.is_none(), b.title()), (true, "Mids (flat)".into()));
    }

    #[test]
    fn positions_go_there_and_back() {
        for (p, v) in [(Param::Freq, 20.0), (Param::Freq, 20000.0), (Param::Gain, -7.3), (Param::Width, 0.71), (Param::Width, 20.0)] {
            let (mut a, mut b) = (Band::default(), Band::default());
            p.set(&mut a, v);
            p.move_to(&mut b, p.position(&a));
            assert_eq!(p.text(&a), p.text(&b), "{p:?} {v}");
        }
        assert_eq!([62.5, 60.0, 99.96, 1234.5].map(hz_text), ["62.5", "60", "100", "1235"]);
    }

    #[test]
    fn moving_and_batches() {
        let mut s = State::default();
        s.edit = Edit::L;
        s.eq.l = vec![band("PK", 100.0, 1.0), band("LP", 200.0, 1.0), Band { lock: true, ..band("PK", 300.0, 1.0) }];
        s.live.selected = vec![0, 1, 2];
        s.change_selected(Batch::Shift(0.5));
        s.change_selected(Batch::Power);
        assert_eq!(s.eq.l.iter().map(|b| (b.g, b.on)).collect::<Vec<_>>(), [(1.5, false), (1.0, false), (1.0, true)]);
        s.live.selected = vec![0, 2];
        assert_eq!(s.move_selected(), 2);
        assert_eq!((s.eq.l.len(), s.eq.r[0].f, s.eq.r[1].f, s.current()), (1, 300.0, 100.0, None));
        s.eq.l = vec![band("PK", 1.0, 0.0), band("PK", 2.0, 0.0)];
        s.toggle_selected(1);
        s.toggle_selected(0);
        assert_eq!(s.current(), Some(0));
        s.toggle_selected(0);
        assert_eq!(s.current(), Some(1));
    }
}
