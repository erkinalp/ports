//! The non-PDF sections of MarkupCraft 0.14.0's `tests/bin/test-markupcraft-field.mjs`, ported:
//! making/numbering/cleaning records, overdue and filters, the store ops with undo, the packed file text,
//! merging two copies, the CSV rows and the BCF topic.

use cc_markup::model::{Env, Store, StoreError};
use cc_markup::records::{
    LIMITS, SheetRef, assigned_to, clean_record, clean_record_reply, filter_records, is_overdue, make_record, merge_records, pack_records,
    record_no, record_rows, record_status_name, record_topic, record_type_name, unpack_records,
};
use serde_json::{Value, json};

const TODAY: &str = "2026-10-20";

fn env() -> Env {
    Env { now_ms: 1_791_806_400_000.0, count: 0, ..Env::default() }
}
fn vals(v: &[Value]) -> Vec<Value> {
    v.to_vec()
}
fn titles(v: &[cc_markup::records::Record]) -> Vec<String> {
    v.iter().map(|r| r.title.clone()).collect()
}

#[test]
fn making_numbering_cleaning() {
    let mut e = env();
    let r1 = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "at": [100, 200], "title": "Hood clearance", "text": "Is 18 in OK?",
                 "author": "Ana", "assignee": "Ben", "due": "2026-10-01" }),
        &[],
        &mut e,
    )
    .unwrap();
    let r2 =
        make_record(&json!({ "type": "rfi", "sheet": "f1:0", "at": [300, 400], "title": "Slab depression" }), &[r1.to_value()], &mut e)
            .unwrap();
    let s1 = make_record(
        &json!({ "type": "submittal", "sheet": "f1:0", "at": [50, 50], "title": "Walk-in cooler" }),
        &vals(&[r1.to_value(), r2.to_value()]),
        &mut e,
    )
    .unwrap();
    let l1 =
        make_record(&json!({ "type": "log", "sheet": "f1:0", "title": "Tuesday", "weather": "Rain", "crew": 12 }), &[], &mut e).unwrap();
    assert_eq!((r1.n, r2.n, s1.n, l1.n), (1.0, 2.0, 1.0, 1.0), "each type counts from 1 on its own");
    assert_eq!(record_no(&r2), "RFI-0002");
    assert_eq!(record_no(&s1), "SUB-0001");
    assert_eq!(record_no(&l1), "LOG-0001");
    assert_eq!(r1.status, "Open");
    assert_eq!(l1.status, "Draft");
    assert_eq!(l1.date.len(), 10, "a log is dated today");
    let gone = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0" }),
        &[json!({ "type": "rfi", "n": 9, "removed": "2026-01-01T00:00:00Z" })],
        &mut e,
    )
    .unwrap();
    assert_eq!(record_no(&gone), "RFI-0010", "a removed record keeps its number");

    let hostile = clean_record(
        &json!({ "id": "../x\"<", "type": "rfi", "n": -5, "title": "a\nb\u{0007}c", "text": "x".repeat(30000), "sheet": 7,
                 "at": [1e9, 2], "status": "Weird", "due": "2026-13-45", "assignee": "q".repeat(500),
                 "attachments": ["a.pdf", "a.pdf", "", { "name": "b.pdf" }, 5],
                 "replies": [{ "text": "" }, { "kind": "status", "status": "Nope" }, { "text": "ok", "date": "yesterday" }, null, "x"],
                 "crew": 3, "weather": "sun" }),
        &mut e,
    )
    .unwrap();
    assert!(hostile.id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')));
    assert_eq!(hostile.n, 1.0);
    assert_eq!(hostile.title, "a bc");
    assert_eq!(hostile.text.len(), 20000);
    assert!(hostile.at.is_none());
    assert!(hostile.sheet.is_empty());
    assert_eq!(hostile.status, "Open");
    assert!(hostile.due.is_empty());
    assert_eq!(hostile.assignee.len(), 120);
    assert_eq!(hostile.attachments.join("|"), "a.pdf|b.pdf");
    assert_eq!(hostile.replies.len(), 1);
    assert_eq!(hostile.replies[0].text, "ok");
    assert!(hostile.replies[0].date.starts_with("2026-"));
    assert!(hostile.crew.is_none());
    assert!(hostile.weather.is_empty());
    assert!(clean_record(&Value::Null, &mut e).is_none());
    assert!(clean_record(&json!({ "type": "markup" }), &mut e).is_none());
    assert!(clean_record(&json!([]), &mut e).is_none());
    assert!(cc_markup::records::statuses_of("submittal").contains(&"Approved as noted"));
    assert!(!cc_markup::records::statuses_of("rfi").contains(&"Approved"));
}

