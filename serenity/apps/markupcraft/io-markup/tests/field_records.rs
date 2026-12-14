//! The PDF section of MarkupCraft 0.14.0's `tests/bin/test-markupcraft-field.mjs`: the records of a set through the
//! Info entry `/MarkupCraftRecords` — save and read back, save again without doubling, remove the entry, an older
//! file, a hand-made entry cleaned on open, and a merge through two saved files.

use cc_io_markup::pages::{create, insert_page, new_page};
use cc_io_markup::read::{OpenOpts, Record, open_pdf};
use cc_io_markup::write::{WriteOpts, write_marked_up};
use cc_markup::model::Env;
use cc_markup::records::{Record as FieldRecord, make_record, merge_records, pack_records};
use serde_json::json;

const NOW: f64 = 1_791_882_000_000.0;

fn env() -> Env {
    Env { now_ms: NOW, count: 0, ..Env::default() }
}
fn open(bytes: &[u8], file_id: &str) -> Record {
    let mut e = Env { now_ms: NOW, count: 100_000, ..Env::default() };
    open_pdf(&mut e, bytes, &OpenOpts { file_id: file_id.into(), name: "x.pdf".into(), read_text: false }).unwrap()
}
fn one_page() -> Vec<u8> {
    let mut doc = create(NOW);
    let p = new_page(&mut doc, 612.0, 792.0);
    insert_page(&mut doc, 0, p).unwrap();
    doc.save()
}
fn write_with(base: &[u8], records: Option<String>) -> Vec<u8> {
    write_marked_up(base, &WriteOpts { pages: vec![], records, now_ms: NOW, ..WriteOpts::default() }).unwrap().0
}
fn make_set(e: &mut Env) -> (FieldRecord, FieldRecord, FieldRecord, FieldRecord) {
    let r1 = make_record(&json!({ "type": "rfi", "sheet": "f1:0", "at": [100, 200], "title": "Hood clearance", "text": "Is 18 in OK?", "author": "Ana", "assignee": "Ben", "due": "2026-10-01" }), &[], e).unwrap();
    let r2 =
        make_record(&json!({ "type": "rfi", "sheet": "f1:0", "at": [300, 400], "title": "Slab depression" }), &[r1.to_value()], e).unwrap();
    let s1 = make_record(
        &json!({ "type": "submittal", "sheet": "f1:0", "at": [50, 50], "title": "Walk-in cooler" }),
        &[r1.to_value(), r2.to_value()],
        e,
    )
    .unwrap();
    let l1 = make_record(&json!({ "type": "log", "sheet": "f1:0", "title": "Tuesday", "weather": "Rain", "crew": 12 }), &[], e).unwrap();
    (r1, r2, s1, l1)
}

#[test]
fn records_round_trip() {
    let base = one_page();
    let mut e = env();
    let (r1, r2, s1, l1) = make_set(&mut e);
    let packed = pack_records(&[r1.clone(), r2.clone(), s1.clone(), l1.clone()], &|k: &str| if k == "f1:0" { 0.0 } else { -1.0 });
    assert!(packed.is_some());
    let saved = write_with(&base, packed);
    let back = open(&saved, "f1");
    assert_eq!(back.records.len(), 4, "reopened: all four records");
    let by: std::collections::BTreeMap<String, FieldRecord> = back.records.iter().cloned().map(|(r, _)| (r.id.clone(), r)).collect();
    let got = by.get(&r1.id).unwrap();
    assert_eq!(got.title, r1.title);
    assert_eq!(got.at, r1.at);
    assert_eq!(got.text, r1.text);
    assert_eq!(got.status, r1.status);
    assert_eq!(got.assignee, r1.assignee);
    assert_eq!(got.due, r1.due);
    assert_eq!(got.created, r1.created);
    assert_eq!(got.modified, r1.modified);
    assert_eq!(got.attachments, r1.attachments);
    assert_eq!(got.replies, r1.replies);
    let log = by.get(&l1.id).unwrap();
    assert_eq!(log.weather, "Rain");
    assert_eq!(log.crew, Some(12.0));
    assert!(log.at.is_none(), "a daily log keeps weather, crew and no pin");
    assert!(back.records.iter().all(|(_, p)| *p == 0.0));

    // save again → the same four, none doubled
    let again = pack_records(
        &back
            .records
            .iter()
            .map(|(r, p)| {
                let mut r = r.clone();
                r.sheet = format!("f1:{}", *p as i64);
                r
            })
            .collect::<Vec<_>>(),
        &|k: &str| k.split(':').nth(1).and_then(|s| s.parse::<f64>().ok()).unwrap_or(-1.0),
    );
    let saved2 = write_with(&saved, again);
    let back2 = open(&saved2, "f1");
    assert_eq!(back2.records.len(), 4);
    let mut a: Vec<String> = back.records.iter().map(|(r, _)| r.id.clone()).collect();
    let mut b: Vec<String> = back2.records.iter().map(|(r, _)| r.id.clone()).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b, "save again: the same four, none doubled");

    // saving with none takes the entry out
    let cleared = write_with(&saved2, None);
    assert_eq!(open(&cleared, "f1").records.len(), 0);
    // an older file (no records key) opens unchanged
    let plain = open(&base, "f1");
    assert!(plain.records.is_empty());
    assert!(!plain.pages.is_empty());
}

