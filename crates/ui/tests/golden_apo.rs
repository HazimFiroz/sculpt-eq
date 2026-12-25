//! The Equalizer APO text must be byte-identical to the JavaScript interface's, which wrote the golden file.

use sculpt_ui::model::eq::Eq;
use sculpt_ui::model::output::{BlindTest, Heard};
use sculpt_ui::model::state::{Slot, State};
use serde_json::{Map, Value};

/// The parts of a case that aren't saved, such as the A/B slots or a running blind test.
fn put_live(s: &mut State, session: &Map<String, Value>) {
    for (k, v) in session {
        let live = &mut s.live;
        match k.as_str() {
            "slot" => live.slot = if v == "B" { Slot::B } else { Slot::A },
            "slots" => {
                live.slots = ["A", "B"].map(|k| {
                    v[k].as_object().map(|o| {
                        let mut eq = Eq::default();
                        eq.read(o);
                        eq
                    })
                })
            }
            "inspect" => live.inspect = v.as_u64().map(|i| i as usize),
            "test" => live.connection_test = v == true,
            "earTest" => live.eq_by_ear = v == true,
            "abx" => {
                let playing = match v["cur"].as_str() {
                    Some("A") => Heard::A,
                    Some("B") => Heard::B,
                    _ => Heard::X,
                };
                live.blind_test = Some(BlindTest { playing, x_is_eq: v["xIsEq"] == true });
            }
            other => panic!("the test doesn't know the session field {other}"),
        }
    }
}

#[test]
fn text_matches_the_javascript_interface() {
    let cases: Map<String, Value> = serde_json::from_str(include_str!("golden/apo.json")).unwrap();
    assert!(cases.len() >= 69);
    let mut bad = Vec::new();
    for (name, c) in &cases {
        let mut s = State::from_saved(c["store"]["state"].as_object());
        put_live(&mut s, c["session"].as_object().unwrap());
        let (want, file) = (&c["expect"], s.file_text());
        let mut check = |what: &str, got: &str| {
            if want[what] != got {
                bad.push(format!("{name}, {what}\n--- JavaScript\n{}\n--- Rust\n{got}", want[what].as_str().unwrap_or("(nothing)")));
            }
        };
        check("file", &file.text);
        if s.live.blind_test.is_none() {
            check("export", &s.export_text());
            check("graphic", &s.graphic_eq_text());
        } else if want["clamped"] != file.clamped {
            bad.push(format!("{name}, clamped: {}", file.clamped));
        }
    }
    assert!(bad.is_empty(), "{} differ:\n\n{}", bad.len(), bad.join("\n\n"));
}