#[test]
fn overdue_filters() {
    let mut e = env();
    let r1 = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "title": "Hood clearance", "text": "Is 18 in OK?", "author": "Ana",
                 "assignee": "Ben", "due": "2026-10-01" }),
        &[],
        &mut e,
    )
    .unwrap();
    let r2 = make_record(&json!({ "type": "rfi", "sheet": "f1:0", "title": "Slab depression" }), &[r1.to_value()], &mut e).unwrap();
    let s1 = make_record(&json!({ "type": "submittal", "sheet": "f1:0", "title": "Walk-in cooler" }), &[], &mut e).unwrap();
    let l1 = make_record(&json!({ "type": "log", "sheet": "f1:0", "title": "Tuesday" }), &[], &mut e).unwrap();
    let closed = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "title": "Closed late", "due": "2026-09-01", "status": "Closed" }),
        &vals(&[r1.to_value(), r2.to_value()]),
        &mut e,
    )
    .unwrap();
    let soon = make_record(
        &json!({ "type": "submittal", "sheet": "f1:0", "title": "Due soon", "due": "2026-10-25", "assignee": " ben " }),
        &vals(&[s1.to_value()]),
        &mut e,
    )
    .unwrap();
    let mut gone = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "title": "Gone", "due": "2026-01-01" }),
        &vals(&[r1.to_value(), r2.to_value()]),
        &mut e,
    )
    .unwrap();
    gone.removed = "2026-10-01T00:00:00Z".into();
    let set = vec![r1.clone(), r2.clone(), s1.clone(), l1.clone(), closed, soon, gone];
    assert!(is_overdue(&r1, TODAY));
    assert!(!is_overdue(&r2, TODAY));
    assert!(!is_overdue(&set[4], TODAY));
    assert!(!is_overdue(&set[6], TODAY));
    let mut today_due = r1.clone();
    today_due.due = TODAY.into();
    assert!(!is_overdue(&today_due, TODAY));
    let mut yday_due = r1.clone();
    yday_due.due = "2026-10-19".into();
    assert!(is_overdue(&yday_due, TODAY));
    let f = |q: Value| titles(&filter_records(&set, &q, "Ben", TODAY));
    assert_eq!(f(json!({})).len(), 6, "removed records never list");
    assert_eq!(f(json!({ "due": "overdue" })), vec!["Hood clearance"]);
    assert_eq!(f(json!({ "due": "week" })), vec!["Due soon"]);
    let mut mine = f(json!({ "mine": true }));
    mine.sort();
    assert_eq!(mine, vec!["Due soon", "Hood clearance"]);
    assert_eq!(filter_records(&set, &json!({ "mine": true }), "", TODAY).len(), 0);
    assert_eq!(f(json!({ "type": "submittal" })).len(), 2);
    assert_eq!(f(json!({ "status": "Closed" })), vec!["Closed late"]);
    assert_eq!(f(json!({ "q": "cooler" })), vec!["Walk-in cooler"]);
    assert_eq!(f(json!({})), vec!["Hood clearance", "Slab depression", "Closed late", "Walk-in cooler", "Due soon", "Tuesday"]);
    assert!(assigned_to(&set[5], " BEN ") && !assigned_to(&set[5], ""));
}

