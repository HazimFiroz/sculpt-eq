//! The squig.link database in use, as saved in `State::site`, and the list of all sites.

use super::js::text_of;
use super::state::{Adjust, State};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// A target the site offers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteTarget {
    pub name: String,
    /// The group it is listed in.
    #[serde(rename = "type")]
    pub group: String,
}
/// Where the site's preference bounds are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoundsFiles {
    pub name: String,
    pub dir: String,
    /// The diffuse-field curve they belong around.
    pub df: String,
}
/// The target adjustments a site offers. A setting is `{ v, hz }`, as in `Adjust`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteAdjust {
    /// The targets they are for.
    pub targets: Vec<String>,
    pub f: Vec<Value>,
    /// Targets with a setting of their own to start from.
    pub init: Vec<Value>,
    pub def: Value,
    pub presets: Vec<Value>,
}

impl State {
    pub fn site_targets(&self) -> Vec<SiteTarget> {
        serde_json::from_value(self.site["targets"].clone()).unwrap_or_default()
    }
    pub fn site_adjust(&self) -> Option<SiteAdjust> {
        serde_json::from_value(self.site["adjust"].clone()).ok()
    }
}

/// Sites mix the two delta characters, and only some targets end in "Target".
fn target_key(name: &str) -> String {
    let n = name.replace('\u{2206}', "\u{394}");
    let n = n.trim_end();
    let cut = n.len().checked_sub(6).filter(|&at| n.get(at..).is_some_and(|e| e.eq_ignore_ascii_case("target"))).unwrap_or(n.len());
    n[..cut].trim().to_string()
}
impl Adjust {
    /// A target's own adjustments, starting at the site's defaults.
    pub fn for_target(site: Option<&SiteAdjust>, name: &str) -> Self {
        let key = target_key(name);
        let Some(s) = site.filter(|s| s.targets.iter().any(|t| target_key(t) == key)) else { return Adjust::default() };
        let own = s.init.iter().find(|i| target_key(&text_of(&i["name"])) == key);
        let def = own.map_or(s.def.clone(), |o| json!({ "v": o["v"] }));
        let mut a = Adjust { f: s.f.clone(), v: Map::new(), hz: None, site: Map::new() };
        a.set(&def);
        a.site.insert("def".into(), def);
        a.site.insert("presets".into(), json!(s.presets));
        a
    }
}

// ---------------- the list of all sites ----------------

/// A database of a site in `squigsites.json`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Database {
    #[serde(rename = "type")]
    kind: String,
    folder: String,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KnownSite {
    username: String,
    name: Option<String>,
    url_type: String,
    alt_domain: Option<String>,
    dbs: Vec<Database>,
}
/// Entries that can't be read are left out.
pub fn known_sites(text: &str) -> Vec<KnownSite> {
    let list: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
    list.into_iter().filter_map(|s| serde_json::from_value::<KnownSite>(s).ok()).filter(|s| !s.username.is_empty()).collect()
}
fn simple(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || "_-".contains(*c)).collect()
}
impl KnownSite {
    fn address(&self) -> String {
        let a = match (self.url_type.as_str(), self.alt_domain.as_deref().filter(|d| !d.is_empty())) {
            ("root", _) => "https://squig.link".to_string(),
            ("altDomain", Some(d)) => d.into(),
            ("subdomain", _) => format!("https://{}.squig.link", self.username),
            _ => format!("https://squig.link/lab/{}", self.username),
        };
        a.strip_suffix('/').unwrap_or(&a).to_string()
    }
    /// What to type for it, with its full name: the site itself, then its other databases.
    pub fn suggestions(&self) -> Vec<(String, Option<String>)> {
        let others = self.dbs.iter().skip(1).map(|d| (format!("{} {}", self.username, d.kind.to_lowercase()), None));
        [(self.username.clone(), Some(self.name.clone().unwrap_or_default()))].into_iter().chain(others).collect()
    }
}
/// The address meant by "kr0mka" or "aden headphones". `None` when nothing usable was typed.
pub fn find_site(typed: &str, sites: &[KnownSite]) -> Option<String> {
    let find = |k: &str| {
        let by_user = sites.iter().find(|s| s.username.to_lowercase() == k);
        by_user.or_else(|| sites.iter().find(|s| !k.is_empty() && simple(s.name.as_deref().unwrap_or("")) == k))
    };
    let (site, wanted) = match find(&simple(typed)) {
        Some(s) => (s, String::new()),
        None => {
            let mut words = typed.split_whitespace();
            let first = simple(words.next().unwrap_or(""));
            match find(&first) {
                Some(s) => (s, words.collect::<Vec<_>>().join(" ").to_lowercase()),
                None if first.is_empty() => return None,
                None => return Some(format!("https://{first}.squig.link/")), // most of them are there
            }
        }
    };
    let named = |d: &&Database| d.kind.to_lowercase() == wanted || d.folder.replace('/', "").to_lowercase() == wanted.replace(' ', "");
    let db = site.dbs.iter().find(|d| !wanted.is_empty() && named(d));
    // without a database, IEMs are what most people want
    let db = db.or_else(|| site.dbs.iter().find(|d| d.kind == "IEMs")).or(site.dbs.first());
    Some(site.address() + db.map_or("/", |d| &d.folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_by_name() {
        let sites = known_sites(r#"[
            { "username": "Kr0mka", "name": "kr0mka", "urlType": "subdomain", "dbs": [{ "type": "IEMs", "folder": "/" }] },
            { "username": "aden", "name": "Aden's Lab", "urlType": "subdomain", "dbs": [{ "type": "Headphones", "folder": "/headphones/" }, { "type": "IEMs", "folder": "/iem/5128/" }] },
            { "username": "own", "urlType": "altDomain", "altDomain": "https://own.example/", "dbs": [] },
            { "username": "lab", "urlType": "lab", "dbs": [{ "type": "IEMs", "folder": "/" }] },
            { "username": 5 }, "x"
        ]"#);
        assert_eq!(sites.len(), 4);
        for (typed, want) in [
            ("KR0MKA", "https://Kr0mka.squig.link/"), ("aden", "https://aden.squig.link/iem/5128/"), ("aden headphones", "https://aden.squig.link/headphones/"),
            ("aden iem 5128", "https://aden.squig.link/iem/5128/"), ("aden's lab", "https://aden.squig.link/iem/5128/"), ("own", "https://own.example/"),
            ("lab", "https://squig.link/lab/lab/"), ("some one", "https://some.squig.link/"),
        ] {
            assert_eq!(find_site(typed, &sites).as_deref(), Some(want), "{typed}");
        }
        assert_eq!(find_site("?!", &sites), None);
        assert_eq!(sites[1].suggestions(), [("aden".into(), Some("Aden's Lab".into())), ("aden iems".into(), None)]);
    }
}
