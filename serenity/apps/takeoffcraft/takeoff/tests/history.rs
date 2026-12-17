//! The chunked undo history (`history/history.js`) against the JS module run under node: reset, commit (with a keys
//! hint and verify), the dirty log, undo/redo, rollback, the extras and the take/commit of the journal.

use cc_takeoff::history::ChunkHistory;
use cc_takeoff::jv::stringify;
use serde_json::{Value, json};

fn state() -> Value {
    json!({ "name": "Tower", "items": [{ "id": "a", "n": 1 }, { "id": "b", "n": 2 }], "num": 5 })
}
fn dirty_keys(h: &ChunkHistory) -> Vec<String> {
    h.dirty.iter().map(|(k, _)| k.clone()).collect()
}

#[test]
fn the_history() {
    let spec = json!({ "arrays": { "items": "id" } });
    let mut h = ChunkHistory::new(spec, 200, 96e6, 20);
    let mut s = state();
    h.reset(&s);
    assert!(h.epoch().ends_with(":1"));
    assert_eq!(h.chunk_count(), 6);
    assert!(!h.can_undo());
    s["name"] = json!("Tower 2");
    let step = h.commit(&s, "Rename", None, false).unwrap_or(None);
    assert_eq!(step.map(|x| x.label), Some("Rename".to_string()));
    assert!(h.can_undo());
    assert_eq!(h.bytes(), 32.0);
    assert_eq!(dirty_keys(&h), ["k:name"]);
    let d = h.take_dirty().unwrap_or_else(|| panic!("dirty"));
    assert_eq!(d.set, vec![("k:name".to_string(), "\"Tower 2\"".to_string())]);
    assert!(d.del.is_empty());
    assert_eq!(d.bytes, 18.0);
    h.commit_dirty(&d.taken);
    assert!(dirty_keys(&h).is_empty());
    // a hinted edit: delete num, change item a
    if let Some(o) = s.as_object_mut() {
        o.remove("num");
    }
    s["items"][0]["n"] = json!(9);
    let hint: Vec<String> = ["o:items", "e:items:a", "k:num"].iter().map(|x| x.to_string()).collect();
    let step2 = h.commit(&s, "Edit items", Some(&hint), false).unwrap_or(None);
    assert_eq!(step2.map(|x| x.label), Some("Edit items".to_string()));
    assert_eq!(dirty_keys(&h), ["e:items:a", "k:num"]);
    assert_eq!(h.bytes(), 98.0);
    assert_eq!(h.undo(&mut s), Some("Edit items".to_string()));
    assert_eq!(stringify(&s), r#"{"name":"Tower 2","items":[{"id":"a","n":1},{"id":"b","n":2}],"num":5}"#);
    assert!(h.can_redo());
    assert_eq!(h.redo(&mut s), Some("Edit items".to_string()));
    assert_eq!(stringify(&s), r#"{"name":"Tower 2","items":[{"id":"a","n":9},{"id":"b","n":2}]}"#);
    // an edit that threw half-way
    s["name"] = json!("Half");
    assert!(h.rollback(&mut s));
    assert_eq!(stringify(&s), r#"{"name":"Tower 2","items":[{"id":"a","n":9},{"id":"b","n":2}]}"#);
    // extras ride outside the undo steps
    assert_eq!(h.set_extra("x:picture", Some("abc")), Ok(true));
    assert_eq!(h.set_extra("x:picture", Some("abc")), Ok(false));
    assert_eq!(h.extra_keys(), ["x:picture"]);
    let all = h.take_all();
    assert_eq!(all.chunks.len(), 6);
    assert_eq!(all.bytes, 150.0);
    // a keys hint that missed a change is a bug
    s["name"] = json!("Tower 3");
    s["extraKey"] = json!(1);
    let bad: Vec<String> = vec!["k:name".to_string()];
    assert_eq!(h.commit(&s, "x", Some(&bad), true), Err("history hint missed #keys, k:extraKey (x)".to_string()));
    assert!(h.epoch().ends_with(":1"));
    h.reset(&s);
    assert!(h.epoch().ends_with(":2"));
    assert_eq!(h.chunk_count(), 6);
    assert!(!h.can_undo());
}

#[test]
fn amend_drag_and_capture() {
    let spec = json!({ "arrays": { "items": "id" } });
    let mut h = ChunkHistory::new(spec, 200, 96e6, 20);
    let mut s = state();
    h.reset(&s);
    s["name"] = json!("Tower 2");
    assert!(h.commit(&s, "Rename", None, false).unwrap_or(None).is_some());
    // a typed value made on top of the drag: the same step
    s["items"][0]["n"] = json!(9);
    let k: Vec<String> = vec!["e:items:a".to_string()];
    assert_eq!(h.amend(&s, Some(&k)).map(|x| x.label), Some("Rename".to_string()));
    assert_eq!(h.undo_stack.len(), 1);
    assert_eq!(h.bytes(), 64.0);
    assert_eq!(h.undo(&mut s), Some("Rename".to_string()));
    assert_eq!(stringify(&s), r#"{"name":"Tower","items":[{"id":"a","n":1},{"id":"b","n":2}],"num":5}"#);
    assert_eq!(h.redo(&mut s), Some("Rename".to_string()));
    assert_eq!(stringify(&s), r#"{"name":"Tower 2","items":[{"id":"a","n":9},{"id":"b","n":2}],"num":5}"#);
    // an open step filled by sync
    let st = h.begin("Drag");
    assert!(st.open);
    assert_eq!(h.undo_stack.len(), 2);
    s["name"] = json!("During");
    assert!(h.sync(&s, false, None));
    let redo_name = h.undo_stack.last().and_then(|x| x.redo.iter().find(|(k, _)| k == "k:name")).map(|(_, v)| v.clone()).unwrap_or(None);
    assert_eq!(redo_name, Some("\"During\"".to_string()));
    s["items"][0]["n"] = json!(11);
    assert!(h.sync(&s, true, None));
    assert!(!h.undo_stack.last().map(|x| x.open).unwrap_or(true));
    assert_eq!(h.bytes(), 164.0);
    assert_eq!(h.undo(&mut s), Some("Drag".to_string()));
    assert_eq!(stringify(&s), r#"{"name":"Tower 2","items":[{"id":"a","n":9},{"id":"b","n":2}],"num":5}"#);
    // capture / restore
    s["name"] = json!("Cap");
    let rec = h.capture(&s, None).unwrap_or_default();
    assert_eq!(rec.bytes, 28.0);
    assert_eq!(rec.undo.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), ["k:name"]);
    assert_eq!(rec.redo.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), ["k:name"]);
    assert_eq!(stringify(&s), r#"{"name":"Cap","items":[{"id":"a","n":9},{"id":"b","n":2}],"num":5}"#);
    h.restore(&mut s, &rec.undo);
    assert_eq!(stringify(&s), r#"{"name":"Tower 2","items":[{"id":"a","n":9},{"id":"b","n":2}],"num":5}"#);
    h.restore(&mut s, &rec.redo);
    assert_eq!(stringify(&s), r#"{"name":"Cap","items":[{"id":"a","n":9},{"id":"b","n":2}],"num":5}"#);
}