#[test]
fn store_ops_with_undo() {
    let mut e = env();
    let r1 = make_record(&json!({ "type": "rfi", "sheet": "f1:0", "title": "Hood clearance" }), &[], &mut e).unwrap();
    let r2 = make_record(&json!({ "type": "rfi", "sheet": "f1:0", "title": "Slab depression" }), &[r1.to_value()], &mut e).unwrap();
    let mut st = Store::new();
    let add = |st: &mut Store, rec: cc_markup::records::Record| -> Result<(), StoreError> {
        st.change("Add", |tx| {
            tx.set_record(rec);
            Ok(())
        })
    };
    add(&mut st, r1.clone()).unwrap();
    assert_eq!(st.records.len(), 1);
    assert_eq!(st.live_records().len(), 1);
    assert!(st.dirty_sheets.contains("f1:0"));
    let mut edited = r1.clone();
    edited.title = "Changed".into();
    add(&mut st, edited).unwrap();
    assert_eq!(st.records.get(&r1.id).unwrap().title, "Changed");
    let mut removed = st.records.get(&r1.id).unwrap().clone();
    removed.removed = "2026-10-20T00:00:00Z".into();
    add(&mut st, removed).unwrap();
    assert_eq!(st.live_records().len(), 0);
    assert_eq!(st.records.len(), 1);
    st.undo();
    assert_eq!(st.live_records().len(), 1);
    st.undo();
    assert_eq!(st.records.get(&r1.id).unwrap().title, "Hood clearance");
    st.undo();
    assert_eq!(st.records.len(), 0);
    st.redo();
    assert_eq!(st.records.len(), 1);
    st.load_records(vec![r2.clone()]);
    assert_eq!(st.records.len(), 2);
    assert_eq!(st.on_sheet_records("f1:0").len(), 2);
    st.drop_sheets("f1:");
    assert_eq!(st.records.len(), 0);
}

#[test]
fn packed_into_the_file() {
    let mut e = env();
    let r1 = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "at": [100, 200], "title": "Hood clearance", "text": "Is 18 in OK?" }),
        &[],
        &mut e,
    )
    .unwrap();
    let r2 =
        make_record(&json!({ "type": "rfi", "sheet": "f1:0", "at": [300, 400], "title": "Slab depression" }), &[r1.to_value()], &mut e)
            .unwrap();
    let s1 = make_record(&json!({ "type": "submittal", "sheet": "f1:0", "at": [50, 50], "title": "Walk-in cooler" }), &[], &mut e).unwrap();
    let l1 =
        make_record(&json!({ "type": "log", "sheet": "f1:0", "title": "Tuesday", "weather": "Rain", "crew": 12 }), &[], &mut e).unwrap();
    let with = vec![r1.clone(), r2.clone(), s1.clone(), l1.clone()];
    let packed = pack_records(&with, &|k: &str| if k == "f1:0" { 0.0 } else { -1.0 }).unwrap();
    let v: Value = serde_json::from_str(&packed).unwrap();
    assert_eq!(v["records"].as_array().unwrap().len(), 4);
    assert!(v["records"][0].get("sheet").is_none(), "packed by page index, no sheet key");
    assert!(pack_records(&with, &|_| -1.0).is_none());
    assert!(pack_records(&[], &|_| 0.0).is_none());
    let back = unpack_records(&packed, 1, &mut e);
    assert_eq!(back.len(), 4);
    let by: std::collections::BTreeMap<String, cc_markup::records::Record> = back.iter().cloned().map(|(r, _)| (r.id.clone(), r)).collect();
    let got = by.get(&r1.id).unwrap();
    for (k, want) in [
        ("id", json!(r1.id)),
        ("type", json!(r1.typ)),
        ("n", json!(r1.n)),
        ("title", json!(r1.title)),
        ("text", json!(r1.text)),
        ("at", json!(r1.at.map(|p| vec![p[0], p[1]]))),
        ("status", json!(r1.status)),
        ("assignee", json!(r1.assignee)),
        ("due", json!(r1.due)),
        ("date", json!(r1.date)),
        ("weather", json!(r1.weather)),
        ("crew", json!(r1.crew)),
        ("author", json!(r1.author)),
        ("created", json!(r1.created)),
        ("modified", json!(r1.modified)),
        ("attachments", json!(r1.attachments)),
    ] {
        assert_eq!(got.to_value()[k], want, "field {k} comes back equal");
    }
    assert_eq!(got.replies, r1.replies);
    let log = by.get(&l1.id).unwrap();
    assert_eq!(log.weather, "Rain");
    assert_eq!(log.crew, Some(12.0));
    assert!(log.at.is_none());
    // the page mapping follows any page operation
    let moved: Value = serde_json::from_str(&pack_records(&with, &|k: &str| if k == "f1:0" { 3.0 } else { -1.0 }).unwrap()).unwrap();
    assert!(moved["records"].as_array().unwrap().iter().all(|r| r["page"].as_f64() == Some(3.0)));
    // untrusted input
    let mut dup = r1.to_value();
    dup["page"] = json!(0);
    let mut dup2 = r1.to_value();
    dup2["page"] = json!(0);
    dup2["title"] = json!("dup id");
    let mut bad_page = r1.to_value();
    bad_page["page"] = json!(99);
    let mut neg = r2.to_value();
    neg["page"] = json!(-1);
    let mut many = s1.to_value();
    many["page"] = json!(0);
    many["replies"] = Value::Array((0..3000).map(|i| json!({ "id": format!("r{i}"), "text": format!("t{i}") })).collect());
    let evil = json!({ "v": 1, "records": [bad_page, dup, dup2, { "type": "hack", "page": 0 }, neg, many] }).to_string();
    let u = unpack_records(&evil, 1, &mut e);
    assert_eq!(u.len(), 2, "out-of-range pages, duplicate ids and unknown types dropped");
    assert_eq!(u[0].0.title, "Hood clearance");
    assert_eq!(u[1].0.replies.len(), LIMITS.replies, "a thread is capped");
    assert!(unpack_records("not json", 5, &mut e).is_empty());
    assert!(unpack_records("{\"v\":2,\"records\":[]}", 5, &mut e).is_empty());
    assert!(unpack_records(&"x".repeat(LIMITS.json + 1), 5, &mut e).is_empty());
    assert!(unpack_records("", 5, &mut e).is_empty());
}

