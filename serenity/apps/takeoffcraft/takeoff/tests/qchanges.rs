//! Quantity changes (`qchanges.js`, MW.354) against the JS module's own answers (run under node on the same
//! estimates): the snapshots, the diff (money, percents, new/gone/changed/same, byUnit, hideUnchanged), the matching of
//! two different files by name and unit, and the cleaned record from an untrusted project file.

use cc_takeoff::jv;
use cc_takeoff::qchanges::*;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

fn before_est() -> Value {
    json!({ "total": 28000, "rows": [
        { "kind": "item", "itemId": "i1", "name": "Wall", "unit": "LF", "qty": 50, "qtyW": 50, "total": 25000, "mat": 50000, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i2", "name": "Doors", "unit": "EA", "qty": 4, "qtyW": 4, "total": 320000, "mat": 800000, "lab": 0, "type": "count", "error": null },
        { "kind": "component", "itemId": "i2", "compId": "k1", "name": "Truck", "unit": "EA", "qty": 2, "qtyW": 2, "total": 2000, "mat": 100000, "lab": 0, "type": "count", "error": null },
        { "kind": "condition", "itemId": "i3", "cond": "c1", "name": "Prime", "unit": "SF", "qty": 10, "qtyW": 10, "total": 1000, "mat": 10000, "lab": 0, "type": "area", "error": null },
        { "kind": "item", "itemId": "i4", "name": "Layout notes", "unit": "LF", "qty": 20, "qtyW": 20, "total": 0, "mat": 0, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i5", "name": "Broken", "unit": "EA", "qty": 1, "total": 0, "error": "bad" }
    ] })
}
fn after_est() -> Value {
    json!({ "total": 342000, "rows": [
        { "kind": "item", "itemId": "i1", "name": "Wall", "unit": "LF", "qty": 60, "qtyW": 60, "total": 30000, "mat": 50000, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i2", "name": "Doors", "unit": "EA", "qty": 3, "qtyW": 3, "total": 240000, "mat": 800000, "lab": 0, "type": "count", "error": null },
        { "kind": "component", "itemId": "i2", "compId": "k1", "name": "Truck", "unit": "EA", "qty": 2, "qtyW": 2, "total": 2000, "mat": 100000, "lab": 0, "type": "count", "error": null },
        { "kind": "condition", "itemId": "i3", "cond": "c1", "name": "Prime", "unit": "SF", "qty": 10, "qtyW": 10, "total": 1000, "mat": 10000, "lab": 0, "type": "area", "error": null },
        { "kind": "item", "itemId": "i4", "name": "Layout notes", "unit": "LF", "qty": 22, "qtyW": 22, "total": 0, "mat": 0, "lab": 0, "type": "linear", "error": null },
        { "kind": "item", "itemId": "i6", "name": "Added stair", "unit": "EA", "qty": 1, "qtyW": 1, "total": 1000, "mat": 100000, "lab": 0, "type": "count", "error": null }
    ] })
}

#[test]
fn snapshots_and_diff() {
    let before = snapshot_of(&before_est(), "Set 1", "2026-01-05T10:00:00.000Z");
    let after = snapshot_of(&after_est(), "Set 2", "2026-01-20T10:00:00.000Z");
    assert!(same(
        &before,
        &json!({ "label": "Set 1", "when": "2026-01-05T10:00:00.000Z", "total": 28000, "lines": [
            { "key": "item:i1:", "name": "Wall", "unit": "LF", "qty": 50, "total": 25000, "rated": true, "kind": "item", "item": "i1" },
            { "key": "item:i2:", "name": "Doors", "unit": "EA", "qty": 4, "total": 320000, "rated": true, "kind": "item", "item": "i2" },
            { "key": "component:i2:k1", "name": "Truck", "unit": "EA", "qty": 2, "total": 2000, "rated": true, "kind": "component", "item": "i2", "owner": "Doors" },
            { "key": "condition:i3:c1", "name": "Prime", "unit": "SF", "qty": 10, "total": 1000, "rated": true, "kind": "condition", "item": "i3", "cond": "c1" },
            { "key": "item:i4:", "name": "Layout notes", "unit": "LF", "qty": 20, "total": 0, "rated": false, "kind": "item", "item": "i4" }
        ] })
    ));
    assert!(same(
        &after,
        &json!({ "label": "Set 2", "when": "2026-01-20T10:00:00.000Z", "total": 342000, "lines": [
            { "key": "item:i1:", "name": "Wall", "unit": "LF", "qty": 60, "total": 30000, "rated": true, "kind": "item", "item": "i1" },
            { "key": "item:i2:", "name": "Doors", "unit": "EA", "qty": 3, "total": 240000, "rated": true, "kind": "item", "item": "i2" },
            { "key": "component:i2:k1", "name": "Truck", "unit": "EA", "qty": 2, "total": 2000, "rated": true, "kind": "component", "item": "i2", "owner": "Doors" },
            { "key": "condition:i3:c1", "name": "Prime", "unit": "SF", "qty": 10, "total": 1000, "rated": true, "kind": "condition", "item": "i3", "cond": "c1" },
            { "key": "item:i4:", "name": "Layout notes", "unit": "LF", "qty": 22, "total": 0, "rated": false, "kind": "item", "item": "i4" },
            { "key": "item:i6:", "name": "Added stair", "unit": "EA", "qty": 1, "total": 1000, "rated": true, "kind": "item", "item": "i6" }
        ] })
    ));
    let d = diff(&before, &after, false);
    assert!(same(
        &d["lines"][0],
        &json!({ "key": "item:i1:", "name": "Wall", "owner": "", "kind": "item", "cond": "", "item": "i1", "unit": "LF",
                 "before": 50, "now": 60, "diff": 10, "pct": 20, "money": 5000, "status": "changed" })
    ));
    assert!(same(
        &d["lines"][5],
        &json!({ "key": "item:i6:", "name": "Added stair", "owner": "", "kind": "item", "cond": "", "item": "i6", "unit": "EA",
                 "before": null, "now": 1, "diff": 1, "pct": null, "money": 1000, "status": "new" })
    ));
    assert!(d["lines"][4]["money"].is_null() && same(&d["lines"][4]["pct"], &json!(10)));
    assert!(same(
        &d["totals"],
        &json!({ "money": -74000, "moneyBefore": 28000, "moneyAfter": 342000, "added": 1, "gone": 0, "changed": 3,
                 "same": 2, "byUnit": [{ "unit": "LF", "diff": 12 }] })
    ));
    assert_eq!(d["shown"].as_array().map(Vec::len), Some(6));
    let hidden = diff(&before, &after, true);
    assert_eq!(hidden["shown"].as_array().map(Vec::len), Some(4));
    let same_snap = snapshot_of(&before_est(), "Set 1", "2026-01-05T10:00:00.000Z");
    let sd = diff(&before, &same_snap, false);
    assert!(sd["lines"].as_array().is_some_and(|l| l.iter().all(|r| r["status"] == json!("same"))));
    assert_eq!(jv::num(sd["totals"].get("money")), Some(0.0));
    assert_eq!(sd["shown"].as_array().map(Vec::len), Some(5));
    let rn = diff(&before, &snapshot_of(&before_est(), "other", "x"), false);
    assert_eq!(jv::num(rn["totals"].get("same")), Some(5.0));
    assert!(rn["totals"]["byUnit"].as_array().is_some_and(Vec::is_empty));
}

#[test]
fn two_files_and_the_record() {
    let before = snapshot_of(&before_est(), "Set 1", "2026-01-05T10:00:00.000Z");
    let after = snapshot_of(&after_est(), "Set 2", "2026-01-20T10:00:00.000Z");
    // a different file: the doors item renamed (same name and unit, other id) is matched and changed
    let mut other = before_est();
    for r in other["rows"].as_array_mut().map(|x| x.as_mut_slice()).unwrap_or(&mut []) {
        if r.get("itemId") == Some(&json!("i1")) {
            r["itemId"] = json!("zz1");
            r["name"] = json!("Wall");
        }
    }
    let snap = snapshot_of(&other, "file A", "x");
    let d = diff(&snap, &after, false);
    let wall = d["lines"].as_array().and_then(|l| l.iter().find(|r| r["name"] == json!("Wall"))).cloned().unwrap_or(Value::Null);
    assert!(wall["status"] == json!("changed") && jv::num(wall.get("diff")) == Some(10.0));

    let raw = json!({ "at": "2026-01-20T09:00:00.000Z",
        "before": { "label": "Set 1", "when": "2026-01-05T10:00:00.000Z", "total": 28000, "lines": before["lines"] },
        "old": { "name": "A-101 Set 1", "file": "set1.pdf", "date": "2026-01-05" },
        "now": { "name": "A-101 Rev 2", "file": "set2.pdf", "date": "2026-01-19" } });
    let cleaned = clean_qchg(&raw).unwrap_or(Value::Null);
    assert!(same(
        &cleaned,
        &json!({ "at": "2026-01-20T09:00:00.000Z",
            "before": { "label": "Set 1", "when": "2026-01-05T10:00:00.000Z", "total": 28000, "lines": [
                { "key": "item:i1:", "name": "Wall", "unit": "LF", "qty": 50, "total": 25000, "rated": true, "kind": "item", "item": "i1" },
                { "key": "item:i2:", "name": "Doors", "unit": "EA", "qty": 4, "total": 320000, "rated": true, "kind": "item", "item": "i2" },
                { "key": "component:i2:k1", "name": "Truck", "unit": "EA", "qty": 2, "total": 2000, "rated": true, "kind": "component", "item": "i2", "owner": "Doors" },
                { "key": "condition:i3:c1", "name": "Prime", "unit": "SF", "qty": 10, "total": 1000, "rated": true, "kind": "condition", "item": "i3", "cond": "c1" },
                { "key": "item:i4:", "name": "Layout notes", "unit": "LF", "qty": 20, "total": 0, "rated": false, "kind": "item", "item": "i4" } ] },
            "old": { "name": "A-101 Set 1", "file": "set1.pdf", "date": "2026-01-05" },
            "now": { "name": "A-101 Rev 2", "file": "set2.pdf", "date": "2026-01-19" } })
    ));
    assert!(clean_qchg(&json!(null)).is_none());
    assert!(clean_qchg(&json!({})).is_none());
    assert!(clean_qchg(&json!({ "before": { "lines": [] } })).is_none());
    assert!(clean_qchg(&json!({ "before": { "lines": [{ "qty": "x" }] } })).is_none());
    let hostile = json!({ "before": { "lines": [
        { "key": "k", "name": "N", "unit": "U", "qty": 50, "total": 25000, "rated": true, "kind": "weird", "item": "i" },
        { "qty": 1e20, "total": 1 },
        { "qty": 2, "total": 3, "owner": "o", "cond": "c", "kind": "component" } ], "label": 123, "total": 5 },
        "at": 7, "old": 3, "now": { "name": "X", "file": null, "date": "d" } });
    assert!(same(
        &clean_qchg(&hostile).unwrap_or(Value::Null),
        &json!({ "at": "", "before": { "label": "", "when": "", "total": 5, "lines": [
            { "key": "k", "name": "N", "unit": "U", "qty": 50, "total": 25000, "rated": true, "kind": "item", "item": "i" },
            { "key": "", "name": "", "unit": "", "qty": 2, "total": 3, "rated": false, "kind": "component", "item": "", "owner": "o", "cond": "c" } ] },
            "old": { "name": "", "file": "", "date": "" }, "now": { "name": "X", "file": "", "date": "d" } })
    ));
}

fn diff_info() -> (Value, Value) {
    let before = snapshot_of(&before_est(), "Set 1", "2026-01-05T10:00:00.000Z");
    let after = snapshot_of(&after_est(), "Set 2", "2026-01-20T10:00:00.000Z");
    let d = diff(&before, &after, false);
    let info = json!({ "title": "Job, \"A\"", "from": { "name": "A-101 Set 1", "date": "2026-01-05" },
        "to": { "name": "A-101 Rev 2", "date": "2026-01-19" }, "worked": "2026-01-20", "currency": "$" });
    (d, info)
}

#[test]
fn csv_and_worksheet_rows() {
    let (d, info) = diff_info();
    let csv = changes_csv(&d, &info);
    let expected = "Quantity changes,\"Job, \"\"A\"\"\"\r\nFrom,\"A-101 Set 1, 2026-01-05\"\r\nTo,\"A-101 Rev 2, 2026-01-19\"\r\nWorked out,2026-01-20\r\n\r\nItem,Status,Unit,Before,Now,Difference,Percent,Money difference ($)\r\nWall,Changed,LF,50,60,10,20,50.00\r\nDoors,Changed,EA,4,3,-1,-25,-800.00\r\nDoors: Truck,Unchanged,EA,2,2,0,0,0.00\r\nPrime,Unchanged,SF,10,10,0,0,0.00\r\nLayout notes,Changed,LF,20,22,2,10,\r\nAdded stair,New,EA,,1,1,,10.00\r\nNet change in money,,,,,,,-740.00\r\nNet change in LF,,LF,,,12,,\r\nItems,\"1 new, 0 gone, 3 changed, 2 unchanged\",,,,,,\r\nEstimate total before,,,,,,,280.00\r\nEstimate total now,,,,,,,3420.00\r\n";
    assert_eq!(csv, expected);
    let rows = changes_rows(&d, &info);
    assert!(same(
        &rows,
        &json!([
            [{ "v": "Quantity changes", "s": "bold" }, "Job, \"A\""],
            [{ "v": "From", "s": "bold" }, "A-101 Set 1, 2026-01-05"],
            [{ "v": "To", "s": "bold" }, "A-101 Rev 2, 2026-01-19"],
            [{ "v": "Worked out", "s": "bold" }, "2026-01-20"],
            [],
            [{ "v": "Item", "s": "head" }, { "v": "Status", "s": "head" }, { "v": "Unit", "s": "head" }, { "v": "Before", "s": "head" },
             { "v": "Now", "s": "head" }, { "v": "Difference", "s": "head" }, { "v": "Percent", "s": "head" }, { "v": "Money difference ($)", "s": "head" }],
            ["Wall", "Changed", "LF", { "v": 50, "s": "qty" }, { "v": 60, "s": "qty" }, { "v": 10, "s": "qty" }, 20, { "v": 50, "s": "money" }],
            ["Doors", "Changed", "EA", { "v": 4, "s": "qty" }, { "v": 3, "s": "qty" }, { "v": -1, "s": "qty" }, -25, { "v": -800, "s": "money" }],
            ["Doors: Truck", "Unchanged", "EA", { "v": 2, "s": "qty" }, { "v": 2, "s": "qty" }, { "v": 0, "s": "qty" }, 0, { "v": 0, "s": "money" }],
            ["Prime", "Unchanged", "SF", { "v": 10, "s": "qty" }, { "v": 10, "s": "qty" }, { "v": 0, "s": "qty" }, 0, { "v": 0, "s": "money" }],
            ["Layout notes", "Changed", "LF", { "v": 20, "s": "qty" }, { "v": 22, "s": "qty" }, { "v": 2, "s": "qty" }, 10, null],
            ["Added stair", "New", "EA", null, { "v": 1, "s": "qty" }, { "v": 1, "s": "qty" }, null, { "v": 10, "s": "money" }],
            [],
            [{ "v": "Net change in money", "s": "bold" }, null, null, null, null, null, null, { "v": -740, "s": "boldMoney" }],
            [{ "v": "Net change in LF", "s": "bold" }, null, "LF", null, null, { "v": 12, "s": "qty" }, null, null],
            [{ "v": "Items", "s": "bold" }, "1 new, 0 gone, 3 changed, 2 unchanged", null, null, null, null, null, null],
            [{ "v": "Estimate total before", "s": "bold" }, null, null, null, null, null, null, { "v": 280, "s": "boldMoney" }],
            [{ "v": "Estimate total now", "s": "bold" }, null, null, null, null, null, null, { "v": 3420, "s": "boldMoney" }]
        ])
    ));
    let before = snapshot_of(&before_est(), "Set 1", "2026-01-05T10:00:00.000Z");
    let after = snapshot_of(&after_est(), "Set 2", "2026-01-20T10:00:00.000Z");
    let d2 = diff(&before, &after, true);
    let info2 = json!({ "title": "", "from": { "name": "", "date": "" }, "to": { "name": "", "date": "" },
        "words": { "title": "Cambios", "st_new": "Nuevo", "netunit": "Cambio en {unit}" } });
    let expected2 = "Cambios,\r\nFrom,\r\nTo,\r\n\r\nItem,Status,Unit,Before,Now,Difference,Percent,Money difference\r\nWall,Changed,LF,50,60,10,20,50.00\r\nDoors,Changed,EA,4,3,-1,-25,-800.00\r\nLayout notes,Changed,LF,20,22,2,10,\r\nAdded stair,Nuevo,EA,,1,1,,10.00\r\nNet change in money,,,,,,,-740.00\r\nCambio en LF,,LF,,,12,,\r\nItems,\"1 new, 0 gone, 3 changed, 2 unchanged\",,,,,,\r\nEstimate total before,,,,,,,280.00\r\nEstimate total now,,,,,,,3420.00\r\n";
    assert_eq!(changes_csv(&d2, &info2), expected2);
}
