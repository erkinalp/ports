//! The tag schedule (`tagqty.js`, 0.8 SU.915) against the JS module's own answers (run under node): parseNum, the CSV
//! read, the first-guess columns and unit, the built quantities file (and its round trip through fixedqty), the errors.

use cc_takeoff::fixedqty::import_quantities;
use cc_takeoff::fixedqty::read_quantities;
use cc_takeoff::jv;
use cc_takeoff::model::Takeoff;
use cc_takeoff::tagqty::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
const CSV: &str = "Tag,Qty,Area\nA-1,10,5\nA-1,5,2.5\nB-2,2,1\nC,0,x\nD,-3,\nE,,4\n";

#[test]
fn numbers_and_reading() {
    let cases: [(&str, Option<f64>); 8] = [
        ("1,234.5", Some(1234.5)),
        ("12.5 m²", Some(12.5)),
        ("-3", Some(-3.0)),
        (".5", Some(0.5)),
        ("+2", Some(2.0)),
        ("abc", None),
        ("", None),
        ("5 ft", Some(5.0)),
    ];
    for (t, e) in cases {
        assert_eq!(parse_num(t), e, "parse_num({t:?})");
    }
    let sched = read_schedule(CSV);
    assert!(same(
        &sched,
        &json!({ "ok": true, "head": ["Tag", "Qty", "Area"], "rows": [
            ["A-1", "10", "5"], ["A-1", "5", "2.5"], ["B-2", "2", "1"], ["C", "0", "x"], ["D", "-3", ""], ["E", "", "4"] ] })
    ));
    assert!(same(&guess(&sched), &json!({ "nameCol": 0, "qtyCol": 1, "unit": "EA", "mult": 1 })));
    let s2 = read_schedule("Tag,Length (m)\nA,5\nA,6\nB,2.5 m\nC,bad\nD,10 ft\n");
    assert!(same(&guess(&s2), &json!({ "nameCol": 0, "qtyCol": null, "unit": "EA", "mult": 1 })));
    assert_eq!(read_schedule("")["error"], json!("empty"));
}

#[test]
fn building_the_quantities_file() {
    let sched = read_schedule(CSV);
    let b = build(&sched, 0, Some(1), "EA", 1.0, "Tower 1", "L1", "2026-12-15T00:00:00Z");
    assert!(same(
        &b,
        &json!({ "ok": true, "skipped": 1, "groups": 3, "dropped": 0, "file": {
            "format": "cadcraft-quantities", "version": 1, "app": "Tag schedule", "project": "Tower 1",
            "made": "2026-12-15T00:00:00Z", "items": [
                { "key": "tags:a-1", "name": "L1: A-1", "unit": "EA", "qty": 15, "note": "2 rows" },
                { "key": "tags:b-2", "name": "L1: B-2", "unit": "EA", "qty": 2, "note": "1 row" },
                { "key": "tags:c", "name": "L1: C", "unit": "EA", "qty": 0, "note": "1 row" } ] } })
    ));
    // the file is a valid quantities file for fixedqty
    let r = read_quantities(&b["file"]);
    assert_eq!(r["ok"], json!(true));
    let s2 = read_schedule("Tag,Length (m)\nA,5\nA,6\nB,2.5 m\nC,bad\nD,10 ft\n");
    let b2 = build(&s2, 0, None, "EA", 1.0, "P", "", "2026-12-15T00:00:00Z");
    assert!(b2["ok"] == json!(true) && jv::num(b2.get("groups")) == Some(4.0) && jv::num(b2.get("skipped")) == Some(0.0));
    let a = b2["file"]["items"].as_array().and_then(|l| l.iter().find(|i| i["name"] == json!("A"))).cloned().unwrap_or(Value::Null);
    assert!(jv::num(a.get("qty")) == Some(2.0) && a["note"] == json!("2 rows"));
    // errors
    assert_eq!(build(&json!({ "ok": false }), 0, None, "EA", 1.0, "", "", "x")["error"], json!("empty"));
    assert_eq!(build(&sched, 0, Some(1), "bogus", 1.0, "", "", "x")["error"], json!("unit"));
    assert_eq!(build(&sched, 0, Some(1), "EA", 0.0, "", "", "x")["error"], json!("mult"));
    assert_eq!(build(&sched, 9, Some(1), "EA", 1.0, "", "", "x")["error"], json!("column"));
}

