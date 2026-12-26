//! The learn section in the project file (model.js `toJSON` / `readProject`): `project_json` writes it through
//! `learn::write_learn` when the takeoff has one, `read_project` reads it through `learn::read_learn` with its
//! warnings, and a project without it has no `learn` key.

use cc_takeoff::learn::{empty_learn, learn_symbol, learned_count, save_repeat, save_set};
use cc_takeoff::model::{project_json, read_project};
use serde_json::{Value, json};

fn raw_tpl() -> Value {
    json!({"w": 4, "h": 4, "data": [0, 1, 1, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0, 1, 1, 0]})
}

fn state_with_learn() -> Value {
    let items = json!([{"id": "i1", "name": "Door", "type": "count", "color": "#123456", "unit": "EA"}]);
    let mut s = json!({
        "name": "Job", "files": [], "sheets": {}, "items": items, "marks": [], "areas": [], "seq": 1,
    });
    let at = "2026-12-05T00:00:00.000Z";
    let mut rnd = || 0.5;
    let mut l = empty_learn();
    let run = json!({
        "item": { "name": "Door", "color": "#123456", "unit": "EA" },
        "tpl": raw_tpl(), "px": 1.0, "ft": null, "th": 0.8, "n": 3.0, "at": at,
    });
    let sym = learn_symbol(&mut l, &run, at, &mut rnd);
    assert_eq!(learned_count(&l), 1.0, "one symbol ({sym})");
    let set = save_set(&mut l, &json!("Base"), &items, at, &mut rnd);
    assert!(set.is_string(), "the set was saved: {set}");
    let clip = json!({"items": [], "marks": [{"item": "i1", "kind": "count", "pts": [[1.0, 1.0]]}]});
    let rep = save_repeat(&mut l, &json!("Pattern"), &clip, at, &mut rnd);
    assert!(rep.is_string(), "the repeat was saved: {rep}");
    assert_eq!(learned_count(&l), 3.0);
    if let Some(o) = s.as_object_mut() {
        o.insert("learn".into(), l);
    }
    s
}

#[test]
fn the_project_file_carries_what_the_takeoff_learned() {
    let state = state_with_learn();
    let at = "2026-12-06T00:00:00.000Z";
    let project = project_json(&state, at);
    let l = project.get("learn").cloned().unwrap_or(Value::Null);
    assert_eq!(l.get("v").and_then(Value::as_f64), Some(1.0), "the learn section is written: {l}");
    assert_eq!(cc_takeoff::jv::arr(l.get("symbols")).map_or(0, Vec::len), 1);
    assert_eq!(cc_takeoff::jv::arr(l.get("sets")).map_or(0, Vec::len), 1);
    assert_eq!(cc_takeoff::jv::arr(l.get("repeats")).map_or(0, Vec::len), 1);
    assert!(l.get("off").is_none(), "learning is on by default");
    // reading it back keeps everything, with no warnings
    let r = read_project(&project).unwrap_or_else(|e| panic!("read: {e}"));
    assert!(r.warnings.is_empty(), "warnings: {:?}", r.warnings);
    let rl = r.state.get("learn").cloned().unwrap_or(Value::Null);
    assert_eq!(learned_count(&rl), 3.0, "the symbol, the set and the repeat came back: {rl}");
    let sym = cc_takeoff::jv::arr(rl.get("symbols")).and_then(|s| s.first()).cloned().unwrap_or(Value::Null);
    assert_eq!(sym.get("found").and_then(Value::as_f64), Some(3.0));
    assert_eq!(sym.get("item").and_then(|i| cc_takeoff::jv::str(i.get("name"))), Some("Door"));
    assert_eq!(cc_takeoff::jv::str(cc_takeoff::jv::arr(rl.get("sets")).and_then(|s| s.first()).and_then(|s| s.get("name"))), Some("Base"));
    assert_eq!(
        cc_takeoff::jv::str(cc_takeoff::jv::arr(rl.get("repeats")).and_then(|s| s.first()).and_then(|s| s.get("name"))),
        Some("Pattern")
    );
    // the off switch travels
    let mut off = state.clone();
    if let Some(l) = off.get_mut("learn").and_then(|l| l.as_object_mut()) {
        l.insert("off".into(), Value::Bool(true));
    }
    let p = project_json(&off, at);
    assert_eq!(p.get("learn").and_then(|l| l.get("off")), Some(&Value::Bool(true)));
    let r = read_project(&p).unwrap_or_else(|e| panic!("read: {e}"));
    assert_eq!(r.state.get("learn").and_then(|l| l.get("off")), Some(&Value::Bool(true)));
}

#[test]
fn a_project_without_learning_has_no_learn_key_and_a_newer_one_is_left_out_with_a_warning() {
    let bare = json!({
        "format": "takeoffcraft-project", "version": 1, "name": "Job",
        "files": [], "sheets": {}, "items": [], "marks": [], "areas": [], "seq": 0,
    });
    let p = project_json(&bare, "2026-12-06T00:00:00.000Z");
    assert!(p.get("learn").is_none(), "no learn section: {p}");
    let r = read_project(&p).unwrap_or_else(|e| panic!("read: {e}"));
    assert!(r.state.get("learn").is_none());
    assert!(r.warnings.is_empty());

    // what a newer TakeoffCraft learned is left out here, with readLearn's warning
    let newer = json!({
        "format": "takeoffcraft-project", "version": 1, "name": "Job",
        "files": [], "sheets": {}, "items": [], "marks": [],
        "learn": { "v": 999, "symbols": [], "sets": [], "asm": [], "repeats": [] },
    });
    let r = read_project(&newer).unwrap_or_else(|e| panic!("read: {e}"));
    assert!(r.state.get("learn").is_none(), "the newer section is left out");
    assert_eq!(r.warnings, vec![cc_takeoff::i18n::t("sx.su811.file.newer")]);

    // a damaged section says so
    let bad = json!({
        "format": "takeoffcraft-project", "version": 1, "name": "Job",
        "files": [], "sheets": {}, "items": [], "marks": [],
        "learn": { "v": "one" },
    });
    let r = read_project(&bad).unwrap_or_else(|e| panic!("read: {e}"));
    assert!(r.state.get("learn").is_none());
    assert_eq!(r.warnings, vec![cc_takeoff::i18n::t("sx.su811.file.bad")]);
}
