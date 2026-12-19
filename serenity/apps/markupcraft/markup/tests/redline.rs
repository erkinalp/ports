//! Redline to revision (`redline.js`, 0.8 EG.19) against the JS module's own answers (run under node): the package,
//! the file name, the answers file cleaned, and the answers applied to the store.

use cc_markup::json::{markup_from_value, markup_value, stringify};
use cc_markup::model::Store;
use cc_markup::redline::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    stringify(a) == stringify(b)
}

fn markups() -> Vec<Value> {
    vec![
        json!({ "id": "mc-1", "sheet": "s:0", "type": "cloud", "rect": [10, 20, 110, 120], "pts": [[10, 20], [110, 120]], "text": "Fix wall", "comment": "c", "label": "L", "author": "Pat",
            "modified": "2026-12-02T00:00:00Z", "created": "2026-12-01T00:00:00Z", "status": "Open",
            "replies": [{ "id": "r1", "author": "Pat", "date": "2026-12-02T00:00:00Z", "text": "hi", "kind": "comment", "status": "" },
                { "id": "r2", "author": "Pat", "date": "2026-12-02T00:00:00Z", "text": "Status set", "kind": "status", "status": "Open" }] }),
        json!({ "id": "mc-2", "sheet": "s:1", "type": "line", "pts": [[5, 5], [50, 60]], "text": "", "comment": "", "author": "", "modified": "", "created": "2026-12-01T00:00:00Z", "status": "Open",
            "task": { "title": "Fix the wall", "assignee": null, "due": "", "state": "Open", "link": null } }),
        json!({ "id": "mc-3", "sheet": "s:0", "type": "text", "rect": [0, 0, 50, 20], "status": "Accepted" }),
        json!({ "id": "mc-4", "sheet": "s:0", "type": "note", "rect": [0, 0, 50, 20], "locked": true, "status": "Open" }),
        json!({ "id": "mc-5", "sheet": "s:0", "type": "note", "rect": [0, 0, 50, 20], "flat": true, "status": "Open" }),
        json!({ "id": "mc-6", "sheet": "s:0", "type": "image", "rect": [0, 0, 50, 20], "status": "Open" }),
        json!({ "id": "mc-7", "sheet": "zz", "type": "note", "rect": [0, 0, 50, 20], "status": "Open" }),
    ]
}
fn sheets() -> Vec<Value> {
    vec![
        json!({ "key": "s:0", "sheetNo": "A-101", "title": "Plan", "view": [0, 0, 612, 792], "file": "a.pdf", "mmPerPt": 0.1 }),
        json!({ "key": "s:1", "sheetNo": "", "title": "Elev", "view": [0, 0, 400, 300], "file": "" }),
    ]
}

#[test]
fn the_package_and_the_name() {
    let pkg = build_redline(&markups(), &sheets(), "Tower 1", "r2", "Pat", "open", None, "2026-12-15T00:00:00Z");
    assert!(same(
        &pkg,
        &json!({ "format": "cc-redline", "v": 1, "project": "Tower 1", "revision": "r2", "by": "Pat", "exported": "2026-12-15T00:00:00Z",
            "sheets": [{ "number": "A-101", "title": "Plan", "file": "a.pdf", "size": [612, 792], "mmPerPt": 0.1 },
                { "number": "", "title": "Elev", "file": "", "size": [400, 300] }],
            "items": [
                { "id": "mc-1", "sheet": "A-101", "kind": "revise", "type": "cloud", "frac": { "box": [0.016, 0.025, 0.18, 0.152] },
                  "pt": { "box": [10, 20, 110, 120], "pts": [[10, 20], [110, 120]] }, "text": "Fix wall", "comment": "c", "label": "L", "author": "Pat",
                  "date": "2026-12-02T00:00:00Z", "status": "Open", "replies": [{ "author": "Pat", "date": "2026-12-02T00:00:00Z", "text": "hi" }] },
                { "id": "mc-2", "sheet": "Elev", "kind": "point", "type": "line", "frac": { "box": [0.013, 0.017, 0.125, 0.2], "pts": [[0.013, 0.017], [0.125, 0.2]] },
                  "pt": { "box": [5, 5, 50, 60], "pts": [[5, 5], [50, 60]] }, "text": "", "comment": "", "label": "", "author": "", "date": "2026-12-01T00:00:00Z",
                  "status": "Open", "replies": [], "task": { "title": "Fix the wall", "assignee": null, "due": null, "state": "Open", "link": null } }
            ] })
    ));
    assert_eq!(redline_file_name(&json!({ "project": "Tower 1", "revision": "r2" })), "Tower-1-r2.redline.json");
    assert_eq!(redline_file_name(&json!({ "project": "a b/c", "revision": "" })), "a-b-c.redline.json");
    assert_eq!(redline_file_name(&json!({})), "markup.redline.json");
    let ans = json!({ "format": "cc-redline-answers", "v": 1, "project": "Tower 1", "revision": "r2", "by": "CadCraft", "items": [
        { "id": "mc-1", "decision": "accepted", "note": "Done", "by": "Ann", "date": "2026-12-10" },
        { "id": "bad id", "decision": "accepted" }, { "id": "mc-2", "decision": "whatever" },
        { "id": "mc-2", "decision": "rejected", "note": "  no  " } ] });
    assert!(same(
        &clean_answers(&ans),
        &json!({ "format": "cc-redline-answers", "v": 1, "project": "Tower 1", "revision": "r2", "by": "CadCraft", "items": [
            { "id": "mc-1", "decision": "accepted", "note": "Done", "by": "Ann", "date": "2026-12-10" },
            { "id": "mc-2", "decision": "rejected", "note": "  no  ", "by": "", "date": "" } ] })
    ));
    assert!(clean_answers(&json!({})).is_null() && clean_answers(&Value::Null).is_null());
}