#[test]
fn the_picker_guesses_builds_and_clears() {
    let mut p = Picker::default();
    assert_eq!(p.load("sched.csv", "Tag,Area\nA-1,12\nA-2,8\nA-1,4\nB-9,2\n"), Ok(()));
    assert_eq!((p.name_col, p.qty_col, p.unit.as_str(), p.mult), (0, Some(1), "m²", 1.0));
    let b = p.preview("sched", "2026-12-17T00:00:00Z").unwrap_or(Value::Null);
    assert_eq!(b["ok"], json!(true));
    assert_eq!(b["groups"], json!(3.0));
    assert_eq!(b["file"]["project"], json!("sched"));
    assert_eq!(b["file"]["items"][0]["name"], json!("A-1"));
    assert_eq!(b["file"]["items"][0]["qty"], json!(16.0));
    assert_eq!(b["file"]["items"][0]["note"], json!("2 rows"));
    // a bad column is refused by the preview; changing the unit or counting rows rebuilds
    p.name_col = 9;
    assert_eq!(p.preview("T", "x").unwrap_or(Value::Null)["error"], json!("column"));
    p.name_col = 0;
    p.unit = "EA".into();
    assert_eq!(p.preview("T", "x").unwrap_or(Value::Null)["file"]["items"][0]["unit"], json!("EA"));
    p.qty_col = None;
    let b = p.preview("T", "x").unwrap_or(Value::Null);
    assert_eq!(b["groups"], json!(3.0));
    assert_eq!(b["file"]["items"][0]["qty"], json!(2.0));
    // a refused file keeps the schedule read before it
    assert_eq!(p.load("empty.csv", ""), Err("empty".to_string()));
    assert!(p.sched.is_some() && p.file == "sched.csv");
    p.clear();
    assert!(p.sched.is_none() && p.file.is_empty());
    assert_eq!(project_of("sched.csv"), "sched");
    assert_eq!(project_of("a.b.csv"), "a.b");
    assert_eq!(project_of("noext"), "noext");
    assert_eq!(project_of("ends."), "ends.");
}

#[test]
fn the_picker_schedule_imports_as_typed_quantities() {
    let mut t = Takeoff::default();
    let mut p = Picker::default();
    assert_eq!(p.load("sched.csv", "Tag,Area\nA-1,12\nA-2,8\nA-1,4\nB-9,2\n"), Ok(()));
    let b = p.preview("sched", "2026-12-17T00:00:00Z").unwrap_or(Value::Null);
    let qf = read_quantities(&b["file"]);
    let res = import_quantities(&mut t, &qf, "2026-12-17T00:00:00Z").unwrap_or(Value::Null);
    assert_eq!(res["added"], json!(3.0));
    let items = t.state["items"].as_array().cloned().unwrap_or_default();
    assert_eq!(items.len(), 3);
    assert!(items.iter().all(|i| i["type"] == json!("fixed")));
    assert!(items.iter().any(|i| i["name"] == json!("A-1")));
    // the same schedule again updates in place: no new item, the quantities are unchanged
    let b2 = p.preview("sched", "2026-12-17T00:01:00Z").unwrap_or(Value::Null);
    let res2 = import_quantities(&mut t, &read_quantities(&b2["file"]), "2026-12-17T00:01:00Z").unwrap_or(Value::Null);
    assert_eq!(res2["added"], json!(0.0));
    assert_eq!(res2["same"], json!(3.0));
    assert_eq!(t.state["items"].as_array().map(Vec::len), Some(3));
}
