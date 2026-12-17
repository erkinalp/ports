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

#[test]
fn the_journal_adapters_sync_and_prepare() {
    use cc_takeoff::journal::{ObjectJournal, chunk_journal_base, chunk_journal_delta};
    let spec = json!({ "arrays": { "items": "id" } });
    let mut obj = json!({ "name": "Tower", "items": [{ "id": "a", "n": 1 }] });
    let mut j = ObjectJournal::new(spec.clone(), Some(json!({ "name": "Tower" })));
    let mut extras = |h: &mut ChunkHistory| {
        let _ = h.set_extra("x:pic", Some("PIC"));
    };
    let b = j.base(&obj, &json!(1), Some(&mut extras));
    assert_eq!(b.data["kind"], "chunks");
    assert!(b.data["chunks"].as_array().is_some_and(|a| a.iter().any(|c| c.get(0) == Some(&json!("x:pic")))));
    let e0 = j.epoch();
    commit_base(&mut j.h, b.rev);
    // the same identity and object: nothing changed
    assert!(j.delta(&obj, &json!(1), Some(&mut extras)).is_none());
    obj["name"] = json!("Tower 2");
    let d = j.delta(&obj, &json!(1), Some(&mut extras)).unwrap_or_else(|| panic!("delta"));
    assert_eq!(d.data["set"], json!([["k:name", "\"Tower 2\""]]));
    assert_eq!(j.epoch(), e0, "the same identity keeps the baseline");
    commit_delta(&mut j.h, &d.taken);
    assert!(j.delta(&obj, &json!(1), Some(&mut extras)).is_none());
    // a new identity resets the baseline: a base again, with a new epoch
    let b2 = j.base(&obj, &json!(2), Some(&mut extras));
    assert_eq!(b2.data["kind"], "chunks");
    assert_ne!(j.epoch(), e0);
    // chunkJournal's prepare hook runs before the write
    let mut h = ChunkHistory::new(spec.clone(), 200, 96e6, 20);
    h.reset(&json!({ "name": "A", "items": [] }));
    let mut prep = |hh: &mut ChunkHistory| {
        let _ = hh.set_extra("x:prep", Some("V"));
    };
    let bb = chunk_journal_base(&mut h, None, Some(&mut prep));
    let chunks = bb.data["chunks"].as_array().cloned().unwrap_or_default();
    assert!(chunks.iter().any(|c| c.get(0) == Some(&json!("x:prep")) && c.get(1) == Some(&json!("V"))));
    commit_base(&mut h, bb.rev);
    let mut st = json!({ "name": "A", "items": [] });
    st["name"] = json!("B");
    assert!(h.commit(&st, "Rename", None, false).unwrap_or(None).is_some());
    let dd = chunk_journal_delta(&mut h, Some(&json!({ "n": 1 })), Some(&mut prep)).unwrap_or_else(|| panic!("delta"));
    assert_eq!(dd.data["kind"], "chunks-delta");
    assert_eq!(dd.meta.as_ref().and_then(|m| m.get("n")).and_then(Value::as_u64), Some(1));
    assert!(fold_chunks(&bb.data, &[dd.data.clone()]).is_ok());
}

