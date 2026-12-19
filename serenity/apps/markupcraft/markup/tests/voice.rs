//! Voice notes and decisions (`voice.js`, 0.8 EG.66) against the JS module's own answers (run under node): the MIME
//! cut, the voice and decision cleaning, the budget, the bytes→base64, the pinned rows and the store's add.

use cc_markup::json::{markup_from_value, markup_value, stringify};
use cc_markup::model::Store;
use cc_markup::tasks::task_of;
use cc_markup::voice::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}
const NOW: &str = "2026-12-15T06:40:36Z";

#[test]
fn the_cleaning() {
    assert_eq!(base_mime("audio/webm;codecs=opus"), "audio/webm");
    assert_eq!(base_mime("video/mp4"), "");
    assert!(same(
        &clean_voice(
            &json!({ "mime": "audio/webm;codecs=opus", "dur": 300.55, "data": "QUJD", "by": " Ann ", "at": "2026-12-01T00:00:00Z" }),
            NOW
        ),
        &json!({ "mime": "audio/webm", "dur": 120, "data": "QUJD", "by": "Ann", "at": "2026-12-01T00:00:00Z" })
    ));
    assert!(clean_voice(&Value::Null, NOW).is_null());
    assert!(clean_voice(&json!({ "mime": "audio/webm", "dur": 0, "data": "QUJD" }), NOW).is_null());
    assert!(clean_voice(&json!({ "mime": "audio/webm", "dur": 2, "data": "a b" }), NOW).is_null());
    assert!(clean_voice(&json!({ "mime": "audio/x", "dur": 2, "data": "QUJD" }), NOW).is_null());
    assert!(same(
        &clean_voice(&json!({ "mime": "audio/mp4", "dur": 2.345, "data": "QUJD=" }), NOW),
        &json!({ "mime": "audio/mp4", "dur": 2.3, "data": "QUJD=", "by": "", "at": NOW })
    ));
    assert!(same(
        &clean_decision(
            &json!({ "text": " Use option B ", "by": " Pat ", "at": "2026-12-01T00:00:00Z", "state": "Superseded", "supersededBy": "mc-2" }),
            NOW
        ),
        &json!({ "text": "Use option B", "by": "Pat", "at": "2026-12-01T00:00:00Z", "state": "Superseded", "supersededBy": "mc-2" })
    ));
    assert!(clean_decision(&json!({ "text": "   " }), NOW).is_null());
    assert!(same(
        &clean_decision(&json!({ "text": "x", "state": "Nope", "supersededBy": "bad id" }), NOW),
        &json!({ "text": "x", "by": "", "at": NOW, "state": "Decided", "supersededBy": "" })
    ));
    assert_eq!(recording_budget(), 120.0);
    assert!(same(
        &voice_from_bytes(b"ABC", "audio/ogg", 3.0, "Ann", NOW).unwrap_or(Value::Null),
        &json!({ "mime": "audio/ogg", "dur": 3, "data": "QUJD", "by": "Ann", "at": NOW })
    ));
    assert_eq!(
        voice_from_bytes(b"", "audio/ogg", 3.0, "Ann", NOW).unwrap_err(),
        "That recording is too long or not in a format the file can keep (120 seconds at most)."
    );
}

#[test]
fn the_pin_rows_and_the_store() {
    let m1 = json!({ "id": "mc-1", "sheet": "s:0", "type": "note", "text": "Use B", "comment": "", "author": "Pat", "modified": "2026-12-02T00:00:00Z", "created": "2026-12-01T00:00:00Z",
        "decision": { "text": "Use B", "by": "Pat", "at": "2026-12-01T00:00:00Z", "state": "Decided", "supersededBy": "" } });
    let m2 = json!({ "id": "mc-2", "sheet": "s:1", "type": "note", "text": "", "comment": "c", "author": "Ann", "modified": "2026-12-03T00:00:00Z", "created": "2026-12-01T00:00:00Z",
        "voice": { "mime": "audio/webm", "dur": 3.5, "data": "QUJD", "by": "", "at": "2026-12-01T00:00:00Z" } });
    let m3 = json!({ "id": "mc-3", "sheet": "s:0", "type": "text", "text": "plain", "modified": "2026-12-04T00:00:00Z" });
    let ids: Vec<Value> = pinned(&[m1.clone(), m2.clone(), m3]).iter().filter_map(|m| m.get("id").cloned()).collect();
    assert!(same(&Value::Array(ids), &json!(["mc-2", "mc-1"])));
    let f = |k: &str| format!("Sheet {k}");
    assert!(same(
        &pin_row(&m1, Some(&f)),
        &json!({ "id": "mc-1", "sheet": "Sheet s:0", "kind": "decision", "caption": "Use B", "comment": null, "author": "Pat",
            "decision": { "text": "Use B", "by": "Pat", "at": "2026-12-01T00:00:00Z", "state": "Decided", "supersededBy": null }, "created": "2026-12-01T00:00:00Z" })
    ));
    assert!(same(
        &pin_row(&m2, None),
        &json!({ "id": "mc-2", "sheet": "s:1", "kind": "voice", "caption": null, "comment": "c", "author": "Ann",
            "voice": { "seconds": 3.5, "by": null, "at": "2026-12-01T00:00:00Z", "transcript": null }, "created": "2026-12-01T00:00:00Z" })
    ));
    // the store: a decision note, and a second one superseding the first
    let mut st = Store::new();
    let note =
        markup_from_value(&json!({ "id": "mc-9", "sheet": "s:0", "type": "note", "text": "old", "pts": [[0, 0]], "status": "Open" }));
    st.change("add", |tx| -> Result<(), cc_markup::model::StoreError> {
        tx.add(note)?;
        Ok(())
    })
    .unwrap_or(());
    let u0 = st.undo_stack.len();
    let d1 = add_decision(&mut st, &json!({ "sheet": "s:0", "at": [10, 20], "text": "Use B", "by": "Pat" }), NOW).unwrap_or(Value::Null);
    assert_eq!(st.undo_stack.len(), u0 + 1, "one undo step");
    assert!(
        d1["type"] == json!("note") && d1["text"] == json!("Use B") && d1["subject"] == json!("Decision") && d1["author"] == json!("Pat")
    );
    assert!(same(&d1["pts"], &json!([[10, 20]])));
    assert!(same(&d1["style"]["color"], &json!("#1e8c3a")));
    let id1 = d1["id"].as_str().unwrap_or("").to_string();
    assert!(st.get(&id1).and_then(|m| m.extra.get("decision")).is_some_and(|d| d["state"] == json!("Decided")));
    let d2 = add_decision(&mut st, &json!({ "sheet": "s:0", "at": [30, 40], "text": "Use C", "by": "Ann", "supersedes": id1 }), NOW)
        .unwrap_or(Value::Null);
    let id2 = d2["id"].as_str().unwrap_or("").to_string();
    let old = st.get(&id1).and_then(|m| m.extra.get("decision")).cloned().unwrap_or(Value::Null);
    assert!(old["state"] == json!("Superseded") && old["supersededBy"] == json!(id2));
    assert!(add_decision(&mut st, &json!({ "sheet": "s:0", "at": [0, 0], "text": "x", "supersedes": "nope" }), NOW).is_err());
    assert!(add_decision(&mut st, &json!({ "sheet": "s:0", "at": [0, 0], "text": "   " }), NOW).is_err());
    // the store's note also gains its decision extra; the markup JSON writes it
    let v = markup_value(&st.get(&id2).cloned().unwrap_or_else(|| markup_from_value(&json!({}))));
    assert_eq!(v["decision"]["text"], json!("Use C"));
    let _ = task_of;
}
