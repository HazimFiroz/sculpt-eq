//! Reading a squig.link site's `config.js`. It is JavaScript, but it is only ever read, never run.

use super::js::text_of;
use super::site::{BoundsFiles, SiteAdjust, SiteTarget};
use super::state::Adjust;
use regex_lite::{Captures, Regex};
use serde_json::{json, Map, Value};

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is valid")
}
/// The first group of the first match.
fn first(pattern: &str, text: &str) -> Option<String> {
    Some(re(pattern).captures(text)?.get(1)?.as_str().into())
}
fn quoted(text: &str) -> Vec<String> {
    re(r#"["']([^"']+)["']"#).captures_iter(text).map(|c| c[1].into()).collect()
}
fn slashed(dir: String) -> String {
    if dir.ends_with('/') { dir } else { dir + "/" }
}
/// Names in a configuration may be escaped, such as `\u2206 5128 DF`.
fn unescape(s: &str) -> String {
    let s = re(r"\\u([0-9a-fA-F]{4})").replace_all(s, |c: &Captures| u32::from_str_radix(&c[1], 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}').to_string());
    re(r#"\\(["'\\/])"#).replace_all(&s, "$1").into_owned()
}

/// Whether a file looks like the configuration of either graph tool.
pub fn is_config(text: &str) -> bool {
    re(r"\bDIR\b|PHONE_BOOK|init_phones|PHONE_MEASUREMENT|\bconst\s+CONFIG\s*=").is_match(text)
}

// ---------------- plain values ----------------

fn without_comments(s: &str) -> String {
    re(r#"("(?:\\[\s\S]|[^"\\\n])*"|'(?:\\[\s\S]|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`)|/\*[\s\S]*?\*/|//[^\n]*"#)
        .replace_all(s, |c: &Captures| c.get(1).map_or(" ", |m| m.as_str()).to_string())
        .into_owned()
}

/// Reads numbers, texts, `true`, `false`, `null`, and lists and objects of them. Anything else, such as a call, fails.
struct Reader<'a> {
    rest: &'a str,
}
impl Reader<'_> {
    fn space(&mut self) {
        self.rest = self.rest.trim_start();
    }
    fn take(&mut self, c: char) -> bool {
        self.space();
        let found = self.rest.strip_prefix(c);
        self.rest = found.unwrap_or(self.rest);
        found.is_some()
    }
    fn matching(&mut self, pattern: &str) -> Option<String> {
        let m = re(pattern).find(self.rest)?.as_str();
        self.rest = &self.rest[m.len()..];
        Some(m.into())
    }
    /// The text up to the closing quote, with its escapes.
    fn text(&mut self) -> Option<String> {
        let quote = self.rest.chars().next().filter(|c| "\"'`".contains(*c))?;
        let mut escaped = false;
        let end = self.rest[1..].char_indices().find(|&(_, c)| {
            let ends = c == quote && !escaped;
            escaped = c == '\\' && !escaped;
            ends
        });
        let end = end?.0 + 1;
        let text = unescape(&self.rest[1..end]);
        self.rest = &self.rest[end + 1..];
        Some(text)
    }
    fn value(&mut self, depth: usize) -> Option<Value> {
        self.space();
        if depth > 12 {
            return None;
        }
        if self.rest.starts_with(['"', '\'', '`']) {
            return self.text().map(Value::from);
        }
        if let Some(n) = self.matching(r"^[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?") {
            return n.parse::<f64>().ok().map(Value::from);
        }
        if let Some(w) = self.matching(r"^(?:true|false|null|undefined)\b") {
            return Some(match w.as_str() {
                "true" => true.into(),
                "false" => false.into(),
                _ => Value::Null,
            });
        }
        if self.take('[') {
            let mut list = Vec::new();
            while !self.take(']') {
                list.push(self.value(depth + 1)?);
                if !self.take(',') {
                    return self.take(']').then_some(list.into());
                }
            }
            return Some(list.into());
        }
        if self.take('{') {
            let mut object = Map::new();
            while !self.take('}') {
                let key = self.text().or_else(|| self.matching(r"^[\w$]+"))?;
                if !self.take(':') {
                    return None;
                }
                object.insert(key, self.value(depth + 1)?);
                if !self.take(',') {
                    return self.take('}').then_some(object.into());
                }
            }
            return Some(object.into());
        }
        None
    }
}
/// The plain value given to `key`, if it is one. `cfg` has no comments.
fn value_of(cfg: &str, key: &str) -> Option<Value> {
    let start = re(&format!(r#"(?:^|[^\w$.])["']?{key}["']?\s*[=:]\s*"#)).find(cfg)?.end();
    Reader { rest: &cfg[start..] }.value(0)
}

// ---------------- where the files are ----------------

#[derive(Clone, Debug, PartialEq)]
pub struct Paths {
    /// modernGraphTool rather than the usual one.
    modern: bool,
    pub dir: String,
    /// Where to look for targets, in this order.
    pub target_dirs: Vec<String>,
    pub phone_book: String,
}
pub fn paths(cfg: &str) -> Paths {
    let named = |key: &str, sign: &str| first(&format!(r#"\b{key}\s*{sign}\s*["']([^"']+)["']"#), cfg);
    if re(r"\bconst\s+CONFIG\s*=").is_match(cfg) {
        let dir = slashed(named("PHONE_MEASUREMENT", ":").unwrap_or("./data/phones".into()));
        let targets = slashed(named("TARGET_MEASUREMENT", ":").unwrap_or("./data/targets".into()));
        let phone_book = named("PHONE_BOOK", ":").unwrap_or("./data/phone_book.json".into());
        return Paths { modern: true, target_dirs: vec![targets, dir.clone()], dir, phone_book };
    }
    let dir = slashed(named("DIR", "=").unwrap_or("data/".into()));
    let phone_book = named("PHONE_BOOK", "=").unwrap_or_else(|| format!("{dir}phone_book.json"));
    Paths { modern: false, target_dirs: vec![format!("{dir}targets/"), dir.clone()], dir, phone_book }
}
pub fn title(cfg: &str) -> Option<String> {
    first(r#"page_title\s*=\s*["']([^"']+)["']"#, cfg)
}
/// The channels every headphone is measured on: usually left and right.
pub fn channels(cfg: &str) -> Vec<String> {
    let own = first(r"\bdefault_channels\s*=\s*\[([^\]]*)\]", cfg).map(|l| quoted(&l)).unwrap_or_default();
    if own.is_empty() { vec!["L".into(), "R".into()] } else { own }
}
/// Measurements per channel, numbered from 1. 0: a single one without a number.
pub fn samples(cfg: &str) -> u32 {
    first(r"\bnum_samples\s*=\s*(\d+)", cfg).and_then(|n| n.parse().ok()).unwrap_or(0)
}
/// Scripts a page loads that may be its configuration.
pub fn scripts(html: &str) -> Vec<String> {
    let scripts = re(r#"(?i)<script[^>]+src=["']([^"']*config[^"']*)["']"#);
    scripts.captures_iter(html).map(|c| c[1].to_string()).filter(|s| !s.to_lowercase().contains("squigsites")).collect()
}
/// Every link of a page, without its `?` and `#` parts.
pub fn hrefs(html: &str) -> Vec<String> {
    re(r#"(?i)href\s*=\s*["']([^"'#?]+)["']"#).captures_iter(html).map(|c| c[1].into()).collect()
}
/// The path ends in an extension, so it isn't a folder.
pub fn is_file(path: &str) -> bool {
    re(r"(?i)\.[a-z0-9]{2,5}$").is_match(path)
}
/// Relative links to other pages of the site.
pub fn links(cfg: &str) -> Vec<String> {
    re(r#"url\s*:\s*["'](\.{1,2}/[^"']*)["']"#).captures_iter(cfg).map(|c| c[1].into()).collect()
}
pub fn bounds(cfg: &str) -> Option<BoundsFiles> {
    let named = |key: &str| first(&format!(r#"\b{key}\s*=\s*["']([^"']+)["']"#), cfg);
    Some(BoundsFiles {
        name: unescape(&named("preference_bounds_name")?),
        dir: slashed(named("preference_bounds_dir")?),
        df: unescape(&named("default_DF_name")?),
    })
}
pub fn targets(cfg: &str) -> Vec<SiteTarget> {
    let modern = paths(cfg).modern;
    let list: String = if modern {
        cfg[cfg.find("TARGET_MANIFEST").unwrap_or(0)..].chars().take(4000).collect()
    } else {
        first(r"const\s+targets\s*=\s*\[([\s\S]*?)\]\s*;", cfg).unwrap_or_default()
    };
    let groups = re(r#"type\s*:\s*["']([^"']*)["']\s*,\s*files\s*:\s*\[([^\]]*)\]"#);
    let grouped: Vec<SiteTarget> = groups
        .captures_iter(&list)
        .flat_map(|c| quoted(&c[2]).into_iter().map(move |n| SiteTarget { group: unescape(&c[1]), name: unescape(&n) }).collect::<Vec<_>>())
        .collect();
    if !grouped.is_empty() || modern {
        return grouped;
    }
    // a plain list of names
    quoted(&list).iter().filter(|n| *n != "type" && *n != "files").map(|n| SiteTarget { group: String::new(), name: unescape(n) }).collect()
}

// ---------------- phone books ----------------

/// One headphone, or one variant of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phone {
    pub file: String,
    pub name: String,
    pub title: String,
    pub variant: String,
    /// What a search looks in.
    pub search: String,
}
impl Phone {
    /// With the variant, as its curves are named.
    pub fn full_title(&self) -> String {
        let variant = self.variant.strip_prefix('(').and_then(|v| v.strip_suffix(')')).unwrap_or(&self.variant);
        if variant.is_empty() { self.title.clone() } else { format!("{} ({variant})", self.title) }
    }
}
/// The entries of a phone book, each file once.
pub fn phones(book: &Value) -> Vec<Phone> {
    let mut all: Vec<Phone> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |brand: &str, p: &Value| {
        let list = |v: &Value| match v {
            Value::Array(l) => l.iter().map(text_of).collect(),
            v => vec![text_of(v)],
        };
        let either = |a: &'static str, b: &'static str| if text_of(&p[a]).is_empty() && !p[a].is_array() { &p[b] } else { &p[a] };
        let name = match &p["name"] {
            Value::Array(words) => words.iter().map(text_of).collect::<Vec<_>>().join(" "),
            _ => list(either("name", "file")).swap_remove(0),
        };
        let name = name.trim().to_string();
        let files: Vec<String> = list(either("file", "name")).into_iter().filter(|f| !f.is_empty()).collect();
        let suffixes = list(&p["suffix"]);
        let title = format!("{brand} {name}").trim().to_string();
        for (i, file) in files.iter().enumerate() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let mut variant = suffixes.get(i).cloned().unwrap_or_default();
            if variant.is_empty() && files.len() > 1 {
                variant = without_start(without_start(file, &title), &name).to_string();
                if variant.is_empty() {
                    variant = file.clone();
                }
            }
            let search = format!("{title} {variant} {file}").to_lowercase();
            all.push(Phone { file: file.clone(), name: name.clone(), title: title.clone(), variant, search });
        }
    };
    for entry in book.as_array().into_iter().flatten() {
        if let Some(phones) = entry["phones"].as_array() {
            phones.iter().for_each(|p| add(&text_of(&entry["name"]), p));
        } else if !text_of(&entry["file"]).is_empty() || !text_of(&entry["name"]).is_empty() || entry["file"].is_array() {
            add("", entry);
        }
    }
    all
}
/// `s` without `start` and the spaces after it, whatever its case.
fn without_start<'a>(s: &'a str, start: &str) -> &'a str {
    let mut rest = s.chars();
    let same = start.chars().all(|c| rest.next().is_some_and(|r| r.to_lowercase().eq(c.to_lowercase())));
    if same { rest.as_str().trim_start() } else { s }
}

// ---------------- target adjustments ----------------

/// Gains by filter id, without the zeros.
fn gains(filters: &[Value], from: &Value) -> Map<String, Value> {
    let gain = |f: &Value| Some((f["id"].as_str()?.to_string(), from[f["id"].as_str()?].as_f64().filter(|v| v.is_finite() && *v != 0.0)?));
    filters.iter().filter_map(gain).map(|(id, v)| (id, json!(v.clamp(-40.0, 40.0)))).collect()
}
fn names(v: Option<Value>) -> Vec<String> {
    v.as_ref().and_then(Value::as_array).into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect()
}
fn list(v: Option<&Value>) -> impl Iterator<Item = &Value> {
    v.and_then(Value::as_array).into_iter().flatten()
}

/// The adjustments a site offers for its targets: which targets, which filters, the defaults and the named presets.
pub fn adjustments(cfg: &str) -> Option<SiteAdjust> {
    let cfg = without_comments(cfg);
    match value_of(&cfg, "TARGET_CUSTOMIZER") {
        Some(t) if t.is_object() || t.is_array() => modern_adjustments(&t),
        _ => usual_adjustments(&cfg),
    }
}
/// modernGraphTool's `TARGET_CUSTOMIZER`.
fn modern_adjustments(t: &Value) -> Option<SiteAdjust> {
    let filter = |x: &Value| {
        let id = x["id"].as_str()?;
        let kind = match x["type"].as_str()? {
            "TILT" => "TILT",
            "LSQ" => "LSC",
            "HSQ" => "HSC",
            "PK" => "PK",
            _ => return None,
        };
        let name = Some(text_of(&x["name"])).filter(|n| !n.is_empty()).unwrap_or(id.into());
        if kind == "TILT" {
            return Some(json!({ "id": id, "name": name, "t": kind }));
        }
        let (f, q) = (x["freq"].as_f64().filter(|v| *v > 0.0)?, x["q"].as_f64().filter(|v| *v > 0.0)?);
        Some(json!({ "id": id, "name": name, "t": kind, "f": f.clamp(10.0, 22000.0), "q": q.clamp(0.05, 50.0) }))
    };
    let own: Vec<Value> = list(t.get("FILTERS")).filter_map(filter).collect();
    let f = if own.is_empty() { Adjust::default().f } else { own };
    let settings = |key: &str| -> Vec<Value> {
        list(t.get(key)).filter_map(|x| Some(json!({ "name": x["name"].as_str()?, "v": gains(&f, &x["filter"]) }))).collect()
    };
    let init = settings("INITIAL_TARGET_FILTERS");
    let mut targets = names(t.get("CUSTOMIZABLE_TARGETS").cloned());
    for name in init.iter().filter_map(|i| i["name"].as_str()) {
        if !targets.iter().any(|t| t == name) {
            targets.push(name.into());
        }
    }
    let presets = settings("FILTER_PRESET");
    (!targets.is_empty()).then(|| SiteAdjust { targets, f, init, def: json!({ "v": {} }), presets })
}
/// The usual graph tool's `tiltableTargets`, `default_*` and `harmanFilters`.
fn usual_adjustments(cfg: &str) -> Option<SiteAdjust> {
    let mut targets = names(value_of(cfg, "tiltableTargets"));
    if targets.is_empty() {
        return None;
    }
    // some sites show targets under other names and list them here by those, but the app knows them by their files
    if let Some(Value::Object(shown)) = value_of(cfg, "customTargetDispNames") {
        let files: Vec<String> = shown.iter().filter(|(_, name)| name.as_str().is_some_and(|n| targets.iter().any(|t| t == n))).map(|(file, _)| file.clone()).collect();
        targets.extend(files);
    }
    let default = |k: &str| value_of(cfg, &format!("default_{k}"));
    let mut f = Adjust::default().f;
    for x in &mut f {
        let hz = default(&format!("{}_freq", x["id"].as_str().unwrap_or_default())).and_then(|v| v.as_f64()).filter(|v| *v > 0.0);
        if let Some(hz) = hz {
            x["f"] = json!(hz.clamp(10.0, 22000.0));
        }
    }
    let bass = f.iter().find(|x| x["id"] == "bass").and_then(|x| x["f"].as_f64()).unwrap_or(105.0);
    if default("halftilt").is_some() {
        f.push(json!({ "id": "halftilt", "name": "Half-tilt", "t": "HSC", "f": 633.0, "q": 0.4 }));
    }
    if default("air").is_some() {
        f.push(json!({ "id": "air", "name": "Air", "t": "HSC", "f": 10000.0, "q": 0.707 }));
    }
    let setting = |o: &Value, hz: f64| {
        let mut o = o.clone();
        o["bass"] = o["bass_shelf"].take();
        let mut s = json!({ "v": gains(&f, &o) });
        if hz != bass {
            s["hz"] = json!({ "bass": hz });
        }
        s
    };
    let own: Map<String, Value> = ["tilt", "bass_shelf", "ear", "treble", "halftilt", "air"].iter().filter_map(|k| Some((k.to_string(), default(k)?))).collect();
    let def = setting(&own.into(), bass);
    // the site's presets use a 105 Hz bass shelf unless they name another
    let preset = |x: &Value| {
        let name = x["name"].as_str()?;
        let mut s = setting(x, x["bass_freq"].as_f64().filter(|v| *v > 0.0).map_or(105.0, |v| v.clamp(10.0, 22000.0)));
        s["name"] = name.into();
        Some(s)
    };
    let presets = list(value_of(cfg, "harmanFilters").as_ref()).filter_map(preset).collect();
    Some(SiteAdjust { targets, f, init: Vec::new(), def, presets })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = r#"const DIR = "data/", page = 'https://example.org/'; /* default_tilt = 9, */
// tiltableTargets = ["Old"],
const targets = [{ type:"Δ", files:["\u2206 One DF"] }],
  default_bass_shelf = 5,   // a comment, with a comma
  default_tilt = -.8, default_ear = -1, default_treble = 2, default_halftilt = 1.5, default_air = -2,
  default_bass_freq = 80, default_ear_freq = 3000, default_treble_freq = 3500,
  tiltableTargets = ["\u2206 One DF", 'Two "quoted"',], dfBaseline = true;
const harmanFilters = [
  { name: "A", tilt: 0, bass_shelf: 4.8, ear: 0, treble: -4.4 }, // no bass_freq: the tool uses 105 Hz
  { name: "B", tilt: -0.9, bass_shelf: .5, halftilt: 1, ear: 0, treble: 0, air: 3, bass_freq: 80 },
]"#;

    fn target(cfg: &str, name: &str) -> Adjust {
        Adjust::for_target(adjustments(cfg).as_ref(), name)
    }
    fn v(a: &Adjust) -> Value {
        json!(a.v)
    }

    #[test]
    fn targets_shown_under_other_names() {
        let cfg = r#"const customTargetDispNames = {
            "AB-1": "Average (AB-1)", // shown name
            "Average Two": "Average (Two)",
            "Other": "Other one",
        }
        const default_bass_shelf = 8, default_tilt = -0.4, default_ear = 0, tiltableTargets = ["Average (AB-1)", "Average (Two)", "Plain"];"#;
        let want = json!({ "tilt": -0.4, "bass": 8.0 });
        for name in ["AB-1", "AB-1 Target", "Average Two", "Average (AB-1)", "Plain"] {
            assert_eq!(v(&target(cfg, name)), want, "{name}");
        }
        assert_eq!(target(cfg, "Other"), Adjust::default());
    }

    #[test]
    fn the_usual_graph_tool() {
        let a = target(FULL, "Δ One DF Target");
        let all = json!({ "tilt": -0.8, "bass": 5.0, "treble": 2.0, "ear": -1.0, "halftilt": 1.5, "air": -2.0 });
        assert_eq!(v(&a), all);
        assert_eq!(a.hz, None);
        assert_eq!(a.f.iter().map(|f| f["f"].as_f64()).collect::<Vec<_>>(), [None, Some(80.0), Some(3500.0), Some(3000.0), Some(633.0), Some(10000.0)]);
        assert_eq!(a.site["presets"], json!([
            { "name": "A", "v": { "bass": 4.8, "treble": -4.4 }, "hz": { "bass": 105.0 } },
            { "name": "B", "v": { "tilt": -0.9, "bass": 0.5, "halftilt": 1.0, "air": 3.0 } },
        ]));
        assert_eq!(v(&target(FULL, "Two \"quoted\"")), all);
        assert_eq!(target(FULL, "Harman IE 2019"), Adjust::default());
        let plain = target("const default_tilt = -1, default_bass_shelf = 6, default_ear = -1.0, default_treble = 0.5, tiltableTargets = [\"DF\"];", "DF");
        assert_eq!(plain.f, Adjust::default().f);
        assert_eq!(v(&plain), json!({ "tilt": -1.0, "bass": 6.0, "ear": -1.0, "treble": 0.5 }));
    }

    #[test]
    fn the_modern_graph_tool() {
        let cfg = r#"const CONFIG = { TARGET_CUSTOMIZER: { CUSTOMIZABLE_TARGETS: ["One", "Two"], FILTERS: [
    { id: "tilt", name: "Tilt", type: "TILT", freq: 0, q: 0 }, { id: "bass", name: "Bass", type: "LSQ", freq: 105, q: 0.707 }, { id: 'wide', name: 'Wide', type: 'HSQ', freq: 500, q: 0.4 }, { id: "x", type: "NEW", freq: 1, q: 1 } ],
    FILTER_PRESET: [{ name: "P", filter: { wide: 3 } }], INITIAL_TARGET_FILTERS: [{ name: "One Target", filter: { tilt: -0.8, bass: 6 } }] } };"#;
        let one = target(cfg, "One");
        assert_eq!(v(&one), json!({ "tilt": -0.8, "bass": 6.0 }));
        assert_eq!(one.f.iter().map(|f| f["id"].as_str().unwrap()).collect::<Vec<_>>(), ["tilt", "bass", "wide"]);
        assert_eq!(one.site["presets"][0]["v"], json!({ "wide": 3.0 }));
        let two = target(cfg, "Two");
        assert_eq!((v(&two), &two.site["def"]["v"]), (json!({}), &json!({})));
    }

    #[test]
    fn settings_that_are_not_plain_values() {
        for cfg in ["", "const DIR = \"data/\";", "const tiltableTargets = [], default_tilt = -1;", "const tiltableTargets = getThem(), default_tilt = -1;", "const CONFIG = { TARGET_CUSTOMIZER: make() };", "const tiltableTargets = [\"DF\""] {
            assert_eq!(target(cfg, "DF"), Adjust::default(), "{cfg}");
        }
        assert_eq!(v(&target("tiltableTargets = [\"DF\"], default_tilt = pick(), default_bass_shelf = 1e99;", "DF")), json!({ "bass": 40.0 }));
        let deep = format!("tiltableTargets = {}{}", "[".repeat(5000), "]".repeat(5000));
        assert_eq!(target(&deep, "DF"), Adjust::default());
    }

    #[test]
    fn where_the_files_are() {
        let usual = paths("const DIR = \"iems\", x = 1;");
        assert_eq!((usual.dir.as_str(), usual.phone_book.as_str(), usual.target_dirs.len()), ("iems/", "iems/phone_book.json", 2));
        let modern = paths("const CONFIG = { PATH: { PHONE_MEASUREMENT: './m', PHONE_BOOK: './book.json' } };");
        assert_eq!((modern.dir.as_str(), modern.phone_book.as_str(), modern.target_dirs), ("./m/", "./book.json", vec!["./data/targets/".to_string(), "./m/".into()]));
        assert_eq!(channels("default_channels = [\"L\"]"), ["L"]);
        assert_eq!((channels(""), samples("num_samples = 5;")), (vec!["L".to_string(), "R".into()], 5));
        assert_eq!(targets(r#"const targets = [{ type:"Δ", files:["\u2206 One DF"] } ];"#), [SiteTarget { group: "Δ".into(), name: "∆ One DF".into() }]);
        assert_eq!(targets("const targets = [\"A\", 'B' ];").len(), 2);
    }

    #[test]
    fn phone_books() {
        let book = json!([
            { "name": "Brand", "phones": [{ "name": "One", "file": ["Brand One", "brand one (foam)", "One Pro"], "suffix": ["", "", "Pro"] }, { "name": ["Two", "b"], "file": "Two" }, { "file": "Brand One" }] },
            { "name": "Loose", "file": "Loose file" }, { "x": 1 },
        ]);
        let got: Vec<_> = phones(&book).into_iter().map(|p| (p.file, p.title, p.variant)).collect();
        let want = [("Brand One", "Brand One", "Brand One"), ("brand one (foam)", "Brand One", "(foam)"), ("One Pro", "Brand One", "Pro"), ("Two", "Brand Two b", ""), ("Loose file", "Loose", "")];
        assert_eq!(got, want.map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())));
    }
}
