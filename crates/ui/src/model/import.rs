//! Turning files into measurements, targets and filters.

use super::eq::Band;
use super::js::text_of;
use super::state::{Adjust, Edit, Meas, State, Target};
use sculpt_dsp::{apo, grid};
use serde_json::{json, Value};

/// A text file the user picked or dropped.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct TextFile {
    pub name: String,
    pub text: String,
}
/// Where a measurement was downloaded from, as saved with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origin {
    pub base: String,
    pub name: Option<String>,
    /// `dir`, `sides` and `nSamples` of its database.
    pub site: Value,
    /// `file`, `name`, `title` and `variant` in the phone book.
    pub item: Value,
}

fn strip_end<'a>(s: &'a str, end: &str) -> &'a str {
    match s.len().checked_sub(end.len()).and_then(|at| s.get(at..)) {
        Some(e) if e.eq_ignore_ascii_case(end) => &s[..s.len() - end.len()],
        _ => s,
    }
}
fn stem(file: &str) -> &str {
    strip_end(strip_end(file, ".txt"), ".csv")
}
/// The file's name suggests a target curve.
pub fn looks_like_target(name: &str) -> bool {
    let n = name.to_lowercase();
    let word = |w: &str| n.split(|c: char| !c.is_alphanumeric() && c != '_').any(|x| x == w);
    let after = |a: &str, b: &str| n.match_indices(a).any(|(i, _)| {
        let rest = &n[i + a.len()..];
        rest.starts_with(b) || rest.char_indices().nth(1).is_some_and(|(j, _)| rest[j..].starts_with(b))
    });
    ["target", "harman", "diffuse"].iter().any(|w| n.contains(w)) || word("df") || word("ief") || after("free", "field") || after("iso", "11904")
}
pub fn has_filters(text: &str) -> bool {
    let p = apo::parse_config(text);
    !p.l.is_empty() || !p.r.is_empty()
}
pub fn has_curve(text: &str) -> bool {
    grid::parse_fr(text).len() >= 10
}

impl From<&sculpt_dsp::Band> for Band {
    fn from(b: &sculpt_dsp::Band) -> Self {
        Band { on: b.on, t: b.t.clone(), g: b.g, q: b.q, lock: b.lock, ..Band::at(b.f) }
    }
}

impl State {
    pub fn add_meas(&mut self, name: &str, points: &[(f64, f64)], ch: &str, from: Option<Origin>) {
        let data = grid::grid_from_pts(points);
        let id = 1 + self.meas.iter().filter_map(|m| m.extra.get("id")?.as_u64()).max().unwrap_or(0);
        let mut m = Meas {
            name: name.into(), ch: Some(ch.into()), on: true, res: true, color: self.next_colour().into(),
            ..Meas::default()
        };
        m.extra.insert("id".into(), json!(id));
        // so little detail that the file must have been smoothed already
        m.extra.insert("pre".into(), json!(grid::roughness(&data) < 0.25));
        let from = from.map(|f| (f.base, f.name, f.site, f.item));
        let (base, src_name, site, item) = from.map_or((None, None, Value::Null, Value::Null), |(b, n, s, i)| (Some(b), n, s, i));
        (m.src, m.src_name) = (base, src_name);
        m.extra.insert("site".into(), site);
        m.extra.insert("item".into(), item);
        m.data = data;
        self.meas.push(m);
    }
    pub fn set_target(&mut self, name: &str, points: &[(f64, f64)], adj: Adjust) {
        self.target = Some(Target { off: 0.0, name: name.into(), data: grid::grid_from_pts(points), adj, phone: None });
        self.show_target = true;
    }
    /// Aim for another headphone: the average of its sides. Its own curves are hidden, as Auto-EQ corrects what is shown.
    pub fn aim_for_headphone(&mut self, name: &str, sides: &[&[f64]], from: Value) {
        let site = text_of(&from["site"]["base"]);
        for m in self.meas.iter_mut().filter(|m| m.base_name() == name && m.src.as_deref().unwrap_or("") == site) {
            m.on = false;
        }
        self.target = Some(Target { off: 0.0, name: name.into(), data: grid::amp_avg(sides), adj: Adjust::default(), phone: Some(from) });
        self.show_target = true;
    }

