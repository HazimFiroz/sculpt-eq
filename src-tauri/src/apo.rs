//! Equalizer APO: Sculpt EQ writes `sculpt-eq.txt` in APO's config folder and adds one
//! `Include:` line to `config.txt` (with a one-off backup), the way Peace does.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const OUR_FILE: &str = "sculpt-eq.txt";
pub fn include_line() -> String {
    format!("Include: {OUR_FILE}")
}

#[derive(Serialize, Clone, Debug)]
pub struct Status {
    pub dir: String,
    pub exists: bool,
    pub writable: bool,
    pub included: bool,
    pub file: String,
}

#[derive(Serialize, Debug)]
pub struct Outcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
impl Outcome {
    fn ok() -> Self {
        Outcome { ok: true, file: None, error: None }
    }
    fn err(e: impl ToString) -> Self {
        Outcome { ok: false, file: None, error: Some(e.to_string()) }
    }
}

pub fn default_dir() -> PathBuf {
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    Path::new(&pf).join("EqualizerAPO").join("config")
}

fn is_include(line: &str) -> bool {
    line.trim().eq_ignore_ascii_case(&include_line())
}

/// Can we create files in `dir`? (Checks for real, since folder ACLs decide it.)
fn writable(dir: &Path) -> bool {
    let probe = dir.join(".sculpt-eq-write-test");
    let ok = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

pub fn status(dir: &Path) -> Status {
    let mut s = Status {
        dir: dir.display().to_string(),
        exists: dir.is_dir(),
        writable: false,
        included: false,
        file: dir.join(OUR_FILE).display().to_string(),
    };
    if !s.exists {
        return s;
    }
    s.writable = writable(dir);
    s.included = fs::read_to_string(dir.join("config.txt")).is_ok_and(|c| c.lines().any(is_include));
    s
}

pub fn write(dir: &Path, text: &str) -> Outcome {
    let path = dir.join(OUR_FILE);
    match fs::write(&path, text) {
        Ok(()) => Outcome { ok: true, file: Some(path.display().to_string()), error: None },
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Outcome::err(format!("No permission to write to {}", dir.display())),
        Err(e) => Outcome::err(e),
    }
}

pub fn connect(dir: &Path) -> Outcome {
    let cfg_path = dir.join("config.txt");
    let cfg = fs::read_to_string(&cfg_path).unwrap_or_default();
    if cfg.lines().any(is_include) {
        return Outcome::ok();
    }
    let bak = cfg_path.with_extension("txt.sculpt-backup");
    if !bak.exists() && !cfg.is_empty() {
        if let Err(e) = fs::write(&bak, &cfg) {
            return Outcome::err(e);
        }
    }
    let trimmed = cfg.trim_end();
    let out = if trimmed.is_empty() { format!("{}\r\n", include_line()) } else { format!("{trimmed}\r\n{}\r\n", include_line()) };
    match fs::write(&cfg_path, out) {
        Ok(()) => Outcome::ok(),
        Err(e) => Outcome::err(e),
    }
}

pub fn disconnect(dir: &Path) -> Outcome {
    let cfg_path = dir.join("config.txt");
    let cfg = match fs::read_to_string(&cfg_path) {
        Ok(c) => c,
        Err(e) => return Outcome::err(e),
    };
    let out: Vec<&str> = cfg.lines().filter(|l| !is_include(l)).collect();
    match fs::write(&cfg_path, out.join("\r\n") + "\r\n") {
        Ok(()) => Outcome::ok(),
        Err(e) => Outcome::err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_is_idempotent_and_disconnect_keeps_other_lines() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        fs::write(dir.join("config.txt"), "Include: peace.txt\r\nPreamp: -3 dB\r\n").unwrap();
        assert!(!status(dir).included);
        assert!(connect(dir).ok && connect(dir).ok);
        let cfg = fs::read_to_string(dir.join("config.txt")).unwrap();
        assert_eq!(cfg.matches("sculpt-eq.txt").count(), 1);
        assert!(fs::read_to_string(dir.join("config.txt.sculpt-backup")).unwrap().contains("peace"));
        let st = status(dir);
        assert!(st.exists && st.writable && st.included);
        assert!(write(dir, "# Sculpt EQ\nPreamp: 0 dB\n").ok);
        assert!(disconnect(dir).ok);
        let cfg = fs::read_to_string(dir.join("config.txt")).unwrap();
        assert!(!cfg.contains("sculpt-eq") && cfg.contains("Include: peace.txt") && cfg.contains("Preamp: -3 dB"));
    }

    #[test]
    fn connect_creates_a_missing_config() {
        let d = tempfile::tempdir().unwrap();
        assert!(connect(d.path()).ok);
        assert_eq!(fs::read_to_string(d.path().join("config.txt")).unwrap(), "Include: sculpt-eq.txt\r\n");
        assert!(!d.path().join("config.txt.sculpt-backup").exists());
    }

    #[test]
    fn missing_folder() {
        let s = status(Path::new("Z:\\no\\such\\folder"));
        assert!(!s.exists && !s.writable);
    }
}
