//! One-time import of 0.2.x (Electron) data: presets, the last session and the squig.link address
//! were kept in Chromium's localStorage, a LevelDB database under `%APPDATA%\sculpt-eq`. The Tauri
//! app has a different web origin, so it can't see them; this reads that database directly.
//! It only ever reads: the Electron folder is never written, locked or deleted.

use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// key -> (sequence number, value or None if deleted); the highest sequence wins.
type Records = HashMap<Vec<u8>, (u64, Option<Vec<u8>>)>;

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let (mut r, mut s) = (0u64, 0);
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        r |= u64::from(c & 0x7f) << s;
        if c < 0x80 {
            return Some(r);
        }
        s += 7;
        if s > 63 {
            return None;
        }
    }
}

fn put(recs: &mut Records, key: Vec<u8>, seq: u64, val: Option<Vec<u8>>) {
    match recs.get(&key) {
        Some((s, _)) if *s >= seq => {}
        _ => {
            recs.insert(key, (seq, val));
        }
    }
}

/// A write batch: sequence, count, then (type, key[, value]) records.
fn batch(b: &[u8], recs: &mut Records) -> Option<()> {
    let seq = u64::from_le_bytes(b.get(0..8)?.try_into().ok()?);
    let count = u32::from_le_bytes(b.get(8..12)?.try_into().ok()?);
    let mut i = 12;
    for n in 0..u64::from(count) {
        let t = *b.get(i)?;
        i += 1;
        let kl = varint(b, &mut i)? as usize;
        let key = b.get(i..i + kl)?.to_vec();
        i += kl;
        let val = if t == 1 {
            let vl = varint(b, &mut i)? as usize;
            let v = b.get(i..i + vl)?.to_vec();
            i += vl;
            Some(v)
        } else {
            None
        };
        put(recs, key, seq + n, val);
    }
    Some(())
}

/// A `.log` file: 32 KiB blocks of checksummed records (full, first, middle, last fragments).
fn read_log(d: &[u8], recs: &mut Records) {
    let (mut i, mut buf) = (0usize, Vec::new());
    while i + 7 <= d.len() {
        let left = 32_768 - (i % 32_768);
        if left < 7 {
            i += left;
            continue;
        }
        let len = u16::from_le_bytes([d[i + 4], d[i + 5]]) as usize;
        let ty = d[i + 6];
        i += 7;
        let Some(frag) = d.get(i..i + len) else { break };
        i += len;
        match ty {
            1 => {
                let _ = batch(frag, recs);
            }
            2 => buf = frag.to_vec(),
            3 => buf.extend_from_slice(frag),
            4 => {
                buf.extend_from_slice(frag);
                let _ = batch(&buf, recs);
                buf.clear();
            }
            _ => {}
        }
    }
}

fn block(d: &[u8], off: u64, size: u64) -> Option<Vec<u8>> {
    let (o, s) = (off as usize, size as usize);
    let raw = d.get(o..o + s)?;
    match *d.get(o + s)? {
        0 => Some(raw.to_vec()),
        1 => snap::raw::Decoder::new().decompress_vec(raw).ok(),
        _ => None,
    }
}

/// Entries of a table block: shared-prefix keys plus a restart array at the end.
fn entries(b: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut out = Vec::new();
    if b.len() < 4 {
        return out;
    }
    let nr = u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap()) as usize;
    let end = b.len().saturating_sub(4 + 4 * nr);
    let (mut i, mut last) = (0usize, Vec::new());
    while i < end {
        let (Some(sh), Some(ns), Some(vl)) = (varint(b, &mut i), varint(b, &mut i), varint(b, &mut i)) else { break };
        let (sh, ns, vl) = (sh as usize, ns as usize, vl as usize);
        let (Some(k), Some(v)) = (b.get(i..i + ns), b.get(i + ns..i + ns + vl)) else { break };
        let mut key = last.get(..sh).unwrap_or(&[]).to_vec();
        key.extend_from_slice(k);
        i += ns + vl;
        last = key.clone();
        out.push((key, v.to_vec()));
    }
    out
}

/// An `.ldb` table: footer -> index block -> data blocks of internal keys (user key + 8-byte tag).
fn read_table(d: &[u8], recs: &mut Records) -> Option<()> {
    let footer = d.get(d.len().checked_sub(48)?..)?;
    let mut i = 0;
    varint(footer, &mut i)?;
    varint(footer, &mut i)?;
    let (io, is) = (varint(footer, &mut i)?, varint(footer, &mut i)?);
    for (_, handle) in entries(&block(d, io, is)?) {
        let mut j = 0;
        let (o, s) = (varint(&handle, &mut j)?, varint(&handle, &mut j)?);
        for (ik, v) in entries(&block(d, o, s)?) {
            if ik.len() < 8 {
                continue;
            }
            let tag = u64::from_le_bytes(ik[ik.len() - 8..].try_into().ok()?);
            put(recs, ik[..ik.len() - 8].to_vec(), tag >> 8, (tag & 0xff == 1).then_some(v));
        }
    }
    Some(())
}