    /// These three return the message to show, or `Err` with the reason it can't be used.
    pub fn import_meas(&mut self, f: &TextFile) -> Result<String, String> {
        let points = grid::parse_fr(&f.text);
        if points.len() < 20 {
            return Err("Could not read frequency response data".into());
        }
        let name = stem(&f.name);
        let ch = match name.to_lowercase() {
            n if n.ends_with(" r") => "R",
            n if n.ends_with(" l") => "L",
            _ => "both",
        };
        self.add_meas(name, &points, ch, None);
        Ok(format!("Loaded {name}. Click its name on the graph to hide it, or its × to remove it."))
    }
    pub fn import_target(&mut self, f: &TextFile) -> Result<String, String> {
        let points = grid::parse_fr(&f.text);
        if points.len() < 10 {
            return Err("Could not read target data".into());
        }
        let name = strip_end(stem(&f.name), "target").trim_end();
        self.set_target(name, &points, Adjust::default());
        Ok(format!("Target loaded: {name}"))
    }
    pub fn import_filters(&mut self, f: &TextFile) -> Result<String, String> {
        let p = apo::parse_config(&f.text);
        let own = |b: &[sculpt_dsp::Band]| b.iter().map(Band::from).collect::<Vec<_>>();
        let (l, r) = match (own(&p.l), own(&p.r)) {
            (l, r) if l.is_empty() && r.is_empty() => return Err("No filters found".into()),
            (l, r) if l.is_empty() => (r.clone(), r), // a file with right-channel filters only
            both => both,
        };
        let differ = p.split && l != r;
        let n = l.len();
        self.eq.ms = false;
        self.eq.r = if differ { l.clone() } else { r };
        self.eq.l = l;
        self.edit = Edit::Linked;
        if let Some(pre) = p.pre.filter(|_| !self.auto_pre) {
            self.eq.trim = pre;
        }
        self.select(None);
        let split = if differ { ". The file had separate left and right EQs, so the left one is used for both (Ctrl+Z undoes it)" } else { "" };
        Ok(format!("Imported {n} filters{split}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, text: &str) -> TextFile {
        TextFile { name: name.into(), text: text.into() }
    }

    #[test]
    fn target_names() {
        for n in ["Harman 2019.txt", "My TARGET.csv", "KEMAR DF.txt", "Free Field.txt", "freefield.txt", "ISO 11904.txt", "IEF neutral.txt"] {
            assert!(looks_like_target(n), "{n}");
        }
        for n in ["HD800 L.txt", "Briefcase.txt", "ADFA.txt", "Zero 2.txt"] {
            assert!(!looks_like_target(n), "{n}");
        }
    }

    #[test]
    fn files_become_curves() {
        let curve: String = (0..40).map(|i| format!("{} {}\n", 20.0 * 1.19f64.powi(i), 60 + i % 3)).collect();
        let mut s = State::default();
        s.import_meas(&file("HD800 l.TXT", &curve)).unwrap();
        s.import_meas(&file("HD800.csv", &curve)).unwrap();
        assert_eq!(s.meas.iter().map(|m| (m.name.as_str(), m.ch.as_deref().unwrap(), m.extra["id"].as_u64())).collect::<Vec<_>>(), [("HD800 l", "L", Some(1)), ("HD800", "both", Some(2))]);
        assert_ne!(s.meas[0].color, s.meas[1].color);
        s.import_target(&file("Harman Target.txt", &curve)).unwrap();
        assert_eq!(s.target.as_ref().unwrap().name, "Harman");
        assert!(s.import_target(&file("x.txt", "1 2")).is_err() && s.import_filters(&file("x.txt", &curve)).is_err());
    }

    #[test]
    fn split_filters_use_the_left() {
        let mut s = State { auto_pre: false, ..State::default() };
        let text = "Preamp: -3 dB\nChannel: L\nFilter: ON PK Fc 100 Hz Gain 2 dB Q 1\nChannel: R\nFilter: ON PK Fc 200 Hz Gain 2 dB Q 1\n";
        assert!(s.import_filters(&file("x.txt", text)).unwrap().contains("the left one is used for both"));
        assert_eq!((s.eq.r[0].f, s.eq.trim), (100.0, -3.0));
    }
}