#[test]
fn applying_the_answers() {
    let mut st = Store::new();
    let mk = |id: &str, extra: Value| -> cc_markup::model::Markup {
        let mut o = json!({ "id": id, "sheet": "s:0", "type": "note", "rect": [0, 0, 5, 5], "status": "Open", "replies": [] });
        if let (Some(base), Some(e)) = (o.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                base.insert(k.clone(), v.clone());
            }
        }
        markup_from_value(&o)
    };
    st.change("add", |tx| -> Result<(), cc_markup::model::StoreError> {
        tx.add(mk("mc-1", json!({ "replies": [{ "id": "r1", "author": "Pat", "date": "2026-12-02T00:00:00Z", "text": "hi", "kind": "comment", "status": "" }] })))?;
        tx.add(mk("mc-2", json!({ "task": { "title": "Fix the wall", "assignee": null, "due": "", "state": "Open", "created": "2026-12-01T00:00:00Z", "by": "Pat", "link": null } })))?;
        tx.add(mk("mc-x", json!({})))?;
        tx.add(mk("mc-t", json!({ "task": { "title": "Apply it", "assignee": null, "due": "", "state": "Open", "created": "2026-12-01T00:00:00Z", "by": "Pat", "link": null } })))?;
        Ok(())
    })
    .unwrap_or(());
    let now = st.env.now_iso();
    let ans = json!({ "format": "cc-redline-answers", "v": 1, "by": "CadCraft", "items": [
        { "id": "mc-1", "decision": "accepted", "note": "Done", "by": "Ann", "date": "2026-12-10" },
        { "id": "mc-2", "decision": "rejected", "note": "", "by": "", "date": "" },
        { "id": "nope", "decision": "done" },
        { "id": "mc-x", "decision": "accepted", "note": "" },
        { "id": "mc-t", "decision": "accepted", "note": "Applied OK", "by": "Ann" } ] });
    let u0 = st.undo_stack.len();
    let res = apply_answers(&mut st, &ans, "Fallback", &now).unwrap_or(Value::Null);
    assert!(same(&res, &json!({ "applied": ["mc-1", "mc-2", "mc-x", "mc-t"], "unknown": ["nope"], "skipped": [] })));
    assert_eq!(st.undo_stack.len(), u0 + 1, "one undo step");
    let get = |id: &str| st.get(id).cloned().unwrap_or_else(|| markup_from_value(&json!({})));
    let m1 = get("mc-1");
    assert_eq!(m1.status, "Accepted");
    assert!(m1.replies.iter().any(|r| r.kind == "status" && r.status == "Accepted"));
    assert!(m1.replies.iter().any(|r| r.kind == "comment" && r.text == "Done" && r.author == "Ann"));
    let m2 = get("mc-2");
    assert_eq!(m2.status, "Rejected");
    let t2 = m2.extra.get("task").cloned().unwrap_or(Value::Null);
    assert!(t2["state"] == json!("Open") && t2["closed"].is_null());
    let mx = get("mc-x");
    assert!(mx.status == "Accepted" && mx.replies.len() == 1 && mx.replies[0].kind == "status");
    let mt = get("mc-t");
    assert_eq!(mt.status, "Accepted");
    let tt = mt.extra.get("task").cloned().unwrap_or(Value::Null);
    assert!(tt["state"] == json!("Done"));
    assert!(same(&tt["closed"], &json!({ "at": now, "how": "person", "who": "Ann", "summary": "Applied OK" })));
    assert!(apply_answers(&mut st, &json!({ "format": "nope" }), "Fallback", &now).is_err());
    let _ = markup_value(&m1);
}
