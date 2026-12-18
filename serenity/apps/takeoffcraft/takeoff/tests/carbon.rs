//! Embodied carbon and the 5D price table (`carbon.js`, 0.8 EG.14/EG.17) against the JS module's own answers (run
//! under node on the same estimate): the calculation (lines, left reasons, total, unchecked), the CSV, the price rows
//! and the price-table JSON/CSV, and readCarbon on hostile input.

use cc_takeoff::carbon::*;
use cc_takeoff::jv;
use serde_json::{Value, json};

fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}

fn est() -> Value {
    json!({ "rows": [
        { "kind": "item", "itemId": "i1", "name": "Concrete wall", "type": "linear", "unit": "m³", "qty": 10, "qtyW": 10, "mat": 0, "lab": 0 },
        { "kind": "item", "itemId": "i2", "name": "Rebar", "type": "linear", "unit": "kg", "qty": 100, "qtyW": 100, "mat": 0, "lab": 0 },
        { "kind": "condition", "itemId": "i3", "cond": "c1", "name": "Rebar mesh", "type": "area", "unit": "m²", "qty": 25, "qtyW": 25, "mat": 0, "lab": 0 },
        { "kind": "item", "itemId": "i4", "name": "PVC pipe", "type": "linear", "unit": "LF", "qty": 100, "qtyW": 100, "mat": 0, "lab": 0 },
        { "kind": "item", "itemId": "i5", "name": "Steel beam", "type": "linear", "unit": "EA", "qty": 2, "qtyW": 2, "mat": 0, "lab": 0 },
        { "kind": "item", "itemId": "i6", "name": "Something", "type": "linear", "unit": "m", "qty": 5, "qtyW": 5, "mat": 0, "lab": 0 },
        { "kind": "item", "itemId": "i7", "name": "Concrete slab", "type": "linear", "unit": "m³", "qty": 3, "qtyW": 3, "mat": 0, "lab": 0 },
        { "kind": "item", "itemId": "i8", "name": "Screed", "type": "linear", "unit": "m³", "qty": 2, "qtyW": 2, "mat": 0, "lab": 0 }
    ] })
}
fn items() -> Vec<Value> {
    json!([
        { "id": "i1", "name": "Concrete wall" }, { "id": "i2", "name": "Rebar" }, { "id": "i3", "name": "Marine paint" },
        { "id": "i4", "name": "PVC pipe" }, { "id": "i5", "name": "Steel beam" }, { "id": "i6", "name": "Something" },
        { "id": "i7", "name": "Concrete slab" }, { "id": "i8", "name": "Screed" }
    ])
    .as_array()
    .cloned()
    .unwrap_or_default()
}
macro_rules! line {
    ($id:expr, $name:expr, $unit:expr, $qty:expr, $qw:expr, $basis:expr, $row:expr, $a1a3:expr, $kg:expr, $auto:expr) => {
        json!({ "itemId": $id, "key": $id, "name": $name, "unit": $unit, "qty": $qty, "qtyW": $qw, "basis": $basis, "row": $row,
                "rowName": $row, "a1a3": $a1a3, "a4": 0, "a5": 0, "kg": $kg, "auto": $auto, "checked": false })
    };
}
fn left(id: &str, key: &str, name: &str, why: &str, need: Option<&str>, row: Option<&str>) -> Value {
    match (need, row) {
        (Some(n), Some(r)) => json!({ "itemId": id, "key": key, "name": name, "why": why, "need": n, "row": r }),
        _ => json!({ "itemId": id, "key": key, "name": name, "why": why }),
    }
}