#[test]
fn merging_two_copies() {
    let mut e = env();
    let r1 = make_record(&json!({ "type": "rfi", "sheet": "f1:0", "at": [100, 200], "title": "Hood clearance", "text": "Is 18 in OK?", "author": "Ana", "assignee": "Ben", "due": "2026-10-01", "created": "2026-10-01T00:00:00Z", "modified": "2026-10-01T00:00:00Z" }), &[], &mut e).unwrap();
    let r2 = make_record(&json!({ "type": "rfi", "sheet": "f1:0", "title": "Slab depression", "created": "2026-10-01T00:00:00Z", "modified": "2026-10-01T00:00:00Z" }), &[r1.to_value()], &mut e).unwrap();
    let s1 = make_record(&json!({ "type": "submittal", "sheet": "f1:0", "title": "Walk-in cooler", "created": "2026-10-01T00:00:00Z", "modified": "2026-10-01T00:00:00Z" }), &[], &mut e).unwrap();
    let base = vec![r1.clone(), r2.clone(), s1.clone()];
    let mut a = base.clone();
    let a_reply = clean_record_reply(
        &json!({ "id": "a1", "text": "Yes, 18 in is fine.", "author": "Ana", "date": "2026-10-10T10:00:00Z" }),
        "rfi",
        &mut e,
    )
    .unwrap();
    a[0].status = "Answered".into();
    a[0].replies = vec![a_reply];
    a[0].modified = "2026-10-10T10:00:00Z".into();
    a[0].attachments = vec!["sketch.pdf".into()];
    let a_new = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "title": "A: new", "created": "2026-10-10T11:00:00Z" }),
        &vals(&a.iter().map(|r| r.to_value()).collect::<Vec<_>>()),
        &mut e,
    )
    .unwrap();
    a.push(a_new.clone());
    let mut b = base.clone();
    let b_reply = clean_record_reply(
        &json!({ "id": "b1", "text": "Checking with the architect.", "author": "Ben", "date": "2026-10-10T09:00:00Z" }),
        "rfi",
        &mut e,
    )
    .unwrap();
    b[0].due = "2026-11-01".into();
    b[0].replies = vec![b_reply];
    b[0].modified = "2026-10-10T09:00:00Z".into();
    b[0].attachments = vec!["spec.pdf".into(), "sketch.pdf".into()];
    b[1].removed = "2026-10-10T12:00:00Z".into();
    b[1].modified = "2026-10-10T12:00:00Z".into();
    let b_new = make_record(
        &json!({ "type": "rfi", "sheet": "f1:0", "title": "B: new", "created": "2026-10-10T11:30:00Z" }),
        &vals(&b.iter().map(|r| r.to_value()).collect::<Vec<_>>()),
        &mut e,
    )
    .unwrap();
    b.push(b_new.clone());
    assert_eq!((a_new.n, b_new.n), (3.0, 3.0));
    assert_ne!(a_new.id, b_new.id);
    let bv: Vec<Value> = b.iter().map(|r| r.to_value()).collect();
    let m = merge_records(&a, &bv, &mut e);
    let mm: std::collections::BTreeMap<String, cc_markup::records::Record> = m.records.iter().cloned().map(|r| (r.id.clone(), r)).collect();
    assert_eq!(m.records.len(), 5);
    let m1 = mm.get(&r1.id).unwrap();
    assert_eq!(m1.replies.iter().map(|x| x.id.clone()).collect::<Vec<_>>(), vec!["b1", "a1"]);
    assert_eq!(m1.status, "Answered");
    assert_eq!(m1.due, "2026-10-01");
    let mut att = m1.attachments.clone();
    att.sort();
    assert_eq!(att.join(","), "sketch.pdf,spec.pdf");
    assert_eq!(mm.get(&r2.id).unwrap().removed, "2026-10-10T12:00:00Z");
    assert!(m.added.contains(&b_new.id));
    assert_eq!(m.renumbered.len(), 1);
    assert_eq!(m.renumbered[0].id, b_new.id);
    assert_eq!(m.renumbered[0].to, 4.0);
    assert_eq!(mm.get(&b_new.id).unwrap().n, 4.0);
    assert_eq!(mm.get(&a_new.id).unwrap().n, 3.0);
    let m2 = merge_records(&m.records, &bv, &mut e);
    assert!(m2.added.is_empty() && m2.changed.is_empty() && m2.renumbered.is_empty());
    let m3 = merge_records(&b, &a.iter().map(|r| r.to_value()).collect::<Vec<_>>(), &mut e);
    let mm3: std::collections::BTreeMap<String, cc_markup::records::Record> =
        m3.records.iter().cloned().map(|r| (r.id.clone(), r)).collect();
    assert_eq!(mm3.get(&r1.id).unwrap().status, "Answered");
    assert_eq!(mm3.get(&r1.id).unwrap().replies.len(), 2);
    assert!(!mm3.get(&r2.id).unwrap().removed.is_empty());
    let mut edited = mm.get(&r2.id).unwrap().to_value();
    edited["removed"] = json!("");
    edited["modified"] = json!("2026-10-11T00:00:00Z");
    let me = merge_records(&m.records, &[edited], &mut e);
    let mme: std::collections::BTreeMap<String, cc_markup::records::Record> =
        me.records.iter().cloned().map(|r| (r.id.clone(), r)).collect();
    assert!(mme.get(&r2.id).unwrap().removed.is_empty(), "an edit made after the removal wins over it");
    let junk = merge_records(&[], &[json!({ "type": "nope" }), Value::Null], &mut e);
    assert!(junk.records.is_empty());
}