#[test]
fn the_chunk_journal_runs_prepare_and_commits() {
    use cc_takeoff::journal::ChunkJournal;
    let spec = json!({ "arrays": { "items": "id" } });
    let mut h = ChunkHistory::new(spec.clone(), 200, 96e6, 20);
    let state = json!({ "name": "Tower", "items": [{ "id": "a", "n": 1 }], "num": 5 });
    h.reset(&state);
    let mut j = ChunkJournal::new(h, Some(json!({ "name": "Tower" })));
    j.prepare = Some(Box::new(|hh: &mut ChunkHistory| {
        let _ = hh.set_extra("x:pic", Some("PIC"));
    }));
    assert_eq!(j.kind(), "chunks");
    let e0 = j.epoch();
    // base(): prepare runs first, so the extra chunk is in the copy
    let b = j.base();
    assert_eq!(b.data["kind"], "chunks");
    assert_eq!(b.meta.as_ref().and_then(|m| m.get("name")).and_then(Value::as_str), Some("Tower"));
    assert!(
        b.data["chunks"].as_array().is_some_and(|a| a.iter().any(|c| c.get(0) == Some(&json!("x:pic")) && c.get(1) == Some(&json!("PIC"))))
    );
    j.commit_base(&b);
    // nothing changed; prepare runs again, sets the same extra, and delta() is None
    assert!(j.delta().is_none());
    // an edit: delta() carries only the changed chunk and commits clean
    let mut st2 = state.clone();
    st2["name"] = json!("Tower 2");
    assert!(j.h.commit(&st2, "Rename", None, false).unwrap_or(None).is_some());
    let d = j.delta().unwrap_or_else(|| panic!("delta"));
    assert_eq!(d.data["kind"], "chunks-delta");
    assert_eq!(stringify(&d.data), r#"{"kind":"chunks-delta","v":1,"set":[["k:name","\"Tower 2\""]],"del":[]}"#);
    assert_eq!(d.meta.as_ref().and_then(|m| m.get("name")).and_then(Value::as_str), Some("Tower"));
    j.commit_delta(&d);
    assert!(j.delta().is_none(), "after the commit nothing is dirty");
    assert_eq!(j.epoch(), e0, "the epoch only moves on a reset");
    // fold the base with the delta: the recovered state
    let rec = json!({ "data": b.data, "segments": [d.data] });
    let recovered = recover_state(&rec, &spec).unwrap_or(Value::Null);
    assert_eq!(stringify(&recovered), stringify(&st2));
    assert_eq!(recover_extras(&rec), vec![("x:pic".to_string(), "PIC".to_string())]);
}

#[test]
fn the_journal_documents_set_their_view_and_revive_hooks() {
    use cc_takeoff::journal::{ChunkJournal, ObjectJournal};
    let spec = json!({ "arrays": { "items": "id" } });
    // ObjectJournal: a cache the view leaves out is not a chunk and its edits make no delta
    let mut j = ObjectJournal::new(spec.clone(), Some(json!({ "n": 1 })));
    j.set_view(Some(Box::new(|s: &Value| -> Value {
        let mut o = s.as_object().cloned().unwrap_or_default();
        o.remove("cache");
        Value::Object(o)
    })));
    let mut obj = json!({"name": "A", "items": [{"id": "a", "n": 1}], "cache": {"x": 1}});
    let b = j.base(&obj, &json!(1), None);
    assert!(
        b.data["chunks"].as_array().is_some_and(|a| !a.iter().any(|c| c.get(0) == Some(&json!("k:cache")))),
        "the view left the cache out of the base"
    );
    commit_base(&mut j.h, b.rev);
    obj["cache"]["x"] = json!(2);
    assert!(j.delta(&obj, &json!(1), None).is_none(), "a cache-only edit is no delta");
    obj["name"] = json!("B");
    let d = j.delta(&obj, &json!(1), None).unwrap_or_else(|| panic!("delta"));
    assert_eq!(stringify(&d.data), r#"{"kind":"chunks-delta","v":1,"set":[["k:name","\"B\""]],"del":[]}"#);
    // ChunkJournal: revive on undo through the history it holds
    let mut h = ChunkHistory::new(spec, 200, 96e6, 20);
    h.reset(&obj);
    let mut cj = ChunkJournal::new(h, None);
    cj.set_revive(Some(Box::new(|key: &str, v: Value, _s: &Value| -> Value {
        if key == "k:name" { json!("revived") } else { v }
    })));
    let mut st = obj.clone();
    let base_out = cj.base();
    cj.commit_base(&base_out);
    st["name"] = json!("C");
    assert!(cj.h.commit(&st, "Rename", None, false).unwrap_or(None).is_some());
    let d2 = cj.delta().unwrap_or_else(|| panic!("delta2"));
    assert_eq!(d2.data["set"], json!([["k:name", "\"C\""]]));
    cj.commit_delta(&d2);
    assert_eq!(cj.h.undo(&mut st), Some("Rename".to_string()));
    assert_eq!(st["name"], json!("revived"), "the revive hook ran when undo put the value back");
}

#[test]
fn follow_journal_delegates_to_the_current_journal() {
    use cc_takeoff::journal::{ChunkJournal, FollowJournal};
    let spec = json!({ "arrays": { "items": "id" } });
    let mut h = ChunkHistory::new(spec, 200, 96e6, 20);
    let mut st = json!({"name": "A", "items": [{"id": "a", "n": 1}]});
    h.reset(&st);
    let mut j = ChunkJournal::new(h, Some(json!({ "n": 1 })));
    {
        let mut fj = FollowJournal(&mut j);
        let e0 = fj.epoch();
        let b = fj.base();
        assert_eq!(b.data["kind"], "chunks");
        fj.0.commit_base(&b);
        st["name"] = json!("B");
        assert!(fj.0.h.commit(&st, "Rename", None, false).unwrap_or(None).is_some());
        let d = fj.delta().unwrap_or_else(|| panic!("delta"));
        assert_eq!(d.data["set"], json!([["k:name", "\"B\""]]));
        fj.0.commit_delta(&d);
        assert!(fj.delta().is_none());
        assert_eq!(fj.epoch(), e0);
    }
    assert!(j.delta().is_none(), "the journal follows on after the wrapper goes");
}