#[test]
fn calculation() {
    let carbon = json!({ "v": 1, "rows": [], "pick": { "i1": "none", "i8": "screed" }, "modules": ["a1a3", "a4"] });
    let res = calc_carbon(&est(), &items(), Some(&carbon));
    assert!(same(
        &res,
        &json!({
            "lines": [
                line!("i7", "Concrete slab", "m³", 3, 3, "kg", "concrete", 864, 864, true),
                line!("i8", "Screed", "m³", 2, 2, "kg", "screed", 630, 630, false)
            ],
            "left": [
                left("i2", "i2", "Rebar", "unit", Some("kg"), Some("rebar")),
                left("i3", "i3#c1", "Rebar mesh (area)", "nofactor", None, None),
                left("i4", "i4", "PVC pipe", "noqty", Some("kg"), Some("pvc")),
                left("i5", "i5", "Steel beam", "noqty", Some("kg"), Some("steel")),
                left("i6", "i6", "Something", "nofactor", None, None)
            ],
            "total": 1494, "modules": ["a1a3", "a4"], "unchecked": 2,
            "label": "Starter values: generic order-of-magnitude figures, not from any licensed database, unverified. Replace them with your source."
        })
    ));
    let r0 = calc_carbon(&est(), &items(), None);
    assert!(same(
        &r0,
        &json!({
            "lines": [
                line!("i1", "Concrete wall", "m³", 10, 10, "kg", "concrete", 2880, 2880, true),
                line!("i7", "Concrete slab", "m³", 3, 3, "kg", "concrete", 864, 864, true),
                line!("i8", "Screed", "m³", 2, 2, "kg", "screed", 630, 630, true)
            ],
            "left": [
                left("i2", "i2", "Rebar", "unit", Some("kg"), Some("rebar")),
                left("i3", "i3#c1", "Rebar mesh (area)", "nofactor", None, None),
                left("i4", "i4", "PVC pipe", "noqty", Some("kg"), Some("pvc")),
                left("i5", "i5", "Steel beam", "noqty", Some("kg"), Some("steel")),
                left("i6", "i6", "Something", "nofactor", None, None)
            ],
            "total": 4374, "modules": ["a1a3"], "unchecked": 3,
            "label": "Starter values: generic order-of-magnitude figures, not from any licensed database, unverified. Replace them with your source."
        })
    ));
    let csv = carbon_csv(&r0, None);
    assert_eq!(
        csv,
        "Item,Quantity,Unit,Factor,kgCO2e\r\nConcrete wall,10,m³,concrete,2880\r\nConcrete slab,3,m³,concrete,864\r\nScreed,2,m³,screed,630\r\n"
    );
    let csv2 = carbon_csv(&r0, Some(&["Name", "Qty"]));
    assert!(csv2.starts_with("Name,Qty\r\n"));
}

#[test]
fn the_price_table() {
    let pr = price_rows(&est(), &items());
    assert!(same(
        &pr["skipped"],
        &json!([
            { "name": "Concrete wall", "why": "norate" }, { "name": "Rebar", "why": "unit" }, { "name": "Marine paint area", "why": "norate" },
            { "name": "PVC pipe", "why": "norate" }, { "name": "Steel beam", "why": "norate" }, { "name": "Something", "why": "norate" },
            { "name": "Concrete slab", "why": "norate" }, { "name": "Screed", "why": "norate" }
        ])
    ));
    assert!(pr["rows"].as_array().is_some_and(Vec::is_empty));
    assert_eq!(price_table_json(&[]), "{\n  \"format\": \"cadcraft-price-table\",\n  \"version\": 1,\n  \"rows\": []\n}");
    assert_eq!(price_table_csv(&[]), "id,match,classes,unit,density,mat,lab,waste,source,note\r\n");
    let est2 = json!({ "rows": [
        { "kind": "item", "itemId": "i1", "name": "Wall", "type": "linear", "unit": "LF", "qty": 100, "qtyW": 110, "mat": 50000, "lab": 20000, "waste": 1000 },
        { "kind": "condition", "itemId": "i2", "cond": "c", "name": "Primer", "type": "area", "unit": "SF", "qty": 10, "qtyW": 10, "mat": 0, "lab": 0 },
        { "kind": "item", "itemId": "i3", "name": "Doors", "type": "count", "unit": "EA", "qty": 2, "qtyW": 2, "mat": 0, "lab": 0, "error": "bad" }
    ] });
    let items2 = json!([{ "id": "i1", "name": "Wall" }, { "id": "i2", "name": "Paint" }]);
    let pr2 = price_rows(&est2, items2.as_array().map_or(&[], Vec::as_slice));
    assert!(same(
        &pr2,
        &json!({
            "rows": [{ "id": "wall", "match": ["wall"], "classes": [], "unit": "lf", "density": null, "mat": 5, "lab": 2,
                       "waste": 0.1, "source": "TakeoffCraft rates", "note": "" }],
            "skipped": [{ "name": "Paint area", "why": "norate" }]
        })
    ));
    let rows = pr2["rows"].as_array().cloned().unwrap_or_default();
    assert_eq!(
        price_table_csv(&rows),
        "id,match,classes,unit,density,mat,lab,waste,source,note\r\nwall,wall,,lf,,5,2,0.1,TakeoffCraft rates,\r\n"
    );
}

#[test]
fn reading_the_file_part() {
    assert!(read_carbon(&json!(null)).is_none());
    assert!(read_carbon(&json!({ "v": 2 })).is_none());
    assert!(read_carbon(&json!({ "v": 1, "rows": [], "pick": {}, "modules": ["a1a3"] })).is_none());
    let r = read_carbon(&json!({ "v": 1, "pick": { "i1": "none", "x": "bad" }, "modules": ["a4", "zz"] })).unwrap_or(Value::Null);
    assert!(same(&r, &json!({ "v": 1, "rows": [], "pick": { "i1": "none", "x": "bad" }, "modules": ["a1a3", "a4"] })));
    assert!(same(&empty_carbon(), &json!({ "v": 1, "rows": [], "pick": {}, "modules": ["a1a3"] })));
    assert!(same(&write_carbon(&empty_carbon()), &empty_carbon()));
}