/// localStorage values: a 0 byte then UTF-16LE, or a 1 byte then Latin-1.
fn decode(v: &[u8]) -> Option<String> {
    match v.first()? {
        0 => Some(String::from_utf16_lossy(&v[1..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())),
        1 => Some(v[1..].iter().map(|&c| c as char).collect()),
        _ => None,
    }
}

/// Read the `file://` origin's localStorage keys starting with `sculpt.` from a LevelDB folder.
pub fn read_local_storage(dir: &Path) -> HashMap<String, String> {
    let mut recs = Records::new();
    let mut files: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.sort();
    for p in files {
        let Ok(d) = fs::read(&p) else { continue };
        match p.extension().and_then(|e| e.to_str()) {
            Some("log") => read_log(&d, &mut recs),
            Some("ldb") | Some("sst") => {
                let _ = read_table(&d, &mut recs);
            }
            _ => {}
        }
    }
    let prefix = b"_file://\x00\x01";
    recs.into_iter()
        .filter_map(|(k, (_, v))| {
            let name = k.strip_prefix(prefix.as_slice())?;
            let name = std::str::from_utf8(name).ok()?.strip_prefix("sculpt.")?.to_string();
            Some((name, decode(&v?)?))
        })
        .collect()
}

/// What was found for the store: JSON values for `state` and `presets`, the plain string for `squig`.
pub fn from_electron(electron_dir: &Path) -> Vec<(String, Value)> {
    let raw = read_local_storage(&electron_dir.join("Local Storage").join("leveldb"));
    let mut out = Vec::new();
    for (k, v) in raw {
        let val = match k.as_str() {
            "state" | "presets" => match serde_json::from_str::<Value>(&v) {
                Ok(j) => j,
                Err(_) => continue,
            },
            "squig" => Value::String(v),
            _ => continue,
        };
        out.push((k, val));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// 0.2.x kept a custom Equalizer APO folder in `settings.json`.
pub fn electron_config_dir(electron_dir: &Path) -> Option<String> {
    let v: Value = serde_json::from_str(&fs::read_to_string(electron_dir.join("settings.json")).ok()?).ok()?;
    v.get("configDir")?.as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A LevelDB log file holding one write batch, as Chromium writes it.
    fn log_with(entries: &[(&str, Option<&str>)], seq: u64) -> Vec<u8> {
        let mut b = seq.to_le_bytes().to_vec();
        b.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (k, v) in entries {
            let mut key = b"_file://\x00\x01".to_vec();
            key.extend_from_slice(k.as_bytes());
            b.push(u8::from(v.is_some()));
            b.push(key.len() as u8);
            b.extend_from_slice(&key);
            if let Some(v) = v {
                // UTF-16 encoding, like Chromium uses for non-Latin-1 strings
                let mut val = vec![0u8];
                for u in v.encode_utf16() {
                    val.extend_from_slice(&u.to_le_bytes());
                }
                let mut n = val.len();
                while n >= 0x80 {
                    b.push((n as u8) | 0x80);
                    n >>= 7;
                }
                b.push(n as u8);
                b.extend_from_slice(&val);
            }
        }
        let mut rec = vec![0, 0, 0, 0];
        rec.extend_from_slice(&(b.len() as u16).to_le_bytes());
        rec.push(1);
        rec.extend_from_slice(&b);
        rec
    }

    #[test]
    fn reads_latest_values_and_skips_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let ls = dir.path().join("Local Storage").join("leveldb");
        fs::create_dir_all(&ls).unwrap();
        let mut log = log_with(&[("sculpt.presets", Some(r#"{"Old":{}}"#)), ("sculpt.squig", Some("https://x.squig.link/"))], 1);
        log.extend(log_with(&[("sculpt.presets", Some(r#"{"HarmanAuto":{"L":[]},"Δ test":{}}"#)), ("sculpt.state", None)], 5));
        fs::write(ls.join("000003.log"), log).unwrap();
        fs::write(dir.path().join("settings.json"), r#"{"configDir":"D:\\APO\\config"}"#).unwrap();
        let got = from_electron(dir.path());
        let keys: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["presets", "squig"]);
        let presets = got[0].1.as_object().unwrap();
        assert!(presets.contains_key("HarmanAuto") && presets.contains_key("Δ test") && !presets.contains_key("Old"));
        assert_eq!(got[1].1, "https://x.squig.link/");
        assert_eq!(electron_config_dir(dir.path()).as_deref(), Some("D:\\APO\\config"));
    }

    /// Against a real Chromium localStorage folder (with snappy-compressed tables):
    /// `SCULPT_TEST_LEVELDB=<dir> cargo test -p sculpt-eq real_chromium -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_chromium_database() {
        let dir = std::env::var("SCULPT_TEST_LEVELDB").expect("set SCULPT_TEST_LEVELDB");
        let got = read_local_storage(Path::new(&dir));
        for (k, v) in &got {
            println!("{k}: {} chars, JSON: {}", v.len(), serde_json::from_str::<Value>(v).is_ok());
        }
        assert!(got.contains_key("state"));
    }

    #[test]
    fn missing_folder_is_empty() {
        assert!(from_electron(Path::new("Z:\\nowhere")).is_empty());
    }
}
