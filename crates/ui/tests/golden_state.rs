//! Start-up, saving, undo and presets must leave the same data as the JavaScript interface, which wrote the golden file.

use sculpt_ui::model::history::History;
use sculpt_ui::model::js::same_value;
use sculpt_ui::model::presets::Presets;
use sculpt_ui::model::state::State;
use serde_json::{json, Map, Value};

fn step(s: &mut State, h: &mut History, all: &mut Presets, op: &str, arg: &Value) {
    let name = arg.as_str().unwrap_or_default();
    match op {
        "eq" => {
            h.push(s);
            s.eq.read(arg.as_object().unwrap());
        }
        "vol" => {
            h.push(s);
            s.vol = arg.as_f64().unwrap();
        }
        "trim" => {
            h.push(s);
            s.auto_pre = false;
            s.eq.trim = arg.as_f64().unwrap();
        }
        "select" => s.live.selected = serde_json::from_value(arg.clone()).unwrap(),
        "undo" => drop(h.undo(s)),
        "redo" => drop(h.redo(s)),
        "save" => s.save_preset(all, name),
        "update" => s.save_preset(all, &s.preset.clone()),
        "load" => {
            h.push(s);
            s.load_preset(all, name);
        }
        "none" => {
            h.push(s);
            s.clear_preset();
        }
        _ => panic!("the test doesn't know the step {op}"),
    }
    s.settle();
}

/// Where two values differ, for a readable failure.
fn differences(path: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                differences(&format!("{path}.{k}"), x.get(k).unwrap_or(&json!("(missing)")), y.get(k).unwrap_or(&json!("(missing)")), out);
            }
        }
        _ if same_value(a, b) => {}
        _ => out.push(format!("{path}: {:.300} | {:.300}", a.to_string(), b.to_string())),
    }
}

#[test]
fn sessions_match_the_javascript_interface() {
    let cases: Map<String, Value> = serde_json::from_str(include_str!("golden/state.json")).unwrap();
    assert!(cases.len() >= 33);
    let mut bad = Vec::new();
    for (name, c) in &cases {
        let mut all: Presets = c["store"].get("presets").map(|p| serde_json::from_value(p.clone()).unwrap()).unwrap_or_default();
        let (mut s, mut h) = (State::from_saved(c["store"]["state"].as_object()), History::default());
        for st in c["steps"].as_array().unwrap() {
            step(&mut s, &mut h, &mut all, st[0].as_str().unwrap(), &st[1]);
        }
        let got = json!({
            "state": s.to_saved(), "presets": all, "sel": s.current().map_or(-1, |i| i as i64), "msel": s.live.selected,
            "undo": h.undo_len(), "redo": h.redo_len(), "dirty": s.preset_changed(&all),
        });
        differences(name, &c["expect"], &got, &mut bad);
    }
    assert!(bad.is_empty(), "{} differences (JavaScript | Rust):\n{}", bad.len(), bad.join("\n"));
}
