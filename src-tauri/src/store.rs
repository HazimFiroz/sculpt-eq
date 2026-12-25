//! Settings, presets and the session, kept as plain JSON files in the app's data folder
//! (`%APPDATA%\com.sculpt.eq`). Writes are atomic (temp file + rename); presets also keep a
//! `.bak` of the previous version and one dated copy per day for two weeks.

use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The keys the interface may store. Anything else is refused.
pub const KEYS: [&str; 3] = ["state", "presets", "squig"];
const DAILY_BACKUPS: usize = 14;

pub struct Store {
    dir: PathBuf,
    lock: Mutex<()>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Store { dir, lock: Mutex::new(()) }
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    fn file(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.json"))
    }

    /// Everything stored, as one object (handed to the page before its scripts run).
    pub fn load_all(&self) -> Map<String, Value> {
        let mut m = Map::new();
        for k in KEYS {
            if let Some(v) = read_json(&self.file(k)).or_else(|| read_json(&self.file(k).with_extension("json.bak"))) {
                m.insert(k.into(), v);
            }
        }
        m
    }

    pub fn is_empty(&self) -> bool {
        KEYS.iter().all(|k| !self.file(k).exists())
    }

    pub fn set(&self, key: &str, value: &Value) -> Result<(), String> {
        if !KEYS.contains(&key) {
            return Err(format!("unknown key {key}"));
        }
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let path = self.file(key);
        let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
        if key == "presets" {
            if let Ok(old) = fs::read_to_string(&path) {
                if old == text {
                    return Ok(());
                }
                let _ = fs::write(path.with_extension("json.bak"), &old);
            }
            self.daily_backup(&text);
        }
        write_atomic(&path, text.as_bytes())
    }

    /// Delete the stored data (Settings → Reset). The `.bak` goes too, or `load_all` would bring the old
    /// presets back; the dated copies in `backups/` are kept.
    pub fn clear(&self) -> Result<(), String> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        for k in KEYS {
            let p = self.file(k);
            for p in [p.with_extension("json.bak"), p] {
                if p.exists() {
                    fs::remove_file(&p).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    }

    fn daily_backup(&self, text: &str) {
        let dir = self.dir.join("backups");
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let _ = fs::write(dir.join(format!("presets-{}.json", today())), text);
        let mut old: Vec<PathBuf> = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("presets-")))
            .collect();
        old.sort();
        while old.len() > DAILY_BACKUPS {
            let _ = fs::remove_file(old.remove(0));
        }
    }
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(p).ok()?).ok()
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Today's date as YYYY-MM-DD (UTC), without a date library.
fn today() -> String {
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trip_backup_and_refusal() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path().to_path_buf());
        assert!(s.is_empty());
        s.set("presets", &json!({"A": {"L": []}})).unwrap();
        s.set("presets", &json!({"A": {"L": []}, "B": {"L": []}})).unwrap();
        s.set("state", &json!({"vol": -3})).unwrap();
        assert!(s.set("../evil", &json!(1)).is_err());
        let all = s.load_all();
        assert_eq!(all["presets"].as_object().unwrap().len(), 2);
        assert_eq!(all["state"]["vol"], -3);
        // previous presets kept as .bak, plus today's dated copy
        let bak: Value = serde_json::from_str(&fs::read_to_string(dir.path().join("presets.json.bak")).unwrap()).unwrap();
        assert_eq!(bak.as_object().unwrap().len(), 1);
        assert!(dir.path().join("backups").join(format!("presets-{}.json", today())).exists());
        // a damaged file falls back to its .bak
        fs::write(dir.path().join("presets.json"), "{not json").unwrap();
        assert_eq!(s.load_all()["presets"].as_object().unwrap().len(), 1);
        s.clear().unwrap();
        assert!(s.is_empty());
    }

    #[test]
    fn nothing_is_loaded_after_clear() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path().to_path_buf());
        s.set("presets", &json!({"A": {"L": []}})).unwrap();
        s.set("presets", &json!({"A": {"L": []}, "B": {"L": []}})).unwrap();
        s.set("state", &json!({"vol": -3})).unwrap();
        s.set("squig", &json!("https://example.squig.link/")).unwrap();
        assert!(dir.path().join("presets.json.bak").exists());
        s.clear().unwrap();
        assert!(s.load_all().is_empty());
        // also after a restart
        assert!(Store::new(dir.path().to_path_buf()).load_all().is_empty());
        // the dated copy still has the presets
        let kept = read_json(&dir.path().join("backups").join(format!("presets-{}.json", today()))).unwrap();
        assert_eq!(kept.as_object().unwrap().len(), 2);
    }

    #[test]
    fn date_format() {
        let t = today();
        assert_eq!(t.len(), 10);
        assert!(t.starts_with("20"));
    }
}
