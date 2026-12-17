//! The chunk journal (`history/journal.js`) against the JS module run under node: the base and delta copies, their
//! commit, the fold of a base with its deltas, the extras and the recovered state.

use cc_takeoff::chunks::split;
use cc_takeoff::history::ChunkHistory;
use cc_takeoff::journal::*;
use cc_takeoff::jv::stringify;
use serde_json::{Value, json};

#[test]
fn the_journal() {
    let spec = json!({ "arrays": { "items": "id" } });
    let mut h = ChunkHistory::new(spec.clone(), 200, 96e6, 20);
    let mut state = json!({ "name": "Tower", "items": [{ "id": "a", "n": 1 }, { "id": "b", "n": 2 }], "num": 5 });
    h.reset(&state);
    assert_eq!(h.set_extra("x:picture", Some("abc")), Ok(true));
    let meta = json!({ "name": "Tower" });
    let b = base(&h, Some(&meta));
    assert_eq!(b.data["kind"], "chunks");
    assert_eq!(b.data["v"], 1);
    assert_eq!(b.data["chunks"].as_array().map(|a| a.len()), Some(split(&state, &spec).len() + 1));
    assert_eq!(b.size, 148.0);
    assert_eq!(b.meta.as_ref().and_then(|m| m.get("name")).and_then(Value::as_str), Some("Tower"));
    assert!(b.data.get("meta").is_none());
    commit_base(&mut h, b.rev);
    assert!(h.dirty.is_empty());
    state["name"] = json!("Tower 2");
    assert!(h.commit(&state, "Rename", None, false).unwrap_or(None).is_some());
    let d = delta(&h, Some(&meta)).unwrap_or_else(|| panic!("delta"));
    assert_eq!(stringify(&d.data), r#"{"kind":"chunks-delta","v":1,"set":[["k:name","\"Tower 2\""]],"del":[]}"#);
    assert_eq!(d.meta.as_ref().and_then(|m| m.get("name")).and_then(Value::as_str), Some("Tower"));
    assert_eq!(d.size, 18.0);
    commit_delta(&mut h, &d.taken);
    assert!(h.dirty.is_empty());
    assert!(delta(&h, Some(&meta)).is_none());
    // fold the base with its deltas, recover the extras and the state
    assert_eq!(fold_chunks(&b.data, &[]).unwrap_or_default().len(), 7);
    assert_eq!(fold_chunks(&b.data, &[d.data.clone()]).unwrap_or_default().len(), 7);
    let rec = json!({ "data": b.data, "segments": [d.data] });
    assert_eq!(recover_extras(&rec), vec![("x:picture".to_string(), "abc".to_string())]);
    let recovered = recover_state(&rec, &spec).unwrap_or(Value::Null);
    assert_eq!(stringify(&recovered), stringify(&state));
    assert_eq!(fold_chunks(&json!({ "kind": "nope", "chunks": [] }), &[]), Err("Not a chunk copy.".to_string()));
    assert_eq!(fold_chunks(&b.data, &[json!({ "kind": "nope", "set": [], "del": [] })]), Err("Not a chunk change.".to_string()));
}
