//! The quantities file (`fixedqty.js`, 0.6 TK.5+): readQuantities against the JS module's answers (run under node) and
//! importQuantities into a takeoff (new keys as typed quantities / 0.12 count items, updates, run again, origin text).

use cc_takeoff::fixedqty::*;
use cc_takeoff::jv;
use cc_takeoff::model::Takeoff;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
const QF: &str = "{\"format\":\"cadcraft-quantities\",\"version\":1,\"app\":\"CivilCraft\",\"project\":\"Flat site\",\"made\":\"2026-10-18T12:00:00Z\",\"items\":[{\"key\":\"earthwork:cut\",\"name\":\"Earthwork: cut\",\"unit\":\"CY\",\"qty\":0},{\"key\":\"earthwork:fill\",\"name\":\"Earthwork: fill\",\"unit\":\"CY\",\"qty\":42.72}]}";

#[test]
fn reading_a_quantities_file() {
    let qf: Value = serde_json::from_str(QF).unwrap_or(Value::Null);
    assert!(same(
        &read_quantities(&qf),
        &json!({ "ok": true, "app": "CivilCraft", "project": "Flat site", "made": "2026-10-18T12:00:00Z", "items": [
            { "key": "earthwork:cut", "name": "Earthwork: cut", "unit": "CY", "qty": 0, "note": "" },
            { "key": "earthwork:fill", "name": "Earthwork: fill", "unit": "CY", "qty": 42.72, "note": "" } ], "skipped": 0 })
    ));
    let e = |v: Value| read_quantities(&v).get("error").and_then(Value::as_str).unwrap_or("").to_string();
    assert_eq!(
        e(json!({ "format": "x", "version": 1, "app": "A", "items": [{ "key": "k", "name": "n", "unit": "LS", "qty": 1 }] })),
        "This is not a quantities file."
    );
    assert_eq!(
        e(
            json!({ "format": "cadcraft-quantities", "version": 0, "app": "A", "items": [{ "key": "k", "name": "n", "unit": "LS", "qty": 1 }] })
        ),
        "This is not a quantities file."
    );
    assert_eq!(
        e(
            json!({ "format": "cadcraft-quantities", "version": 2, "app": "A", "items": [{ "key": "k", "name": "n", "unit": "LS", "qty": 1 }] })
        ),
        "This quantities file was made by a newer version. Update TakeoffCraft to open it."
    );
    assert_eq!(
        e(
            json!({ "format": "cadcraft-quantities", "version": 1, "app": "", "items": [{ "key": "k", "name": "n", "unit": "LS", "qty": 1 }] })
        ),
        "The quantities file does not say which app made it."
    );
    assert_eq!(
        e(json!({ "format": "cadcraft-quantities", "version": 1, "app": "A", "items": [] })),
        "The quantities file holds no quantities TakeoffCraft can use."
    );
    let r = read_quantities(&json!({ "format": "cadcraft-quantities", "version": 1, "app": "A", "made": "bad", "items": [
        { "key": "a", "name": "", "unit": "LS", "qty": 1, "note": "  hi  " }, { "key": "a", "name": "dup", "unit": "EA", "qty": 2 },
        { "key": "b", "unit": "kg", "qty": 3 }, { "key": "c", "unit": "EA", "qty": 2, "as": "count" },
        { "key": "d", "unit": "EA", "qty": 2.5, "as": "count" }, { "key": "e", "unit": "SF", "qty": 1, "as": "count" },
        { "key": "f", "unit": "bogus", "qty": 1 }, { "key": "g", "unit": "LS", "qty": -1 }, { "key": "bad key", "unit": "LS", "qty": 1 }
    ] }));
    assert!(same(
        &r,
        &json!({ "ok": true, "app": "A", "project": "", "made": null, "items": [
            { "key": "a", "name": "a", "unit": "LS", "qty": 1, "note": "hi" },
            { "key": "b", "name": "b", "unit": "kg", "qty": 3, "note": "" },
            { "key": "c", "name": "c", "unit": "EA", "qty": 2, "note": "", "as": "count" } ], "skipped": 6 })
    ));
}