#[test]
fn hand_made_entry_is_cleaned() {
    let base = one_page();
    let mut e = env();
    let (r1, r2, s1, _) = make_set(&mut e);
    let mut dup = r1.to_value();
    dup["page"] = json!(0);
    let mut dup2 = r1.to_value();
    dup2["page"] = json!(0);
    dup2["title"] = json!("dup id");
    let mut out_of_range = r1.to_value();
    out_of_range["page"] = json!(99);
    let mut neg = r2.to_value();
    neg["page"] = json!(-1);
    let mut many = s1.to_value();
    many["page"] = json!(0);
    many["replies"] = serde_json::Value::Array((0..3000).map(|i| json!({ "id": format!("r{i}"), "text": format!("t{i}") })).collect());
    let evil = json!({ "v": 1, "records": [out_of_range, dup, dup2, { "type": "hack", "page": 0 }, neg, many] }).to_string();
    let bad = write_with(&base, Some(evil));
    let got = open(&bad, "f1");
    assert_eq!(got.records.len(), 2, "out-of-range pages, duplicate ids and unknown types dropped");
    assert_eq!(got.records.iter().map(|(r, _)| r.replies.len()).max().unwrap_or(0) <= 1000, true);
}

#[test]
fn merge_through_two_saved_files() {
    let base = one_page();
    let mut e = env();
    let (r1, r2, s1, _) = make_set(&mut e);
    let old = "2026-10-01T00:00:00Z";
    let mut a = vec![r1.clone(), r2.clone(), s1.clone()];
    for r in &mut a {
        r.created = old.into();
        r.modified = old.into();
    }
    let mut b = a.clone();
    let a_reply = cc_markup::records::clean_record_reply(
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
        &a.iter().map(|r| r.to_value()).collect::<Vec<_>>(),
        &mut e,
    )
    .unwrap();
    a.push(a_new);
    let b_reply = cc_markup::records::clean_record_reply(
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
        &b.iter().map(|r| r.to_value()).collect::<Vec<_>>(),
        &mut e,
    )
    .unwrap();
    b.push(b_new);
    let fa = write_with(&base, pack_records(&a, &|_| 0.0));
    let fb = write_with(&base, pack_records(&b, &|_| 0.0));
    let ra = open(&fa, "fa");
    let rb = open(&fb, "fb");
    let local: Vec<FieldRecord> = ra
        .records
        .iter()
        .map(|(r, _)| {
            let mut r = r.clone();
            r.sheet = "fa:0".into();
            r
        })
        .collect();
    let incoming: Vec<serde_json::Value> = rb
        .records
        .iter()
        .map(|(r, _)| {
            let mut r = r.clone();
            r.sheet = "fa:0".into();
            r.to_value()
        })
        .collect();
    let m = merge_records(&local, &incoming, &mut e);
    assert_eq!(m.records.len(), 5, "the same merge through two saved PDFs");
    assert_eq!(m.renumbered.len(), 1);
}