#[test]
fn csv_rows_and_topic() {
    let mut e = env();
    let r1 = make_record(&json!({ "type": "rfi", "sheet": "f1:0", "title": "Hood clearance", "text": "Is 18 in OK?", "assignee": "Ben", "due": "2026-10-01", "author": "Ana" }), &[], &mut e).unwrap();
    let l1 =
        make_record(&json!({ "type": "log", "sheet": "f1:0", "title": "Tuesday", "weather": "Rain", "crew": 12 }), &[], &mut e).unwrap();
    let sheet_of =
        |_r: &cc_markup::records::Record| SheetRef { title: "K-101".into(), file: "kitchen-plan-sheet.pdf".into(), page: Some(1.0) };
    let rows = record_rows(&[r1.clone(), l1.clone()], &sheet_of, TODAY);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0][0], "No.");
    assert_eq!(rows[1][0], "RFI-0001");
    assert_eq!(rows[1][10], "Yes", "overdue flagged");
    assert_eq!(rows[1].len(), rows[0].len());
    let topic = record_topic(&l1, "K-101", "k.pdf");
    assert_eq!(topic["kind"], "log");
    let d = topic["description"].as_str().unwrap();
    assert!(d.contains("Weather: Rain"));
    assert!(d.contains("People on site: 12"));
    assert_eq!(record_type_name("log"), "Daily log");
    assert_eq!(record_status_name("rfi", "Answered"), "Answered");
}