#[test]
fn importing_into_a_takeoff() {
    let qf: Value = serde_json::from_str(QF).unwrap_or(Value::Null);
    let mut t = Takeoff::default();
    let out = import_quantities(&mut t, &read_quantities(&qf), "2026-12-15T00:00:00Z").unwrap_or(Value::Null);
    assert!(same(&out, &json!({ "added": 2, "updated": 0, "same": 0, "unitChanged": [], "ids": ["i1", "i2"] })));
    let it = t.item("i1").cloned().unwrap_or(Value::Null);
    assert_eq!(it["type"], json!("fixed"));
    assert_eq!(it["unit"], json!("CY"));
    assert_eq!(jv::num(it.get("qty")), Some(0.0));
    assert!(same(
        &it["origin"],
        &json!({ "app": "CivilCraft", "project": "Flat site", "key": "earthwork:cut", "at": "2026-10-18T12:00:00Z" })
    ));
    let i2 = t.item("i2").cloned().unwrap_or(Value::Null);
    assert_eq!(jv::num(i2.get("qty")), Some(42.72));

    // a newer fill quantity updates the item in place, a new key is added; run again: same
    let qf2 = json!({ "format": "cadcraft-quantities", "version": 1, "app": "CivilCraft", "project": "Flat site", "made": "2026-10-19T12:00:00Z", "items": [
        { "key": "earthwork:fill", "name": "Fill renamed", "unit": "CY", "qty": 50 },
        { "key": "earthwork:other", "name": "Other", "unit": "LS", "qty": 1 } ] });
    let out2 = import_quantities(&mut t, &read_quantities(&qf2), "2026-12-15T00:00:00Z").unwrap_or(Value::Null);
    assert!(same(&out2, &json!({ "added": 1, "updated": 1, "same": 0, "unitChanged": [], "ids": ["i2", "i3"] })));
    assert_eq!(jv::num(t.item("i2").unwrap_or(&Value::Null).get("qty")), Some(50.0));
    assert_eq!(t.item("i2").unwrap_or(&Value::Null)["name"], json!("Earthwork: fill"), "an update keeps the estimator's name");
    assert_eq!(jv::num(t.item("i3").unwrap_or(&Value::Null).get("qty")), Some(1.0));
    let out3 = import_quantities(&mut t, &read_quantities(&qf2), "2026-12-15T00:00:00Z").unwrap_or(Value::Null);
    assert!(
        same(&out3, &json!({ "added": 0, "updated": 0, "same": 2, "unitChanged": [], "ids": ["i2", "i3"] })),
        "nothing new: no undo step"
    );

    // a 0.12 count item from a file (given), its count follows the file and marks add on top
    let qc = json!({ "format": "cadcraft-quantities", "version": 1, "app": "BimCraft", "project": "Tower", "made": "2026-10-20T12:00:00Z", "items": [
        { "key": "elec:outlets", "name": "Outlets", "unit": "EA", "qty": 3, "as": "count" } ] });
    let o1 = import_quantities(&mut t, &read_quantities(&qc), "2026-12-15T00:00:00Z").unwrap_or(Value::Null);
    assert_eq!(jv::num(o1.get("added")), Some(1.0));
    let id = o1["ids"][0].as_str().unwrap_or("").to_string();
    let c = t.item(&id).cloned().unwrap_or(Value::Null);
    assert!(c["type"] == json!("count") && jv::num(c.get("given")) == Some(3.0) && c.get("qty").is_none());
    let o2 = import_quantities(&mut t, &read_quantities(&qc), "2026-12-15T00:00:00Z").unwrap_or(Value::Null);
    assert_eq!(jv::num(o2.get("same")), Some(1.0));
    let qc2 = json!({ "format": "cadcraft-quantities", "version": 1, "app": "BimCraft", "project": "Tower", "made": "2026-10-21T12:00:00Z", "items": [
        { "key": "elec:outlets", "name": "Outlets", "unit": "EA", "qty": 4, "as": "count" } ] });
    let o3 = import_quantities(&mut t, &read_quantities(&qc2), "2026-12-15T00:00:00Z").unwrap_or(Value::Null);
    assert_eq!(jv::num(o3.get("updated")), Some(1.0));
    assert_eq!(jv::num(t.item(&id).unwrap_or(&Value::Null).get("given")), Some(4.0));
    // origin text
    assert_eq!(origin_text(None), "");
    assert_eq!(origin_text(t.item("i1").and_then(|x| x.get("origin"))), "From CivilCraft, Flat site (earthwork:cut), 2026-10-18");
}

#[test]
fn the_import_status_names_the_counts_units_and_skipped_entries() {
    let qf = json!({ "format": "cadcraft-quantities", "version": 1, "app": "CivilCraft", "project": "P", "made": "2026-10-18T12:00:00Z", "items": [
        { "key": "a", "name": "A", "unit": "CY", "qty": 1 },
        { "key": "", "name": "B", "unit": "CY", "qty": 2 } ] });
    let read = read_quantities(&qf);
    assert_eq!(jv::num(read.get("skipped")), Some(1.0));
    let res = json!({ "added": 2, "updated": 0, "same": 1, "unitChanged": ["Wall", "Floor"], "ids": [] });
    let msg = import_message("q.json", &read, &res);
    assert!(msg.contains("CivilCraft (q.json): 2 added, 0 updated, 1 unchanged."), "{msg}");
    assert!(msg.contains("The unit changed for \"Wall\", \"Floor\": check the rates."), "{msg}");
    assert!(msg.contains("1 entries were left out"), "{msg}");
    // no changed units and nothing skipped: only the done line, without a trailing space
    let res = json!({ "added": 1, "updated": 0, "same": 0, "unitChanged": [], "ids": [] });
    let read = read_quantities(&json!({ "format": "cadcraft-quantities", "version": 1, "app": "CivilCraft", "project": "P", "items": [
        { "key": "a", "name": "A", "unit": "CY", "qty": 1 } ] }));
    let msg = import_message("q.json", &read, &res);
    assert_eq!(msg, "Quantities from CivilCraft (q.json): 1 added, 0 updated, 0 unchanged.");
}
